//! OZONE Studio - Pipeline 106: Chemistry Analysis
//!
//! Modality pipeline for chemical structure and reaction analysis.
//! Analyzes molecules, bonds, functional groups, and chemical reactions.
//! Creates traversable graphs that can be enriched by ZSEI semantic hooks.
//!
//! # Actions
//! - `AnalyzeMolecule`: Parse and analyze molecular structure
//! - `AnalyzeReaction`: Analyze chemical reaction
//! - `PredictProperties`: Predict molecular properties
//! - `CreateGraph`: Build structural graph from analysis
//! - `QueryGraph`: Query graph for substructures, similar molecules
//! - `TriggerSemanticHook`: Trigger ZSEI hooks for semantic enrichment
//!
//! # Graph Structure
//! - Nodes: Molecule, Atom, Bond, FunctionalGroup, Reaction
//! - Edges: Contains, BondedTo, ReactsWith, Produces, CatalyzedBy

mod smarts;       // 2026-12-15: native SMARTS subset (atoms, bonds, branches; no ring closures, no recursion)
mod resonance; // 2026-12-16: resonance forms under one stated convention
mod maccs;        // 2026-12-16: the 166 public MACCS keys from the published file (computed ones + a named gap for every key the engine cannot evaluate)
mod structure;    // 2026-12-16: stereocentres, tautomer sites, fragments, pharmacophore features, reaction centres (call sites 181-185)
mod crippen;      // 2026-12-15: Wildman-Crippen logP and molar refractivity from the published table
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::env;

#[path = "../../shared/source_graph.rs"]
mod source_graph; // 2026-12-13: edit the file on the graph
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;

// Pure parsing + geometry (MOL/SDF V2000, XYZ, small-molecule PDB, SMILES, formula).
// Replaces the former fabricated analysis. Built and tested locally.
mod molparse;
#[path = "../../shared/similarity.rs"]
mod similarity;
#[path = "../../shared/capture.rs"]
#[allow(dead_code)]
mod capture; // E10: model-call capture for the judgement sites
#[path = "../../shared/model_call.rs"]
mod model_call; // E10: pipeline-9 call for the judgement sites
#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // E10: the one vote primitive
#[path = "../../shared/graph_enrich.rs"]
mod graph_enrich; // the judged pass of a two-pass graph (2026-12-18): keep the creation, merge the rebuilt graph
#[path = "../../shared/judge.rs"]
mod judge; // E10: yes/no strength-N judgement sites   // 2026-11-26: shared SimilarTo nominator (set Jaccard neighbours)
#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations; // 2026-12-19: the whole graph's semantic relations, proposed, validated, voted (what every executor-template crate has as HOOK 2; this crate never had)
#[path = "../../shared/llm_review.rs"]
mod llm_review; // 2026-11-27: a model reply that cannot be read is captured for review (the JSON extractor of the relation proposals)
#[path = "../../shared/stored_edges.rs"]
mod stored_edges; // 2026-12-30 (C2): the semantic hook appends its confirmed edges to the stored graph file as JSON (read again at the write; every other key kept)

// ============================================================================
// PIPELINE METADATA
// ============================================================================

pub const PIPELINE_ID: u64 = 106;
pub const PIPELINE_NAME: &str = "chemistry_analysis";
pub const PIPELINE_VERSION: &str = "0.4.0";
pub const MODALITY: &str = "chemistry";

// ============================================================================
// INPUT/OUTPUT TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct ChemistryModalityInput {
    pub action: ChemistryAction,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ChemistryAction {
    /// I1 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): COMPOUND IDENTITY for many notations at once — each item parsed natively, keyed by `molparse::identity_key`, and grouped
    /// only when `same_molecule` CONFIRMS isomorphism (an undecided pair is reported, never merged; an unparsable item is reported with the parser's error).
    IdentityKeys { items: Vec<(String, String)> },
    /// SimilarTo NOMINATOR (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): for every item (id, SMILES) its `k` nearest other items by Tanimoto on the native circular fingerprint
    /// (all pairs, no cap; ties at the k-th value all kept). These are CANDIDATES for the relationship-judgement call site, never edges (no similarity threshold).
    SimilarityNeighbours { items: Vec<(String, String)>, k: usize },
    /// Analyze molecular structure
    AnalyzeMolecule {
        molecule: MoleculeData,
        #[serde(default)]
        compute_properties: bool,
        #[serde(default)]
        find_functional_groups: bool,
        #[serde(default)]
        generate_3d: bool,
        /// E10 §A 45 (2026-12-01): run the borderline-bond JUDGEMENT SITE (default false: the distance rule's bonds, borderline ones noted)
        #[serde(default)]
        judge: bool,
    },

    /// Analyze chemical reaction
    AnalyzeReaction {
        /// 2026-12-16: judge a NOMINATED atom mapping (site `mapping_review`); a stated mapping is never judged
        #[serde(default)]
        judge: bool,
        reaction: ReactionData,
        #[serde(default)]
        balance: bool,
        #[serde(default)]
        predict_mechanism: bool,
        #[serde(default)]
        compute_thermodynamics: bool,
    },

    /// Predict molecular properties
    /// 2026-12-25 (master prompt 0.14, W1.3e): `judge` asks each computed value at `chemistry:computed_property` (default false: the values are returned and say they were not judged)
    PredictProperties {
        molecule: MoleculeData,
        properties: Vec<PropertyType>,
        #[serde(default)]
        judge: bool,
    },

    /// Find substructure matches
    /// 2026-12-25 (master prompt 0.14, W1.3e): `judge` asks each match at `chemistry:substructure_match`; the matches stay whatever the verdict
    FindSubstructure {
        molecule: MoleculeData,
        pattern: String, // a pattern in SMILES syntax (SMARTS-only query syntax is refused by name; nothing is approximated)
        #[serde(default)]
        judge: bool,
    },

    /// Compare molecular similarity
    CompareMolecules {
        molecule1: MoleculeData,
        molecule2: MoleculeData,
        #[serde(default)]
        method: SimilarityMethod,
    },

    /// Create graph from analysis
    CreateGraph {
        analysis: ChemistryAnalysisResult,
        project_id: u64,
        #[serde(default)]
        graph_name: Option<String>,
        /// judge the rings whose aromaticity the rule only nominates (a charged or hypervalent ring atom): strength-N yes/no; the host sets it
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
        updates: ChemistryGraphUpdate,
    },

    /// Query chemistry graph
    QueryGraph {
        graph_id: u64,
        query: ChemistryQuery,
    },

    /// Get graph
    GetGraph {
        graph_id: u64,
    },

    /// Link to another modality
    LinkToModality {
        chemistry_graph_id: u64,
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
pub struct ChemistryModalityOutput {
    pub success: bool,
    pub action: String,
    pub result: ChemistryResult,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub metadata: OutputMetadata,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChemistryResult {
    Analysis(ChemistryAnalysisResult),
    Molecule(MoleculeAnalysis),
    Reaction(ReactionAnalysis),
    Properties(PropertyPredictions),
    Substructure(SubstructureResult),
    Similarity(SimilarityResult),
    Graph(ChemistryGraph),
    Query(QueryResult),
    Link(LinkResult),
    Hook(HookResult),
    Empty,
    /// I1: identity groups (catch-all value kept LAST in this untagged enum)
    Identity(serde_json::Value),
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
pub enum MoleculeData {
    /// SMILES notation
    SMILES(String),
    /// InChI notation
    InChI(String),
    /// MDL Molfile
    MolFile(String),
    /// PDB format
    PDB(String),
    /// XYZ coordinates (atom count, comment, then `El x y z` lines)
    XYZ(String),
    /// Molecular formula
    Formula(String),
    /// Common name (will be looked up)
    Name(String),
    /// CAS registry number
    CAS(String),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReactionData {
    /// Reactant molecules
    pub reactants: Vec<MoleculeData>,
    /// Product molecules
    pub products: Vec<MoleculeData>,
    /// Reagents (not consumed)
    pub reagents: Vec<MoleculeData>,
    /// Reaction conditions
    pub conditions: Option<ReactionConditions>,
    /// Reaction SMILES (if available)
    pub reaction_smiles: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct ReactionConditions {
    /// Temperature in Celsius
    pub temperature: Option<f32>,
    /// Pressure in atm
    pub pressure: Option<f32>,
    /// Catalyst
    pub catalyst: Option<String>,
    /// Solvent
    pub solvent: Option<String>,
    /// Reaction time in hours
    pub time_hours: Option<f32>,
    /// pH
    pub ph: Option<f32>,
    /// Atmosphere (N2, Ar, O2, etc.)
    pub atmosphere: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub enum SimilarityMethod {
    #[default]
    Tanimoto,
    Dice,
    Cosine,
    ECFP4,
    MACCS,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum PropertyType {
    LogP,
    PKa,
    Solubility,
    MeltingPoint,
    BoilingPoint,
    MolecularWeight,
    TPSA,
    HBondDonors,
    HBondAcceptors,
    RotatableBonds,
    Lipinski,
    Toxicity,
    Bioavailability,
}

// ============================================================================
// ANALYSIS RESULTS
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChemistryAnalysisResult {
    /// Analyzed molecules
    pub molecules: Vec<MoleculeAnalysis>,
    /// Analyzed reactions
    pub reactions: Vec<ReactionAnalysis>,
    /// Metabolic/synthetic pathways
    pub pathways: Vec<ChemicalPathway>,
    /// Overall analysis metadata
    pub metadata: AnalysisMetadata,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct AnalysisMetadata {
    pub molecule_count: usize,
    pub reaction_count: usize,
    pub total_atoms: usize,
    pub total_bonds: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MoleculeAnalysis {
    /// Molecule identifier
    pub molecule_id: String,
    /// Common name (if known)
    pub name: Option<String>,
    /// IUPAC name
    pub iupac_name: Option<String>,
    /// Molecular formula
    pub formula: String,
    /// SMILES representation
    pub smiles: String,
    /// InChI representation
    pub inchi: Option<String>,
    /// InChIKey
    pub inchi_key: Option<String>,
    /// Molecular weight
    pub molecular_weight: f64,
    /// Exact mass
    pub exact_mass: f64,
    /// Atoms in molecule
    pub atoms: Vec<Atom>,
    /// Bonds in molecule
    pub bonds: Vec<Bond>,
    /// Rings detected
    pub rings: Vec<Ring>,
    /// Functional groups detected
    pub functional_groups: Vec<FunctionalGroup>,
    /// Stereochemistry information
    pub stereochemistry: Option<Stereochemistry>,
    /// 2026-12-16: stereocentres, double-bond stereo, tautomer sites, fragments, pharmacophore features (structure.rs); absent for formula-only input
    #[serde(default)]
    pub structure: Option<structure::StructureFeatures>,
    /// 2026-12-25 (master prompt 0.14, W1.3e): every claim this analysis derives by rule, each with the judge's verdict when the call asked for the judge
    /// (`AnalyzeMolecule`); empty when it did not, and the notes then say the claims were not judged
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claim_judgements: Vec<ClaimJudgement>,
    /// Computed properties
    pub properties: MolecularProperties,
    /// 2026-12-16: true only when the property calculations were run (a default 0 in `properties` is then a stated computation, not an absent one)
    #[serde(default)]
    pub properties_computed: bool,
    /// 3D structure (if generated)
    pub structure_3d: Option<Structure3D>,
    /// Drug-likeness assessment (never fabricated: absent unless a model supplies it)
    pub drug_likeness: Option<DrugLikeness>,
    /// Format actually parsed ("smiles", "molfile-v2000", "xyz", "pdb", "formula", "inchi-formula-layer")
    #[serde(default)]
    pub source_format: String,
    /// True when every hydrogen is accounted for (explicit atoms or valence-derived).
    /// When false the formula lists heavy atoms only and mass is unresolved.
    #[serde(default)]
    pub hydrogens_resolved: bool,
    /// True when `molecular_weight` / `exact_mass` were computed (all elements known AND hydrogens resolved).
    #[serde(default)]
    pub mass_resolved: bool,
    /// Cyclomatic number (bonds - atoms + components); the rings themselves are `rings` (SSSR).
    #[serde(default)]
    pub ring_count: Option<usize>,
    /// Geometry computed from supplied coordinates (absent for coordinate-free input).
    #[serde(default)]
    pub geometry: Option<MoleculeGeometry>,
    /// Why `structure_3d` is absent when 3D was requested.
    #[serde(default)]
    pub structure_3d_absent_reason: Option<String>,
    /// Honesty notes: what was derived, inferred, or could not be determined.
    #[serde(default)]
    pub notes: Vec<String>,
}

/// Real geometry from supplied coordinates, in frame `molecule:<id>` (angstrom).
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MoleculeGeometry {
    pub frame: String,
    pub unit: String,
    pub centre: [f64; 3],
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub bond_angles: Vec<BondAngle>,
    pub bond_angles_truncated: bool,
    /// Non-bonded, non-1-3 atom pairs closer than `near_cutoff_angstrom` (bounded list, nearest first).
    pub near_contacts: Vec<NearContact>,
    pub near_contacts_total: usize,
    pub near_cutoff_angstrom: f64,
    pub notes: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BondAngle {
    pub atom_a: usize,
    pub centre: usize,
    pub atom_b: usize,
    pub degrees: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NearContact {
    pub atom_a: usize,
    pub atom_b: usize,
    pub distance: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Atom {
    /// Atom index (0-based)
    pub atom_id: usize,
    /// Element symbol
    pub element: String,
    /// Atomic number
    pub atomic_number: u8,
    /// Formal charge
    pub formal_charge: i32,
    /// Implicit hydrogen count
    pub implicit_hydrogens: u8,
    /// Explicit hydrogen count
    pub explicit_hydrogens: u8,
    /// Hybridization state
    pub hybridization: Hybridization,
    /// Is aromatic
    pub is_aromatic: bool,
    /// Is in ring
    pub is_in_ring: bool,
    /// Isotope (if specified)
    pub isotope: Option<u16>,
    /// 3D position (if available)
    pub position: Option<Position3D>,
    /// Partial charge (if computed)
    pub partial_charge: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub enum Hybridization {
    S,
    SP,
    SP2,
    SP3,
    SP3D,
    SP3D2,
    #[default]
    Unspecified,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Position3D {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Bond {
    /// Bond index
    pub bond_id: usize,
    /// First atom index
    pub atom1_id: usize,
    /// Second atom index
    pub atom2_id: usize,
    /// Bond type
    pub bond_type: BondType,
    /// Bond order (1, 1.5, 2, 3)
    pub bond_order: f32,
    /// Is aromatic
    pub is_aromatic: bool,
    /// Is in ring
    pub is_in_ring: bool,
    /// Stereochemistry
    pub stereo: Option<BondStereo>,
    /// Is rotatable
    pub is_rotatable: bool,
    /// Bond length (if 3D available)
    pub bond_length: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum BondType {
    Single,
    Double,
    Triple,
    Aromatic,
    Quadruple,
    Dative,
    Hydrogen,
    Ionic,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum BondStereo {
    None,
    E,
    Z,
    Cis,
    Trans,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Ring {
    /// Ring identifier
    pub ring_id: String,
    /// Atom indices in ring
    pub atoms: Vec<usize>,
    /// Ring size
    pub size: usize,
    /// Is aromatic
    pub is_aromatic: bool,
    /// Ring name (if recognized)
    pub name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FunctionalGroup {
    /// Group name
    pub name: String,
    /// SMARTS pattern
    pub smarts: String,
    /// Atom indices in group
    pub atoms: Vec<usize>,
    /// Group class (alcohol, amine, etc.)
    pub group_class: String,
    /// Count of this group in molecule
    pub count: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Stereochemistry {
    /// Number of chiral centers
    pub chiral_centers: Vec<ChiralCenter>,
    /// E/Z isomerism
    pub double_bond_stereo: Vec<DoubleBondStereo>,
    /// Is achiral
    pub is_achiral: bool,
    /// Is meso compound
    pub is_meso: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChiralCenter {
    pub atom_id: usize,
    pub configuration: ChiralConfiguration,
    pub neighbors: Vec<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ChiralConfiguration {
    R,
    S,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DoubleBondStereo {
    pub bond_id: usize,
    pub configuration: EZConfiguration,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum EZConfiguration {
    E,
    Z,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct MolecularProperties {
    /// Octanol-water partition coefficient
    pub log_p: Option<f64>,
    /// Acid dissociation constants
    pub pka: Option<Vec<f64>>,
    /// Aqueous solubility (mg/L)
    pub solubility: Option<f64>,
    /// Melting point (°C)
    pub melting_point: Option<f64>,
    /// Boiling point (°C)
    pub boiling_point: Option<f64>,
    /// Topological polar surface area
    pub tpsa: Option<f64>,
    /// Number of H-bond donors
    pub h_bond_donors: u32,
    /// Number of H-bond acceptors
    pub h_bond_acceptors: u32,
    /// Number of rotatable bonds
    pub rotatable_bonds: u32,
    /// Molar refractivity
    pub molar_refractivity: Option<f64>,
    /// Number of heavy atoms
    pub heavy_atom_count: u32,
    /// Formal charge
    pub total_charge: i32,
    /// Complexity score
    pub complexity: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Structure3D {
    /// Atom coordinates
    pub coordinates: Vec<Position3D>,
    /// Conformation name
    pub conformation: String,
    /// Energy (kcal/mol)
    pub energy: Option<f64>,
    /// Is minimized
    pub is_minimized: bool,
    /// Force field used
    pub force_field: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DrugLikeness {
    /// Lipinski's Rule of Five
    pub lipinski_violations: u32,
    pub passes_lipinski: bool,
    /// Veber rules
    pub veber_violations: u32,
    /// Ghose filter
    pub ghose_violations: u32,
    /// Lead-likeness
    pub is_lead_like: bool,
    /// Drug-likeness score
    pub qed_score: Option<f64>,
    /// Synthetic accessibility score (1-10)
    pub sa_score: Option<f64>,
    /// Pan-assay interference (PAINS) alerts
    pub pains_alerts: Vec<String>,
    /// Brenk structural alerts
    pub brenk_alerts: Vec<String>,
}

// ============================================================================
// REACTION ANALYSIS
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReactionAnalysis {
    /// Reaction identifier
    pub reaction_id: String,
    /// Reaction SMILES
    pub reaction_smiles: String,
    /// Reaction name (if recognized)
    pub reaction_name: Option<String>,
    /// Reaction type/class
    pub reaction_type: ReactionType,
    /// Is balanced
    pub is_balanced: bool,
    /// The balanced equation with the smallest whole coefficients, when the given species determine exactly one
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balanced_equation: Option<String>,
    /// Atom mapping
    pub atom_mapping: Option<Vec<AtomMapping>>,
    /// Reaction mechanism
    pub mechanism: Option<ReactionMechanism>,
    /// Thermodynamic data
    pub thermodynamics: Option<ReactionThermodynamics>,
    /// Kinetic data
    pub kinetics: Option<ReactionKinetics>,
    /// Reaction center atoms
    pub reaction_centers: Vec<usize>,
    /// Confidence score (1.0 only for the computed balance; 0.0 when nothing could be computed)
    // H-conf (EDITED 2026-11-26, compiles 2026-12-14): legacy `confidence: f32` removed — values are measured/computed or absent (no self-reported scores)
    /// True when the element balance could actually be computed.
    #[serde(default)]
    pub balance_determined: bool,
    /// 2026-12-25 (master prompt 0.14, W1.3e): the verdict on each claim the rules derived here (the nominated atom mapping as a whole and pair by pair, the
    /// reaction class), each beside what it is about; the claims themselves are not changed by a verdict
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claim_judgements: Vec<ClaimJudgement>,
    #[serde(default)]
    pub notes: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ReactionType {
    Substitution,
    Addition,
    Elimination,
    Rearrangement,
    Oxidation,
    Reduction,
    Condensation,
    Hydrolysis,
    Polymerization,
    Isomerization,
    Cyclization,
    Coupling,
    Protection,
    Deprotection,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AtomMapping {
    pub reactant_molecule: usize,
    pub reactant_atom: usize,
    pub product_molecule: usize,
    pub product_atom: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReactionMechanism {
    /// Mechanism type
    pub mechanism_type: MechanismType,
    /// Steps in mechanism
    pub steps: Vec<MechanismStep>,
    /// Intermediates
    pub intermediates: Vec<String>,
    /// Transition states
    pub transition_states: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum MechanismType {
    SN1,
    SN2,
    E1,
    E2,
    ElectrophilicAddition,
    NucleophilicAddition,
    RadicalChain,
    Pericyclic,
    Concerted,
    Stepwise,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MechanismStep {
    pub step_number: usize,
    pub description: String,
    pub arrow_pushing: Option<String>,
    pub intermediate: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReactionThermodynamics {
    /// Enthalpy change (kJ/mol)
    pub delta_h: Option<f64>,
    /// Entropy change (J/mol·K)
    pub delta_s: Option<f64>,
    /// Gibbs free energy (kJ/mol)
    pub delta_g: Option<f64>,
    /// Equilibrium constant
    pub k_eq: Option<f64>,
    /// Is exothermic
    pub is_exothermic: Option<bool>,
    /// Is spontaneous
    pub is_spontaneous: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReactionKinetics {
    /// Activation energy (kJ/mol)
    pub activation_energy: Option<f64>,
    /// Rate constant
    pub rate_constant: Option<f64>,
    /// Reaction order
    pub reaction_order: Option<u32>,
    /// Rate law expression
    pub rate_law: Option<String>,
    /// Half-life
    pub half_life: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChemicalPathway {
    /// Pathway name
    pub name: String,
    /// Pathway type
    pub pathway_type: PathwayType,
    /// Reactions in pathway
    pub reactions: Vec<String>,
    /// Starting materials
    pub starting_materials: Vec<String>,
    /// Final products
    pub final_products: Vec<String>,
    /// Enzymes involved (for biochemical)
    pub enzymes: Vec<String>,
    /// Total steps
    pub total_steps: usize,
    /// Overall yield (if synthetic)
    pub overall_yield: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum PathwayType {
    Metabolic,
    Biosynthetic,
    Synthetic,
    Degradation,
    Signaling,
}

// ============================================================================
// PREDICTION RESULTS
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PropertyPredictions {
    pub molecule_id: String,
    pub predictions: Vec<PropertyPrediction>,
    /// Requested properties that cannot be computed here, with the reason (never filled with defaults).
    #[serde(default)]
    pub unavailable: Vec<UnavailableProperty>,
    /// 2026-12-25 (master prompt 0.14, W1.3e): the verdict on each computed value, when the call asks for the judge (`PredictProperties`)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claim_judgements: Vec<ClaimJudgement>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UnavailableProperty {
    pub property: PropertyType,
    pub reason: String,
}

/// 2026-12-25 (master prompt 0.14, W1.3e): the verdict on one claim a rule derived in an analysis action, kept in the result beside the list the claim is in (`of` names
/// that list and `index` the item's place in it; a property names itself). The claim itself stays whatever the verdict. `judged` is None when no verdict came back.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ClaimJudgement {
    pub of: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    pub site: String,
    pub claim: String,
    pub judged: Option<bool>,
    pub judgement: serde_json::Value,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PropertyPrediction {
    pub property: PropertyType,
    pub value: f64,
    pub unit: String,
    // H-conf (EDITED 2026-11-26, compiles 2026-12-14): legacy `confidence: f32` removed — values are measured/computed or absent (no self-reported scores)
    pub method: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SubstructureResult {
    pub pattern: String,
    pub matches: Vec<SubstructureMatch>,
    pub total_matches: usize,
    /// 2026-12-25 (master prompt 0.14, W1.3e): the verdict on each match, when the call asks for the judge (`FindSubstructure`); the matches stay whatever the verdict
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claim_judgements: Vec<ClaimJudgement>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SubstructureMatch {
    pub molecule_id: String,
    pub atom_indices: Vec<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SimilarityResult {
    pub molecule1_id: String,
    pub molecule2_id: String,
    pub method: SimilarityMethod,
    pub similarity: f64,
    pub common_substructures: Vec<String>,
}

// ============================================================================
// GRAPH TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChemistryGraph {
    pub graph_id: u64,
    pub name: String,
    pub modality: String,
    pub project_id: u64,
    pub nodes: Vec<ChemistryGraphNode>,
    pub edges: Vec<ChemistryGraphEdge>,
    pub metadata: GraphMetadata,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChemistryGraphNode {
    pub node_id: u64,
    pub node_type: ChemistryNodeType,
    pub label: String,
    pub content: String,
    pub smiles: Option<String>,
    // H-conf (EDITED 2026-11-26, compiles 2026-12-14): legacy `confidence: f32` removed — values are measured/computed or absent (no self-reported scores)
    pub properties: HashMap<String, Value>,
    pub annotations: Vec<SemanticAnnotation>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum ChemistryNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    Molecule,
    Atom,
    Bond,
    FunctionalGroup,
    Ring,
    /// rings joined by a shared atom or bond (fused, spiro, bridged)
    RingSystem,
    /// atoms joined by alternating multiple / aromatic and single bonds
    ConjugatedSystem,
    /// the rings and the chains joining them, side chains removed
    Scaffold,
    Reaction,
    Pathway,
    Property,
    /// a tetrahedral atom with four constitutionally different substituents (structure.rs; the parity is the one the file states)
    Stereocentre,
    /// a double bond whose two ends each carry two different substituents (cis / trans as stated)
    StereoBond,
    /// a 1,3-prototropic candidate H-D-M=A (a nomination; identity of two records is the identity_equivalence judge's)
    TautomerSite,
    /// a connected component of a multi-component record (salt, solvate, mixture)
    Fragment,
    /// X-M=Y delocalisation pattern (a lone pair or negative charge conjugated with a double bond); the number of contributing forms is not enumerated
    ResonanceSite,
    /// a donor, acceptor, aromatic ring or formal charge (a definition-based nomination; relevance to a target is not judged here)
    PharmacophoreFeature,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SemanticAnnotation {
    pub annotation_type: String,
    pub value: Value,
    // H-conf2 (EDITED 2026-11-26, compiles 2026-12-14): legacy confidence removed (no self-reported scores)
    pub source: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChemistryGraphEdge {
    pub edge_id: u64,
    pub from_node: u64,
    pub to_node: u64,
    pub edge_type: ChemistryEdgeType,
    pub weight: f32,
    pub properties: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum ChemistryEdgeType {
    // Structural
    Contains,
    BondedTo,
    PartOf,
    /// two rings sharing a bond
    FusedWith,
    /// two rings sharing exactly one atom
    SpiroWith,
    /// two rings sharing three or more atoms
    BridgedWith,
    /// a functional group attached to a ring
    SubstituentOn,
    /// measured distance between two pharmacophore features (angstrom, from the file's coordinates)
    DistanceTo,
    // Reaction
    ReactsWith,
    Produces,
    CatalyzedBy,
    // Similarity
    SimilarTo,
    IsomerOf,
    // Pathway
    PrecedesIn,
    FollowsIn,
    // Cross-modality
    DescribedBy,
    ImplementedBy,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct GraphMetadata {
    pub node_count: usize,
    pub edge_count: usize,
    pub molecule_count: usize,
    pub reaction_count: usize,
    pub total_atoms: usize,
    pub total_bonds: usize,
    pub semantic_enriched: bool,
    pub cross_modal_links: usize,
    /// 2026-12-19 (master prompt 0.14, no fake success): a creation whose ZSEI persistence failed. The graph still returns, and the failure is recorded here (it was only printed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persist_error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChemistryGraphUpdate {
    pub add_nodes: Vec<ChemistryGraphNode>,
    pub update_nodes: Vec<ChemistryGraphNode>,
    pub remove_nodes: Vec<u64>,
    pub add_edges: Vec<ChemistryGraphEdge>,
    pub remove_edges: Vec<u64>,
    pub metadata_updates: Option<HashMap<String, Value>>,
}

// ============================================================================
// QUERY TYPES
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChemistryQuery {
    pub query_type: ChemistryQueryType,
    pub parameters: HashMap<String, Value>,
    #[serde(default)]
    pub limit: Option<usize>,
    // H-conf2 (EDITED 2026-11-26): `min_confidence` removed — it was never read (nodes carry no confidence)
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ChemistryQueryType {
    /// Find by substructure (SMARTS)
    FindSubstructure { pattern: String },
    /// Find similar molecules
    FindSimilar { smiles: String, threshold: f64 },
    /// Get reaction pathway
    GetReactionPath { start: String, end: String },
    /// Predict products
    PredictProducts { reactants: Vec<String> },
    /// Find by functional group
    FindByFunctionalGroup { group_name: String },
    /// Get molecules by property range
    FindByProperty { property: PropertyType, min: f64, max: f64 },
    /// Get nodes by type
    GetNodesByType { node_type: ChemistryNodeType },
    /// Custom query
    Custom { query: String },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QueryResult {
    pub query_type: String,
    pub nodes: Vec<ChemistryGraphNode>,
    pub edges: Vec<ChemistryGraphEdge>,
    pub total_matches: usize,
    pub metadata: HashMap<String, Value>,
}

// ============================================================================
// CROSS-MODALITY & HOOKS
// ============================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum CrossModalityRelation {
    DescribedBy,
    StructureOf,
    ImplementedBy,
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

/// Runs one action. 2026-12-03: typed results are ALSO placed in an `analysis` key (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: Value) -> Result<Value, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A successful AnalyzeMolecule / AnalyzeReaction also carries `analysis` holding that one result unchanged; the metadata counts are counted from it. No graph is created here.
fn results_as_analysis(mut out: Value) -> Value {
    if out["success"] != serde_json::json!(true) || out.get("analysis").is_some() { return out; }
    let result = out["result"].clone();
    let (molecules, reactions) = match out["action"].as_str() {
        Some("AnalyzeMolecule") => (vec![result], Vec::new()),
        Some("AnalyzeReaction") => (Vec::new(), vec![result]),
        _ => return out,
    };
    let total = |key: &str| molecules.iter().map(|m| m[key].as_array().map_or(0, |a| a.len())).sum::<usize>();
    let metadata = serde_json::json!({ "molecule_count": molecules.len(), "reaction_count": reactions.len(), "total_atoms": total("atoms"), "total_bonds": total("bonds") });
    out["analysis"] = serde_json::json!({ "molecules": molecules, "reactions": reactions, "pathways": [], "metadata": metadata });
    out
}

async fn execute_action(input: Value) -> Result<Value, String> {
    let start_time = std::time::Instant::now();

    // Honest refusal for a text-only "mention" with no real raw molecule/
    // reaction data attached, BEFORE the strict typed deserialization below
    // would reject it with an accidental, low-level parse error. Only the
    // two actions that require raw data (AnalyzeMolecule/AnalyzeReaction)
    // are checked.
    if let Some(action_type) = input.get("action").and_then(|a| a.get("type")).and_then(|t| t.as_str()) {
        let required: Option<(&str, &str)> = match action_type {
            "AnalyzeMolecule" => Some(("molecule", "molecular structure")),
            "AnalyzeReaction" => Some(("reaction", "chemical reaction")),
            _ => None,
        };
        if let Some((field, label)) = required {
            let missing = input
                .get("action")
                .and_then(|a| a.get(field))
                .map(|d| d.is_null())
                .unwrap_or(true);
            if missing {
                return Ok(serde_json::json!({
                    "success": false,
                    "action": action_type,
                    "result": null,
                    "error": format!("No raw {} data provided — this call appears to be a text-only mention with no attached data file; real chemistry analysis requires an actual {} data source", label, label),
                    "metadata": {
                        "pipeline_id": PIPELINE_ID,
                        "pipeline_version": PIPELINE_VERSION,
                        "processing_time_ms": start_time.elapsed().as_millis(),
                        "timestamp": chrono::Utc::now().to_rfc3339()
                    }
                }));
            }
        }
    }

    let input: ChemistryModalityInput =
        serde_json::from_value(input).map_err(|e| format!("Failed to parse input: {}", e))?;

    let result = match input.action {
        ChemistryAction::SimilarityNeighbours { items, k } => {
            let mut sets: Vec<(String, std::collections::BTreeSet<u64>)> = Vec::new(); let mut rejected = Vec::new();
            for (id, sm) in &items { match molparse::parse_smiles(sm) { Ok(m) => sets.push((id.clone(), molparse::circular_fingerprint(&m, 2))), Err(e) => rejected.push(serde_json::json!({"id": id, "smiles": sm, "error": e})) } }
            let mut v = similarity::neighbours(sets, k, "Tanimoto (= Jaccard) of native circular-fingerprint identifiers, radius 2, unfolded");
            if let Some(r) = v["rejected"].as_array_mut() { r.extend(rejected); }
            ("SimilarityNeighbours", ChemistryResult::Identity(v))
        }
        ChemistryAction::IdentityKeys { items } => {
            let mut parsed: Vec<(String, String, molparse::ParsedMol, String)> = Vec::new(); let mut rejected = Vec::new();
            for (id, sm) in &items { match molparse::parse_smiles(sm) { Ok(m) => { let k = molparse::identity_key(&m); parsed.push((id.clone(), sm.clone(), m, k)); } Err(e) => rejected.push(serde_json::json!({"id": id, "smiles": sm, "error": e})) } }
            let mut groups: Vec<Vec<usize>> = Vec::new(); let mut undecided = Vec::new();
            for i in 0..parsed.len() {
                let mut placed = false;
                for g in groups.iter_mut() { let r = &parsed[g[0]]; if r.3 != parsed[i].3 { continue; } match molparse::same_molecule(&r.2, &parsed[i].2) { Some(true) => { g.push(i); placed = true; break; } None => undecided.push(serde_json::json!({"a": r.0, "b": parsed[i].0})), Some(false) => {} } }
                if !placed { groups.push(vec![i]); }
            }
            // I2: inside each constitution group, STEREO subgroups (same_molecule_stereo: tetrahedral centres and cis/trans double bonds (I2b) compared under the mapping) — stereoisomers share the constitution identity but are distinct entities
            let out: Vec<serde_json::Value> = groups.iter().map(|g| {
                let mut sub: Vec<Vec<usize>> = Vec::new();
                for &k in g { let mut placed = false; for sg in sub.iter_mut() { if molparse::same_molecule_stereo(&parsed[sg[0]].2, &parsed[k].2) == Some(true) { sg.push(k); placed = true; break; } } if !placed { sub.push(vec![k]); } }
                serde_json::json!({"identity_key": parsed[g[0]].3, "members": g.iter().map(|&k| serde_json::json!({"id": parsed[k].0, "smiles": parsed[k].1})).collect::<Vec<_>>(), "stereo_subgroups": sub.iter().map(|sg| sg.iter().map(|&k| parsed[k].0.clone()).collect::<Vec<_>>()).collect::<Vec<_>>()})
            }).collect();
            ("IdentityKeys", ChemistryResult::Identity(serde_json::json!({"groups": out, "undecided_pairs": undecided, "rejected": rejected, "basis": "molecular-graph isomorphism (constitution); stereo_subgroups split tetrahedral and double-bond (cis/trans) stereoisomers; a / \\ mark on a ring-closure bond leaves the pair undecided"})))
        }
        ChemistryAction::AnalyzeMolecule {
            molecule,
            compute_properties,
            find_functional_groups,
            generate_3d,
            judge,
        } => {
            let analysis = analyze_molecule(
                &molecule,
                compute_properties,
                find_functional_groups,
                generate_3d,
                judge,
            )
            .await?;
            ("AnalyzeMolecule", ChemistryResult::Molecule(analysis))
        }

        ChemistryAction::AnalyzeReaction {
            judge,
            reaction,
            balance,
            predict_mechanism,
            compute_thermodynamics,
        } => {
            let analysis =
                analyze_reaction(&reaction, balance, predict_mechanism, compute_thermodynamics, judge)
                    .await?;
            ("AnalyzeReaction", ChemistryResult::Reaction(analysis))
        }

        ChemistryAction::PredictProperties { molecule, properties, judge } => {
            let predictions = predict_properties(&molecule, &properties, judge).await?;
            ("PredictProperties", ChemistryResult::Properties(predictions))
        }

        ChemistryAction::FindSubstructure { molecule, pattern, judge } => {
            let result = find_substructure(&molecule, &pattern, judge).await?;
            ("FindSubstructure", ChemistryResult::Substructure(result))
        }

        ChemistryAction::CompareMolecules {
            molecule1,
            molecule2,
            method,
        } => {
            let result = compare_molecules(&molecule1, &molecule2, method).await?;
            ("CompareMolecules", ChemistryResult::Similarity(result))
        }

        ChemistryAction::CreateGraph {
            analysis,
            project_id,
            graph_name,
            judge,
        } => {
            let mut graph = create_graph(analysis, project_id, graph_name, judge).await?;
            let stored = persist_chemistry_graph(&mut graph).await;
            if let Err(e) = stored.as_ref() {
                eprintln!("chemistry CreateGraph: ZSEI persistence failed: {e}");
                // 2026-12-19 (master prompt 0.14, no fake success): the failure is recorded on the graph that still returns (it was only printed, so the creation reported none)
                graph.metadata.persist_error = Some(format!("ZSEI persistence failed: {e}"));
            }
            // 2026-12-18 (master prompt 0.13 B): a structural creation (the judge off) keeps its own input beside the stored graph for its judged pass (`EnrichGraph`)
            if stored.is_ok() {
                let _ = graph_enrich::after_creation("chemistry", true, Some(graph.graph_id), judge);
            }
            ("CreateGraph", ChemistryResult::Graph(graph))
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        ChemistryAction::EnrichGraph { graph_id, judge } => enrich_graph(graph_id, judge).await?,

        ChemistryAction::UpdateGraph { graph_id, updates } => {
            let graph = update_graph(graph_id, updates).await?;
            ("UpdateGraph", ChemistryResult::Graph(graph))
        }

        ChemistryAction::QueryGraph { graph_id, query } => {
            let result = query_graph(graph_id, query).await?;
            ("QueryGraph", ChemistryResult::Query(result))
        }

        ChemistryAction::GetGraph { graph_id } => {
            let graph = get_graph(graph_id).await?;
            ("GetGraph", ChemistryResult::Graph(graph))
        }

        ChemistryAction::LinkToModality {
            chemistry_graph_id,
            target_graph_id,
            target_modality,
            relationship,
        } => {
            let link = link_to_modality(
                chemistry_graph_id,
                target_graph_id,
                &target_modality,
                relationship,
            )
            .await?;
            ("LinkToModality", ChemistryResult::Link(link))
        }

        ChemistryAction::TriggerSemanticHook {
            graph_id,
            hook_type,
            options,
        } => {
            let result = trigger_semantic_hook(graph_id, hook_type, options).await?;
            ("TriggerSemanticHook", ChemistryResult::Hook(result))
        }
    };

    let output = ChemistryModalityOutput {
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

// ----------------------------------------------------------------------------
// HONEST ANALYSIS (2026-10-31): every value below is parsed or computed from
// the supplied input, or reported absent with a reason. The former
// implementation returned a hard-coded methanol (CH4O, MW 32.04, a 2-atom
// "MMFF94-optimized" structure at 1.43 A / -115.5 kcal/mol, invented
// properties and drug-likeness) for ANY input; none of that exists any more.
// Built and tested locally.
// ----------------------------------------------------------------------------

enum Loaded {
    Mol(molparse::ParsedMol, Option<String>),
    Formula(std::collections::BTreeMap<String, u32>, &'static str),
}

fn load_molecule(m: &MoleculeData) -> Result<Loaded, String> {
    match m {
        MoleculeData::SMILES(s) => Ok(Loaded::Mol(molparse::parse_smiles(s)?, Some(s.trim().to_string()))),
        MoleculeData::MolFile(s) => Ok(Loaded::Mol(molparse::parse_molfile(s)?, None)),
        MoleculeData::XYZ(s) => Ok(Loaded::Mol(molparse::parse_xyz(s)?, None)),
        MoleculeData::PDB(s) => Ok(Loaded::Mol(molparse::parse_pdb_small(s)?, None)),
        MoleculeData::Formula(s) => Ok(Loaded::Formula(molparse::parse_formula(s)?, "formula")),
        MoleculeData::InChI(s) => {
            let t = s.trim();
            let rest = t.strip_prefix("InChI=").ok_or_else(|| "InChI must start with 'InChI='".to_string())?;
            let mut parts = rest.split('/');
            let _version = parts.next();
            let f = parts.next().ok_or_else(|| "InChI has no formula layer".to_string())?;
            Ok(Loaded::Formula(molparse::parse_formula(f)?, "inchi-formula-layer"))
        }
        MoleculeData::Name(_) | MoleculeData::CAS(_) => Err(
            "name/CAS lookup needs a chemical database and network access, which this pipeline does not have (use chem-mcp / PubChem); no structure is guessed"
                .to_string(),
        ),
    }
}

fn bond_type_for(order: f32, aromatic: bool) -> BondType {
    if aromatic {
        return BondType::Aromatic;
    }
    if (order - 1.0).abs() < 1e-6 {
        BondType::Single
    } else if (order - 2.0).abs() < 1e-6 {
        BondType::Double
    } else if (order - 3.0).abs() < 1e-6 {
        BondType::Triple
    } else if (order - 4.0).abs() < 1e-6 {
        BondType::Quadruple
    } else {
        BondType::Unknown
    }
}

fn analysis_from_formula(
    counts: std::collections::BTreeMap<String, u32>,
    source: &str,
    molecule_id: String,
    generate_3d: bool,
) -> MoleculeAnalysis {
    let mut notes = vec!["formula-only input: no atoms, bonds or geometry are available".to_string()];
    let masses = molparse::masses(&counts);
    if masses.is_none() {
        notes.push("an element is missing from the pipeline's element table: mass unresolved".to_string());
    }
    let heavy: u32 = counts.iter().filter(|(k, _)| k.as_str() != "H").map(|(_, v)| *v).sum();
    let (mw, em) = masses.unwrap_or((0.0, 0.0));
    MoleculeAnalysis {
        molecule_id,
        name: None,
        iupac_name: None,
        formula: molparse::hill(&counts),
        smiles: String::new(),
        inchi: None,
        inchi_key: None,
        molecular_weight: mw,
        exact_mass: em,
        atoms: vec![],
        bonds: vec![],
        rings: vec![],
        functional_groups: vec![],
        stereochemistry: None,
        structure: None,
        properties: MolecularProperties { heavy_atom_count: heavy, ..MolecularProperties::default() },
        properties_computed: false,
        structure_3d: None,
        drug_likeness: None,
        source_format: source.to_string(),
        hydrogens_resolved: true,
        mass_resolved: masses.is_some(),
        ring_count: None,
        geometry: None,
        structure_3d_absent_reason: if generate_3d {
            Some("formula-only input has no structure; no conformer generator in this pipeline (use chem-mcp/RDKit)".to_string())
        } else {
            None
        },
        claim_judgements: Vec::new(),
        notes,
    }
}

fn analysis_from_parsed(
    mol: &molparse::ParsedMol,
    molecule_id: String,
    compute_properties: bool,
    find_groups: bool,
    generate_3d: bool,
    smiles_in: Option<String>,
) -> MoleculeAnalysis {
    let n = mol.atoms.len();
    let comp = molparse::composition(mol);
    let mut notes = mol.notes.clone();
    let masses = molparse::masses(&comp.counts);
    let mass_resolved = masses.is_some() && comp.hydrogens_resolved;
    if masses.is_none() {
        notes.push("an element is missing from the pipeline's element table: mass unresolved".to_string());
    }
    if !comp.hydrogens_resolved {
        notes.push("hydrogens are unresolved: the formula lists heavy atoms only and molecular_weight / exact_mass are not reported (0.0 with mass_resolved=false)".to_string());
    }
    let (mw, em) = if mass_resolved { masses.unwrap_or((0.0, 0.0)) } else { (0.0, 0.0) };

    let in_ring_bond = molparse::ring_bonds(n, &mol.bonds);
    let rot_flags = molparse::rotatable_flags(mol, &in_ring_bond);
    let mut in_ring_atom = vec![false; n];
    for (bi, b) in mol.bonds.iter().enumerate() {
        if in_ring_bond.get(bi).copied().unwrap_or(false) {
            in_ring_atom[b.a] = true;
            in_ring_atom[b.b] = true;
        }
    }
    let geom = molparse::geometry(mol);
    let frame = format!("molecule:{}", molecule_id);

    let mut explicit_h = vec![0u8; n];
    for b in &mol.bonds {
        if mol.atoms[b.a].element == "H" && mol.atoms[b.b].element != "H" {
            explicit_h[b.b] = explicit_h[b.b].saturating_add(1);
        }
        if mol.atoms[b.b].element == "H" && mol.atoms[b.a].element != "H" {
            explicit_h[b.a] = explicit_h[b.a].saturating_add(1);
        }
    }

    let atoms: Vec<Atom> = mol
        .atoms
        .iter()
        .enumerate()
        .map(|(i, a)| Atom {
            atom_id: i,
            element: a.element.clone(),
            atomic_number: molparse::element(&a.element).map(|e| e.z).unwrap_or(0),
            formal_charge: a.charge,
            implicit_hydrogens: a.implicit_h.unwrap_or(0),
            explicit_hydrogens: explicit_h[i],
            // native perception (ported from the removed RDKit path): None = bond orders not perceived → Unspecified
            hybridization: match molparse::hybridization(mol, i) { Some("S") => Hybridization::S, Some("SP") => Hybridization::SP, Some("SP2") => Hybridization::SP2, Some("SP3") => Hybridization::SP3, _ => Hybridization::Unspecified },
            is_aromatic: a.aromatic,
            is_in_ring: in_ring_atom[i],
            isotope: a.isotope,
            position: a.pos.map(|p| Position3D { x: p[0], y: p[1], z: p[2] }),
            partial_charge: a.partial,
        })
        .collect();

    let bonds: Vec<Bond> = mol
        .bonds
        .iter()
        .enumerate()
        .map(|(bi, b)| Bond {
            bond_id: bi,
            atom1_id: b.a,
            atom2_id: b.b,
            bond_type: bond_type_for(b.order, b.aromatic),
            bond_order: b.order,
            is_aromatic: b.aromatic,
            is_in_ring: in_ring_bond.get(bi).copied().unwrap_or(false),
            stereo: None,
            is_rotatable: rot_flags.get(bi).copied().unwrap_or(false),
            bond_length: geom.as_ref().and_then(|g| g.bond_lengths.iter().find(|(i, _)| *i == bi).map(|(_, l)| *l)),
        })
        .collect();

    let orders_perceived = !mol.bonds.is_empty() && mol.bonds.iter().all(|b| b.order > 0.0);
    let heavy_atoms = mol.atoms.iter().filter(|a| a.element != "H").count() as u32;
    let total_charge: i32 = mol.atoms.iter().map(|a| a.charge).sum();

    let properties = if compute_properties {
        let hba = mol.atoms.iter().filter(|a| a.element == "N" || a.element == "O").count() as u32;
        let hbd = if comp.hydrogens_resolved {
            mol.atoms
                .iter()
                .enumerate()
                .filter(|(i, a)| (a.element == "N" || a.element == "O") && (a.implicit_h.unwrap_or(0) as u32 + explicit_h[*i] as u32) >= 1)
                .count() as u32
        } else {
            notes.push("h_bond_donors not computed: hydrogens unresolved".to_string());
            0
        };
        let rot = if orders_perceived {
            rot_flags.iter().filter(|r| **r).count() as u32
        } else {
            if !mol.bonds.is_empty() {
                notes.push("rotatable_bonds not computed: bond orders were not perceived".to_string());
            }
            0
        };
        // TPSA is a sum of tabulated polar-fragment contributions (Ertl 2000): computed where every polar atom's environment is in the table, otherwise absent with the reason
        let tpsa = match molparse::tpsa(mol) { Ok(v) => Some(v), Err(why) => { notes.push(format!("tpsa not computed: {why}")); None } };
        // logP and molar refractivity: Wildman-Crippen, a sum of tabulated atom contributions typed by SMARTS (2026-12-15); an atom the table does not type is named
        let (log_p, molar_refractivity) = match crippen::compute(mol) {
            Ok(c) => { if !c.unmatched.is_empty() { notes.push(format!("Crippen: {} atom(s) matched no table pattern and contribute nothing (indices {:?})", c.unmatched.len(), c.unmatched)); } (Some(c.log_p), Some(c.molar_refractivity)) }
            Err(why) => { notes.push(format!("log_p / molar_refractivity not computed: {why}")); (None, None) }
        };
        notes.push("pKa, solubility, melting / boiling point and complexity are experimental or model quantities and are not computed by this pipeline".to_string());
        MolecularProperties {
            h_bond_donors: hbd,
            h_bond_acceptors: hba,
            rotatable_bonds: rot,
            heavy_atom_count: heavy_atoms,
            total_charge,
            tpsa,
            log_p,
            molar_refractivity,
            ..MolecularProperties::default()
        }
    } else {
        MolecularProperties::default()
    };

    let functional_groups = if find_groups {
        if !comp.hydrogens_resolved {
            notes.push("functional groups that need hydrogens (hydroxyl, carboxylic acid) are only reported when hydrogens are resolved".to_string());
        }
        molparse::functional_groups(mol)
            .into_iter()
            .map(|g| FunctionalGroup { name: g.name.to_string(), smarts: g.smarts.to_string(), atoms: g.atoms, group_class: g.class.to_string(), count: 1 })
            .collect()
    } else {
        vec![]
    };

    let components = molparse::components(n, &mol.bonds);
    let ring_count = if n > 0 { Some((mol.bonds.len() + components).saturating_sub(n)) } else { None };
    if ring_count.unwrap_or(0) > 0 {
        notes.push("`rings` = the minimum cycle basis (SSSR), enumerated natively".to_string());
    }
    let smiles = match smiles_in {
        Some(s) => s,
        None => {
            notes.push("no SMILES writer in this pipeline: `smiles` is empty for non-SMILES input".to_string());
            String::new()
        }
    };

    let (structure_3d, structure_3d_absent_reason) = match (&geom, mol.has_coords) {
        (Some(_), true) => (
            Some(Structure3D {
                coordinates: mol.atoms.iter().filter_map(|a| a.pos.map(|p| Position3D { x: p[0], y: p[1], z: p[2] })).collect(),
                conformation: "as_supplied".to_string(),
                energy: None,
                is_minimized: false,
                force_field: None,
            }),
            None,
        ),
        _ if generate_3d => (
            None,
            Some("the input carries no 3D coordinates and this pipeline has no conformer generator (use chem-mcp/RDKit); coordinates are never invented".to_string()),
        ),
        _ => (None, None),
    };

    let geometry = geom.map(|g| MoleculeGeometry {
        frame,
        unit: "angstrom".to_string(),
        centre: g.centre,
        bbox_min: g.bbox_min,
        bbox_max: g.bbox_max,
        bond_angles: g.angles.iter().map(|(a, c, b, d)| BondAngle { atom_a: *a, centre: *c, atom_b: *b, degrees: *d }).collect(),
        bond_angles_truncated: g.angles_truncated,
        near_contacts: g.near_contacts.iter().map(|(a, b, d)| NearContact { atom_a: *a, atom_b: *b, distance: *d }).collect(),
        near_contacts_total: g.near_total,
        near_cutoff_angstrom: molparse::NEAR_CUTOFF,
        notes: g.notes.clone(),
    });

    MoleculeAnalysis {
        molecule_id,
        name: None,
        iupac_name: None,
        formula: molparse::hill(&comp.counts),
        smiles,
        inchi: None,
        inchi_key: None,
        molecular_weight: mw,
        exact_mass: em,
        atoms,
        bonds,
        // native SSSR (ported from the removed RDKit path): every ring of the minimum cycle basis; aromatic = every ring atom aromatic
        rings: molparse::sssr(mol.atoms.len(), &mol.bonds).into_iter().enumerate().map(|(ri, ra)| Ring { ring_id: format!("ring{ri}"), size: ra.len(), is_aromatic: ra.iter().all(|&a| mol.atoms[a].aromatic), atoms: ra, name: None }).collect(),
        functional_groups,
        stereochemistry: None,
        structure: Some(structure::features(mol)),
        properties, properties_computed: compute_properties,
        structure_3d,
        drug_likeness: None,
        source_format: mol.source.clone(),
        hydrogens_resolved: comp.hydrogens_resolved,
        mass_resolved,
        ring_count,
        geometry,
        structure_3d_absent_reason,
        claim_judgements: Vec::new(),
        notes,
    }
}

async fn analyze_molecule(
    molecule: &MoleculeData,
    compute_properties: bool,
    find_functional_groups: bool,
    generate_3d: bool,
    judge: bool,
) -> Result<MoleculeAnalysis, String> {
    let id = format!("mol_{}", generate_graph_id());
    match load_molecule(molecule)? {
        Loaded::Mol(mut m, smiles) => {
            let mut verdicts = judge_borderline_bonds(&mut m, judge).await;
            let mut analysis = analysis_from_parsed(&m, id, compute_properties, find_functional_groups, generate_3d, smiles);
            // 2026-12-25 (master prompt 0.14, W1.3e): the action judged one thing (a borderline bond) and returned every other claim its rules derive as settled. Now every
            // claim is asked at the site the graph build asks it at, with the molecule beside it, and each verdict is kept beside its claim. Without the judge the claims
            // stand and the notes say they were not judged.
            if judge {
                judge_molecule_claims(&mut analysis).await;
            } else {
                let derived = molecule_claims(&analysis).len();
                if derived > 0 { analysis.notes.push(format!("{derived} claim(s) of this analysis are derived by rules and were NOT judged: the call did not ask for the judge")); }
            }
            analysis.claim_judgements.append(&mut verdicts);
            Ok(analysis)
        }
        Loaded::Formula(counts, src) => Ok(analysis_from_formula(counts, src, id, generate_3d)),
    }
}

/// E10 §A 45 (2026-12-01): the distance rule (0.4 Å < d < r_i + r_j + 0.45 Å) stays the stated heuristic; a pair within ±0.15 Å of the
/// cutoff is BORDERLINE and, when judging is asked, is judged "is there a covalent bond?" (strength-N yes/no; the elements, distance, radii
/// sum and cutoff in the question). YES adds / keeps the bond, NO removes / leaves it out. Every borderline pair is reported in the notes
/// (judged or not), so a rule decision near its edge is never presented as certain.
/// 2026-12-25 (master prompt 0.14, W1.3e): returns the verdict on each pair, kept beside the claim in the result's `claim_judgements`.
async fn judge_borderline_bonds(m: &mut molparse::ParsedMol, judge_on: bool) -> Vec<ClaimJudgement> {
    let mut verdicts: Vec<ClaimJudgement> = Vec::new();
    let pairs = std::mem::take(&mut m.borderline_bonds);
    for (a, b, d, cutoff) in pairs {
        let (ea, eb) = (m.atoms[a].element.clone(), m.atoms[b].element.clone());
        let present = m.bonds.iter().position(|x| (x.a.min(x.b), x.a.max(x.b)) == (a.min(b), a.max(b)));
        if !judge_on {
            m.notes.push(format!("borderline distance {ea}{a}–{eb}{b} = {d:.3} Å (rule cutoff {cutoff:.3} Å): {} by the rule, not judged", if present.is_some() { "bonded" } else { "not bonded" }));
            continue;
        }
        let q = format!(
            "In a molecular geometry, atom {a} ({ea}) and atom {b} ({eb}) are {d:.3} Å apart. The distance rule bonds atoms closer than the sum of \
             their covalent radii + 0.45 Å = {cutoff:.3} Å here, so this pair sits at the edge of the rule. Is there a COVALENT BOND between them?");
        let yes = judge::confirm(|p: String| model_call::ask("chemistry", "borderline_bond", p, 20), &q, true).await;
        // 2026-12-16: the verdict was never recorded. 2026-12-25: it is kept beside the claim in the result as well (`claim_judgements`).
        let record = judge::verdict_record("chemistry:borderline_bond", "interatomic distance within 0.15 A of the covalent-radius cutoff", &q, yes);
        match (yes, present) {
            (true, None) => {
                if m.bond_dir.len() == m.bonds.len() && !m.bond_dir.is_empty() { m.bond_dir.push(None); } // keep the per-bond table aligned
                m.bonds.push(molparse::PBond { a: a.min(b), b: a.max(b), order: 0.0, aromatic: false });
            }
            (false, Some(i)) => {
                if i < m.bond_dir.len() { m.bond_dir.remove(i); } // keep the per-bond table aligned
                m.bonds.remove(i);
            }
            _ => {}
        }
        verdicts.push(ClaimJudgement { of: format!("bonds between atoms {a} and {b}"), index: None, site: "chemistry:borderline_bond".to_string(), claim: q, judged: Some(yes), judgement: record });
        m.notes.push(format!("borderline distance {ea}{a}–{eb}{b} = {d:.3} Å (rule cutoff {cutoff:.3} Å): judged {} (strength {})",
            if yes { "BONDED" } else { "NOT bonded" }, k_validation::configured_strength()));
    }
    verdicts
}

/// 2026-12-25 (master prompt 0.14, W1.3e): the computed properties of a molecule analysis as the graph build states them: (name, value, unit, method). They are
/// calculations with a stated method, not measurements. Empty when the properties were not computed.
fn computed_property_items(molecule: &MoleculeAnalysis) -> Vec<(&'static str, Value, &'static str, &'static str)> {
    let mut items: Vec<(&'static str, Value, &'static str, &'static str)> = Vec::new();
    if !molecule.properties_computed { return items; }
    let pr = &molecule.properties;
    let note_has = |s: &str| molecule.notes.iter().any(|n| n.starts_with(s));
    if let Some(v) = pr.log_p { items.push(("log_p", Value::from(v), "log10 (dimensionless)", "Wildman-Crippen atom contributions, typed by SMARTS (crippen.rs): a sum over atoms")); }
    if let Some(v) = pr.molar_refractivity { items.push(("molar_refractivity", Value::from(v), "cm3/mol", "Wildman-Crippen atom contributions (crippen.rs): a sum over atoms")); }
    if let Some(v) = pr.tpsa { items.push(("tpsa", Value::from(v), "angstrom^2", "Ertl 2000 polar-fragment table (molparse::tpsa): a sum over polar atoms")); }
    if !note_has("h_bond_donors not computed") { items.push(("h_bond_donors", Value::from(pr.h_bond_donors), "count", "nitrogen / oxygen atoms bearing at least one hydrogen")); }
    items.push(("h_bond_acceptors", Value::from(pr.h_bond_acceptors), "count", "all nitrogen and oxygen atoms"));
    if !note_has("rotatable_bonds not computed") { items.push(("rotatable_bonds", Value::from(pr.rotatable_bonds), "count", "single non-ring bonds between non-terminal heavy atoms, from perceived bond orders")); }
    items.push(("heavy_atom_count", Value::from(pr.heavy_atom_count), "count", "atoms that are not hydrogen"));
    items.push(("total_charge", Value::from(pr.total_charge), "elementary charge", "sum of the formal charges"));
    items
}

/// 2026-12-25 (master prompt 0.14, W1.3e): every claim an analysis derives by rule, in the order of the result: (the site it is asked at, where it is in the result,
/// the claim, the claim's own atoms). What the input states (an element, a formal charge, a stated parity, an aromatic flag) is not a claim and is not listed.
fn molecule_claims(a: &MoleculeAnalysis) -> Vec<(&'static str, String, String, Vec<usize>)> {
    let mut c: Vec<(&'static str, String, String, Vec<usize>)> = Vec::new();
    let list = |s: &str, i: usize| format!("{s}[{i}]");
    let shown = |i: usize| a.atoms.get(i).map(|x| format!("{}{}", x.element, if x.formal_charge != 0 { format!("({:+})", x.formal_charge) } else { String::new() })).unwrap_or_default();
    for (i, x) in a.functional_groups.iter().enumerate() {
        c.push(("chemistry:functional_group", list("functional_groups", i), format!("Atoms {} of this molecule form the functional group {} (class {}; the library's definition is the SMARTS {})", x.atoms.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", "), x.name, x.group_class, x.smarts), x.atoms.clone()));
    }
    for (name, value, unit, method) in computed_property_items(a) {
        c.push(("chemistry:computed_property", format!("properties.{name}"), format!("The {name} of this molecule is {value} {unit}, calculated as: {method}"), Vec::new()));
    }
    for (i, ring) in a.rings.iter().enumerate() {
        let contested = ring.atoms.iter().any(|&k| a.atoms.get(k).map(|x| x.formal_charge != 0 || matches!(x.element.as_str(), "S" | "Se" | "P" | "As")).unwrap_or(false));
        c.push(("chemistry:ring_aromaticity", list("rings", i), format!("A ring of {} atoms ({}) in this molecule. A rule based on the Hückel 4n+2 count on the stated bonds says this ring is {}aromatic{}", ring.size, ring.atoms.iter().map(|&k| shown(k)).collect::<Vec<_>>().join(" "), if ring.is_aromatic { "" } else { "not " }, if contested { ", but the ring has a charged atom or an S / P / Se / As atom, where the rule leans on an assumption about its electrons" } else { "" }), ring.atoms.clone()));
    }
    for (i, x) in a.atoms.iter().enumerate() {
        if !matches!(x.hybridization, Hybridization::Unspecified) {
            let bonds = a.bonds.iter().filter(|b| b.atom1_id == i || b.atom2_id == i).map(|b| format!("{}{:?}", if b.is_aromatic { "aromatic " } else { "" }, b.bond_type)).collect::<Vec<_>>().join(", ");
            c.push(("chemistry:hybridization", list("atoms", i), format!("Atom {} is {} by the perception rule on its stated bonds ({}{}){}.", shown(i), format!("{:?}", x.hybridization), bonds, if x.implicit_hydrogens > 0 { format!("; {} implicit H", x.implicit_hydrogens) } else { String::new() }, if bonds.is_empty() { " (an isolated atom: the rule names its hybridization from its element)" } else { "" }), vec![i]));
        }
        if a.hydrogens_resolved {
            c.push(("chemistry:implicit_hydrogens", list("atoms", i), format!("Atom {} carries {} implicit hydrogen(s) by the valence rule on its stated bonds.", shown(i), x.implicit_hydrogens), vec![i]));
        }
    }
    for (i, b) in a.bonds.iter().enumerate() {
        if b.bond_order > 0.0 {
            c.push(("chemistry:rotatable_bond", list("bonds", i), format!("The bond between atoms {} and {} is {}rotatable, by the definition (a single bond, not in a ring, between two non-terminal heavy atoms).", shown(b.atom1_id), shown(b.atom2_id), if b.is_rotatable { "" } else { "not " }), vec![b.atom1_id, b.atom2_id]));
        }
    }
    if let Some(st) = &a.structure {
        for (i, x) in st.stereocentres.iter().enumerate() {
            c.push(("chemistry:stereocentre", list("structure.stereocentres", i), format!("This molecule has a stereocentre: tetrahedral {} atom {}: four constitutionally different substituents{}.", x.element, x.atom, x.stated_parity.as_ref().map(|p| format!("; the file states parity {p}")).unwrap_or_else(|| "; the file states no parity".into())), vec![x.atom]));
        }
        for (i, x) in st.resonance_sites.iter().enumerate() {
            c.push(("chemistry:resonance_site", list("structure.resonance_sites", i), format!("This molecule has a resonance site: the pair on atom {} delocalises over atom {} = atom {} ({}).", x.donor, x.middle, x.acceptor, x.kind), vec![x.donor, x.middle, x.acceptor]));
        }
        if let Some(forms) = st.resonance_forms.as_ref() {
            if let Some(listed) = forms["other_forms"].as_array() {
                for (i, f) in listed.iter().enumerate() {
                    c.push(("chemistry:resonance_form", format!("structure.resonance_forms.other_forms[{i}]"), format!("Under the stated convention ({}), this molecule has another resonance form beside the drawn one; the bonds and charges that differ from the drawn form: {f}.", forms["convention"].as_str().unwrap_or("")), Vec::new()));
                }
            }
        }
        for (i, x) in st.double_bond_stereo.iter().enumerate() {
            c.push(("chemistry:stereo_double_bond", list("structure.double_bond_stereo", i), format!("This molecule has a stereo double bond: double bond {}={} with two different substituents on each end{}.", x.a, x.b, x.stated.as_ref().map(|s| format!("; the file states {s}")).unwrap_or_else(|| "; the file states no configuration".into())), vec![x.a, x.b]));
        }
        for (i, x) in st.tautomer_sites.iter().enumerate() {
            c.push(("chemistry:tautomer_site", list("structure.tautomer_sites", i), format!("This molecule has a tautomer site: H on atom {} could shift to atom {} across atom {} ({}){}.", x.donor, x.acceptor, x.middle, x.kind, if x.degenerate == Some(true) { "; the move gives the same compound" } else { "" }), vec![x.donor, x.middle, x.acceptor]));
        }
        if st.fragments.len() > 1 {
            for (i, x) in st.fragments.iter().enumerate() {
                c.push(("chemistry:fragment", list("structure.fragments", i), format!("This record has several components. A component of {} atoms, net charge {:+}{}{}.", x.atoms.len(), x.net_charge, x.formula.as_ref().map(|f| format!(" ({f})")).unwrap_or_default(), if x.nominated_parent { " (nominated parent: the component with the most heavy atoms)" } else { "" }), x.atoms.clone()));
            }
        }
        for (i, x) in st.features.iter().enumerate() {
            c.push(("chemistry:pharmacophore_feature", list("structure.features", i), format!("This molecule has a pharmacophore feature: {} on atom(s) {:?}.", x.kind, x.atoms), x.atoms.clone()));
        }
        for (i, x) in st.smarts_groups.iter().enumerate() {
            c.push(("chemistry:smarts_group", list("structure.smarts_groups", i), format!("The group {} is present: the library's SMARTS {} starts at atom(s) {} of this molecule.", x.name, x.smarts, x.anchors.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ")), x.anchors.clone()));
        }
        if let Some(mx) = &st.maccs {
            for key in &mx.computed {
                let set = mx.bits.contains(key);
                let how = match *key { 125 => "more than one ring whose atoms are all aromatic".to_string(), 166 => "more than one connected component".to_string(), _ => crate::maccs::MACCS.iter().find(|e| e.0 == *key).map(|e| format!("its SMARTS {}", e.1)).unwrap_or_else(|| "the published definition".to_string()) };
                c.push(("chemistry:maccs_key", format!("structure.maccs (key {key})"), format!("MACCS key {key} of this molecule is {} ({how}).", if set { "SET" } else { "NOT set" }), Vec::new()));
            }
        }
    }
    c
}

/// 2026-12-25 (master prompt 0.14, W1.3e): every claim is asked at its site with the molecule beside it (the graph build's question), and the verdict is kept beside
/// the claim in `claim_judgements`. A claim that got no verdict keeps `judged: None` (never an invented one).
async fn judge_molecule_claims(a: &mut MoleculeAnalysis) {
    let claims = molecule_claims(a);
    let noms: Vec<judge::Nomination> = claims.iter().enumerate().map(|(i, (site, _, question, focus))| {
        judge::Nomination { id: i as u64, site: *site, nominated_by: "a rule of this pipeline on the parsed structure".to_string(), question: format!("{question}.\n{}\nIs this claim correct for this molecule as stated?", molecule_context(a, focus)) }
    }).collect();
    let mut rows: Vec<ClaimJudgement> = claims.iter().map(|(site, of, question, _)| {
        ClaimJudgement { of: of.clone(), index: None, site: site.to_string(), claim: question.clone(), judged: None, judgement: serde_json::json!({ "verdict": "none", "note": "no verdict came back; the claim is unchanged and says it was not judged" }) }
    }).collect();
    let ask = |site: &str, p: String| { let site = site.to_string(); async move { model_call::ask("chemistry", &site, p, 20).await } };
    for (id, verdict, yes) in judge::judge_nominations(&noms, ask).await {
        if let Some(row) = rows.get_mut(id as usize) { row.judged = Some(yes); row.judgement = verdict; }
    }
    let asked = rows.len();
    let answered = rows.iter().filter(|r| r.judged.is_some()).count();
    let refused = rows.iter().filter(|r| r.judged == Some(false)).count();
    a.notes.push(format!("{asked} claim(s) derived by rules were each asked at their site with the molecule beside them: {answered} got a verdict, {refused} of those NO (each verdict is beside its claim in claim_judgements; the claims themselves are unchanged)"));
    a.claim_judgements = rows;
}

fn element_counts_of(m: &MoleculeData) -> Result<(std::collections::BTreeMap<String, u32>, bool), String> {
    match load_molecule(m)? {
        Loaded::Mol(p, _) => {
            let c = molparse::composition(&p);
            Ok((c.counts, c.hydrogens_resolved))
        }
        Loaded::Formula(c, _) => Ok((c, true)),
    }
}

/// Smallest whole coefficients that conserve every element: the null space of the (element × species) matrix, products negated.
/// `counts[..reactants]` are reactants. Err says why there is no single answer.
fn balance_coefficients(counts: &[std::collections::BTreeMap<String, u32>], reactants: usize) -> Result<Vec<u64>, String> {
    fn gcd(a: i128, b: i128) -> i128 { if b == 0 { a.abs() } else { gcd(b, a % b) } }
    let n = counts.len();
    let elements: std::collections::BTreeSet<&String> = counts.iter().flat_map(|c| c.keys()).collect();
    let mut rows: Vec<Vec<i128>> = elements.iter().map(|e| counts.iter().enumerate().map(|(j, c)| {
        let v = c.get(*e).copied().unwrap_or(0) as i128;
        if j < reactants { v } else { -v }
    }).collect()).collect();
    // fraction-free Gauss–Jordan over the integers, each row reduced by its greatest common divisor
    let (mut pivots, mut r) = (Vec::new(), 0);
    for c in 0..n {
        let Some(p) = (r..rows.len()).find(|&i| rows[i][c] != 0) else { continue };
        rows.swap(r, p);
        for i in 0..rows.len() {
            if i == r || rows[i][c] == 0 { continue; }
            let (a, b) = (rows[r][c], rows[i][c]);
            for k in 0..n { rows[i][k] = rows[i][k].checked_mul(a).and_then(|x| rows[r][k].checked_mul(b).and_then(|y| x.checked_sub(y))).ok_or("the element counts are too large to solve exactly")?; }
            let g = rows[i].iter().fold(0, |g, &x| gcd(g, x));
            if g > 1 { for x in rows[i].iter_mut() { *x /= g; } }
        }
        pivots.push(c);
        r += 1;
    }
    let free: Vec<usize> = (0..n).filter(|c| !pivots.contains(c)).collect();
    if free.is_empty() { return Err("no coefficients conserve every element: a species is missing".to_string()); }
    if free.len() > 1 { return Err(format!("the species allow {} independent equations: not one answer", free.len())); }
    let f = free[0];
    // x_f = L, and each pivot row gives its variable
    let mut l: i128 = 1;
    for (i, &p) in pivots.iter().enumerate() {
        let (a, b) = (rows[i][p], rows[i][f]);
        let need = (a / gcd(a, b)).abs();
        l = l / gcd(l, need) * need;
    }
    let mut x = vec![0i128; n];
    x[f] = l;
    for (i, &p) in pivots.iter().enumerate() { x[p] = -rows[i][f] * l / rows[i][p]; }
    if x.iter().any(|&v| v <= 0) { return Err("conserving the elements would need a species on the other side or none of it: check the species".to_string()); }
    let g = x.iter().fold(0, |g, &v| gcd(g, v));
    Ok(x.iter().map(|&v| (v / g) as u64).collect())
}

/// The balanced equation from the species as given; reagents join the reactants only when that is what makes one answer possible.
fn balanced_equation(reaction: &ReactionData) -> Result<String, String> {
    let mut why = String::new();
    for with_reagents in [false, true] {
        if with_reagents && reaction.reagents.is_empty() { break; }
        let left: Vec<&MoleculeData> = reaction.reactants.iter().chain(with_reagents.then_some(&reaction.reagents).into_iter().flatten()).collect();
        let species: Vec<&MoleculeData> = left.iter().copied().chain(reaction.products.iter()).collect();
        let mut counts = Vec::new();
        for m in &species {
            let (c, resolved) = element_counts_of(m)?;
            if !resolved { return Err("a species has unresolved hydrogens".to_string()); }
            counts.push(c);
        }
        if reaction.reactants.is_empty() || reaction.products.is_empty() { return Err("a side is empty".to_string()); }
        match balance_coefficients(&counts, left.len()) {
            Ok(x) => {
                let name = |m: &MoleculeData, i: usize| {
                    let text = match m {
                        MoleculeData::SMILES(s) => s.trim().to_string(),
                        _ => counts[i].iter().map(|(e, n)| if *n == 1 { e.clone() } else { format!("{e}{n}") }).collect(),
                    };
                    if x[i] == 1 { text } else { format!("{} {text}", x[i]) }
                };
                let part = |from: usize, to: usize| (from..to).map(|i| name(species[i], i)).collect::<Vec<_>>().join(" + ");
                return Ok(format!("{} -> {}", part(0, left.len()), part(left.len(), species.len())));
            }
            Err(e) => why = e,
        }
    }
    Err(why)
}

/// 2026-12-25 (master prompt 0.14, W1.3e): the heavy-atom bonds of one atom in words ("C1 single, O2 double"), for the judges of an atom mapping and of the reaction class.
fn bond_words(m: &molparse::ParsedMol, atom: usize) -> String {
    m.bonds.iter().filter(|b| b.a == atom || b.b == atom).filter_map(|b| {
        let j = if b.a == atom { b.b } else { b.a };
        let e = m.atoms.get(j).map(|a| a.element.as_str()).unwrap_or("");
        (e != "H").then(|| format!("{e}{j} {}", if b.aromatic { "aromatic".to_string() } else if (b.order - 1.0).abs() < 1e-6 { "single".to_string() } else if (b.order - 2.0).abs() < 1e-6 { "double".to_string() } else if (b.order - 3.0).abs() < 1e-6 { "triple".to_string() } else { format!("order {}", b.order) }))
    }).collect::<Vec<_>>().join(", ")
}

/// 2026-12-25 (master prompt 0.14, W1.3e): the reaction centres in words, for the judge of the reaction class and for the result's reader: for each centre, the atom and
/// its heavy-atom bonds on the reactant side and on the product side, under the mapping. `by_map` says the centres are atom-map numbers the reaction SMILES states;
/// else they are 1-based positions in `mapping`.
fn centre_words(reactants: &[molparse::ParsedMol], products: &[molparse::ParsedMol], mapping: &[AtomMapping], centres: &[usize], by_map: bool) -> Vec<String> {
    let with_map = |side: &[molparse::ParsedMol], n: usize| -> Option<(usize, usize)> {
        let want = format!("map:{n}");
        side.iter().enumerate().find_map(|(s, m)| m.atoms.iter().position(|a| a.label.as_deref() == Some(want.as_str())).map(|i| (s, i)))
    };
    let show = |side: &[molparse::ParsedMol], species: usize, atom: usize| -> String {
        let Some(m) = side.get(species) else { return "an atom of a species that is not a SMILES".to_string() };
        let Some(a) = m.atoms.get(atom) else { return "no such atom".to_string() };
        let found = bond_words(m, atom);
        let bonds = if found.is_empty() { "none to a heavy atom".to_string() } else { found };
        format!("{}{atom} with bonds [{bonds}]", a.element)
    };
    let mut out: Vec<String> = Vec::new();
    for &c in centres {
        let placed: Option<(usize, usize, usize, usize)> = if by_map {
            match (with_map(reactants, c), with_map(products, c)) {
                (Some((rs, ri)), Some((ps, pi))) => Some((rs, ri, ps, pi)),
                (Some((rs, ri)), None) => { out.push(format!("atom-map {c}: {} on the reactant side, gone on the product side", show(reactants, rs, ri))); None }
                (None, Some((ps, pi))) => { out.push(format!("atom-map {c}: new on the product side, {}", show(products, ps, pi))); None }
                (None, None) => None,
            }
        } else {
            mapping.get(c.checked_sub(1).unwrap_or(usize::MAX)).map(|x| (x.reactant_molecule, x.reactant_atom, x.product_molecule, x.product_atom))
        };
        if let Some((rs, ri, ps, pi)) = placed {
            out.push(format!("{} on the reactant side; the same atom on the product side: {}", show(reactants, rs, ri), show(products, ps, pi)));
        }
    }
    out
}

async fn analyze_reaction(
    reaction: &ReactionData,
    balance: bool,
    predict_mechanism: bool,
    compute_thermodynamics: bool,
    judge_on: bool,
) -> Result<ReactionAnalysis, String> {
    // Only the element balance is computable from structure. Mechanism,
    // thermodynamics, kinetics, atom mapping and reaction class need a
    // cheminformatics engine / data and are reported ABSENT.
    let mut notes: Vec<String> = Vec::new();
    if predict_mechanism {
        notes.push("mechanism not computed: needs a reaction-mechanism engine (use chem-mcp/RDKit)".to_string());
    }
    if compute_thermodynamics {
        notes.push("thermodynamics and kinetics not computed: need computed or experimental data".to_string());
    }
    // 2026-12-25 (master prompt 0.14, W1.3e): "reaction class is not computed" was written even when the judge then picked a class. The notes say what happened in each case.
    let mut claim_judgements: Vec<ClaimJudgement> = Vec::new();

    let side = |list: &[MoleculeData]| -> Result<(std::collections::BTreeMap<String, u32>, bool), String> {
        let mut total: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
        let mut ok = true;
        for m in list {
            let (c, resolved) = element_counts_of(m)?;
            ok &= resolved;
            for (k, v) in c {
                *total.entry(k).or_insert(0) += v;
            }
        }
        Ok((total, ok))
    };
    let (balance_determined, is_balanced) = match (side(&reaction.reactants), side(&reaction.products)) {
        (Ok((r, rok)), Ok((p, pok))) if rok && pok && !reaction.reactants.is_empty() && !reaction.products.is_empty() => (true, r == p),
        (Ok(_), Ok(_)) => {
            notes.push("element balance undetermined: a species has unresolved hydrogens, or a side is empty".to_string());
            (false, false)
        }
        (Err(e), _) | (_, Err(e)) => {
            notes.push(format!("element balance undetermined: {}", e));
            (false, false)
        }
    };
    let balanced = if balance {
        match balanced_equation(reaction) {
            Ok(equation) => { notes.push("balanced equation: whole-number element conservation (charge is not checked)".to_string()); Some(equation) }
            Err(why) => { notes.push(format!("no balanced equation: {why}")); None }
        }
    } else {
        None
    };
    let reaction_smiles = match &reaction.reaction_smiles {
        Some(s) => s.clone(),
        None => {
            let join = |l: &[MoleculeData]| -> Option<String> {
                let mut parts = Vec::new();
                for m in l {
                    if let MoleculeData::SMILES(s) = m {
                        parts.push(s.trim().to_string());
                    } else {
                        return None;
                    }
                }
                Some(parts.join("."))
            };
            match (join(&reaction.reactants), join(&reaction.products)) {
                (Some(r), Some(p)) => format!("{}>>{}", r, p),
                _ => String::new(),
            }
        }
    };
    // 2026-12-16 (call site 185): atom mapping and reaction centres from the atom-map numbers the reaction SMILES STATES ([CH3:1]); none stated = none computed (a mapping by maximum common
    // substructure would be nominated and judged, never assumed). reaction_centers holds the MAP NUMBERS of the atoms whose set of bonds differs between the sides.
    // 2026-12-25 (master prompt 0.14, W1.3e): whether the mapping is the input's (atom-map numbers the reaction SMILES states; never voted) or the rule's nomination (judged)
    let (mut stated_maps, mut nominated) = (false, false);
    let parsed = |list: &[MoleculeData]| -> Option<Vec<molparse::ParsedMol>> { list.iter().map(|m| match m { MoleculeData::SMILES(s) => molparse::parse_smiles(s).ok(), _ => None }).collect() };
    let (mut mapping, mut centres) = {
        let parse = parsed;
        match (parse(&reaction.reactants), parse(&reaction.products)) {
            (Some(r), Some(p)) => match structure::reaction_centres(&r, &p) {
                Some((c, m)) => { stated_maps = true; notes.push("reaction centres are atom-map numbers of atoms whose bonds change, from the maps the reaction SMILES states".to_string()); (Some(m.into_iter().map(|(rm, ra, pm, pa)| AtomMapping { reactant_molecule: rm, reactant_atom: ra, product_molecule: pm, product_atom: pa }).collect::<Vec<_>>()), c.into_iter().map(|n| n as usize).collect::<Vec<usize>>()) }
                None => match structure::mcs_mapping(&r, &p, 2000) {
                    Some(map) => {
                        nominated = true;
                        let c = structure::centres_from_mapping(&r, &p, &map);
                        notes.push("atom mapping NOMINATED by greedy common-substructure extension (call site 185): not proven maximal; judged only when the call asks for the judge (chemistry:mapping_review on the whole mapping, chemistry:mapping_pair on each pair); reaction_centers are 1-based positions in atom_mapping, not atom-map numbers".to_string());
                        (Some(map.into_iter().map(|(rm, ra, pm, pa)| AtomMapping { reactant_molecule: rm, reactant_atom: ra, product_molecule: pm, product_atom: pa }).collect::<Vec<_>>()), c)
                    }
                    None => { notes.push("atom mapping and reaction centres not computed: the reaction states no atom-map numbers and no common substructure was found".to_string()); (None, vec![]) }
                },
            },
            _ => { notes.push("atom mapping and reaction centres not computed: a species is not a SMILES".to_string()); (None, vec![]) }
        }
    };
    // 2026-12-16: the nominated mapping goes to its judge when judging is asked. NO withdraws it (the proposal stays readable in the notes); a mapping the input states is never put to a vote.
    if judge_on && nominated {
        if let Some(map) = &mapping {
            let element = |list: &[MoleculeData], mol: usize, atom: usize| -> String {
                match list.get(mol) { Some(MoleculeData::SMILES(s)) => molparse::parse_smiles(s).ok().and_then(|m| m.atoms.get(atom).map(|a| a.element.clone())).unwrap_or_else(|| "?".into()), _ => "?".into() }
            };
            let pairs: Vec<String> = map.iter().map(|x| format!("{}[{}] {} -> {}[{}] {}", x.reactant_molecule, x.reactant_atom, element(&reaction.reactants, x.reactant_molecule, x.reactant_atom), x.product_molecule, x.product_atom, element(&reaction.products, x.product_molecule, x.product_atom))).collect();
            let q = format!("Reaction: {reaction_smiles}\nProposed atom mapping (species[atom index, from 0] element, reactant -> product):\n{}\nReaction centres it implies (1-based positions in the list above): {:?}\nIs this atom mapping chemically plausible: every atom keeps its element, and bonds change only where the reaction acts?", pairs.join("\n"), centres);
            let yes = judge::confirm(|p: String| model_call::ask("chemistry", "mapping_review", p, 20), &q, true).await;
            // 2026-12-16: the verdict was recorded under no crate's name and never kept in the result. Now it is `chemistry:mapping_review` and it is kept.
            let record = judge::verdict_record("chemistry:mapping_review", "greedy common-substructure extension", &q, yes);
            claim_judgements.push(ClaimJudgement { of: "atom_mapping".to_string(), index: None, site: "chemistry:mapping_review".to_string(), claim: q.clone(), judged: Some(yes), judgement: record });
            if yes {
                notes.push("the nominated atom mapping was judged plausible (site chemistry:mapping_review)".to_string());
                // 2026-12-25 (master prompt 0.14, W1.3e): the whole-mapping vote was the only one. Now each pair is also asked on its own, with both atoms' own bonds beside
                // it (chemistry:mapping_pair). The mapping is kept whatever the verdicts; each verdict is beside its pair in `claim_judgements`.
                if let (Some(r), Some(p)) = (parsed(&reaction.reactants), parsed(&reaction.products)) {
                    let said = |side: &[molparse::ParsedMol], species: usize, atom: usize, list: &[MoleculeData]| -> String {
                        match (side.get(species), list.get(species)) {
                            (Some(m), Some(MoleculeData::SMILES(s))) => { let (el, bonds, sm) = (m.atoms.get(atom).map(|a| a.element.clone()).unwrap_or_default(), bond_words(m, atom), s.trim()); format!("{el}{atom} of {sm} with bonds [{bonds}]") }
                            _ => "an atom of a species that is not a SMILES".to_string(),
                        }
                    };
                    let mut disputed = 0usize;
                    for (i, x) in map.iter().enumerate() {
                        let q = format!("Reaction: {reaction_smiles}\nUnder a proposed atom mapping, reactant atom {} is the SAME atom as product atom {}. Is this correspondence right (the same atom before and after the reaction, its bonds changing only where the reaction acts)?", said(&r, x.reactant_molecule, x.reactant_atom, &reaction.reactants), said(&p, x.product_molecule, x.product_atom, &reaction.products));
                        let verdict = judge::confirm(|p: String| model_call::ask("chemistry", "mapping_pair", p, 20), &q, true).await;
                        let record = judge::verdict_record("chemistry:mapping_pair", "one pair of the mapping nominated by greedy common-substructure extension", &q, verdict);
                        if !verdict { disputed += 1; }
                        claim_judgements.push(ClaimJudgement { of: "atom_mapping".to_string(), index: Some(i), site: "chemistry:mapping_pair".to_string(), claim: q, judged: Some(verdict), judgement: record });
                    }
                    notes.push(format!("the nominated atom mapping's {} pair(s) were each asked at chemistry:mapping_pair with both atoms' bonds beside them: {disputed} judged NOT the same atom (the mapping is kept; each verdict is beside its pair in claim_judgements)", map.len()));
                }
            } else {
                notes.push(format!("the nominated atom mapping was judged NOT plausible (site chemistry:mapping_review) and is withdrawn; the proposal was: {}", pairs.join("; ")));
                mapping = None;
                centres = Vec::new();
            }
        }
    }
    // 2026-12-25 (master prompt 0.14, W1.3e): the evidence told the judge HOW MANY centres there are. Now it says which atoms they are and what each one's bonds are
    // before and after; the verdict is kept beside the class in `claim_judgements`; without the judge the notes say the class was not computed.
    let centre_list: Vec<String> = match (&parsed(&reaction.reactants), &parsed(&reaction.products), &mapping) { (Some(r), Some(p), Some(map)) => centre_words(r, p, map, &centres, stated_maps), _ => Vec::new() };
    let reaction_type = if judge_on {
        let evidence = format!("reaction SMILES {reaction_smiles}; balanced: {is_balanced}{}; reaction centres (atoms whose bonds change): {}{}{}", balanced.as_ref().map(|b| format!("; balanced equation {b}")).unwrap_or_default(), centres.len(), if centre_list.is_empty() { String::new() } else { ": ".to_string() }, if centre_list.is_empty() { "none described".to_string() } else { centre_list.join("; ") });
        let variants = ["Substitution", "Addition", "Elimination", "Rearrangement", "Oxidation", "Reduction", "Condensation", "Hydrolysis", "Polymerization", "Isomerization", "Cyclization", "Coupling", "Protection", "Deprotection"];
        let picked = judge::pick_declared("chemistry:reaction_type", &evidence, &variants, |p: String| model_call::ask("chemistry", "reaction_type", p, 20)).await;
        claim_judgements.push(ClaimJudgement { of: "reaction_type".to_string(), index: None, site: "chemistry:reaction_type".to_string(), claim: evidence, judged: Some(picked.is_some()), judgement: serde_json::json!({ "site": "chemistry:reaction_type", "label": picked, "note": "a label the judge picked from the declared list and confirmed with a strength-N vote; null means no label was picked and confirmed (the review store says which was refused, or that none fits, or that no model answered)" }) });
        match picked { Some(n) => serde_json::from_value::<ReactionType>(serde_json::json!(n)).unwrap_or(ReactionType::Unknown), None => ReactionType::Unknown }
    } else {
        notes.push("reaction class not computed: the call did not ask for the judge".to_string());
        ReactionType::Unknown
    };
    Ok(ReactionAnalysis {
        reaction_id: format!("rxn_{}", generate_graph_id()),
        reaction_smiles,
        reaction_name: None,
        reaction_type,
        is_balanced,
        balanced_equation: balanced,
        atom_mapping: mapping,
        mechanism: None,
        thermodynamics: None,
        kinetics: None,
        reaction_centers: centres,
        balance_determined,
        claim_judgements,
        notes,
    })
}

/// 2026-12-25 (master prompt 0.14, W1.3e): LogP and TPSA were REFUSED here as "needs a trained model" while this same function computed both for its own analysis, and
/// `method` named no rule. Now they are returned with the method that produced them, Lipinski's Rule of 5 is the count of its violations, and with `judge` every value
/// is asked at `chemistry:computed_property` with the molecule beside it (the verdict beside the value; the value stays whatever the verdict). Nothing is filled with a default.
async fn predict_properties(molecule: &MoleculeData, properties: &[PropertyType], judge: bool) -> Result<PropertyPredictions, String> {
    let id = format!("mol_{}", generate_graph_id());
    let analysis = match load_molecule(molecule)? {
        Loaded::Mol(m, s) => analysis_from_parsed(&m, id.clone(), true, false, false, s),
        Loaded::Formula(c, src) => analysis_from_formula(c, src, id.clone(), false),
    };
    let has_atoms = !analysis.atoms.is_empty();
    let orders_perceived = has_atoms && !analysis.bonds.is_empty() && analysis.bonds.iter().all(|b| b.bond_order > 0.0);
    let items = computed_property_items(&analysis);
    // (value, unit, method) of a computed property by the name the graph gives it; a Crippen note (atoms outside the table) is part of the method
    let stated = |name: &str| -> Option<(f64, &'static str, String)> {
        items.iter().find(|(n, _, _, _)| *n == name).map(|(_, v, u, m)| (v.as_f64().unwrap_or(0.0), *u, format!("{m}{}", if matches!(name, "log_p" | "molar_refractivity") { analysis.notes.iter().find(|n| n.starts_with("Crippen:")).map(|n| format!(" [{n}]")).unwrap_or_default() } else { String::new() })))
    };
    // why a property is absent: the analysis's own note when it has one
    let why = |prefix: &str, fallback: &str| -> String {
        analysis.notes.iter().find(|n| n.starts_with(prefix)).map(|n| n[prefix.len()..].trim_start_matches(':').trim().to_string()).unwrap_or_else(|| fallback.to_string())
    };
    let mut predictions: Vec<PropertyPrediction> = Vec::new();
    let mut unavailable: Vec<UnavailableProperty> = Vec::new();
    let mut rows: Vec<ClaimJudgement> = Vec::new();
    // one computed value with its method, and its claim beside it (asked at chemistry:computed_property when the call asks for the judge); `said` replaces the standard
    // claim sentence when the value is not of the form "the {name} of this molecule is {value} {unit}"
    let mut give = |p: &PropertyType, value: f64, unit: &str, method: &str, name: &str, said: Option<String>| {
        predictions.push(PropertyPrediction { property: p.clone(), value, unit: unit.to_string(), method: method.to_string() });
        rows.push(ClaimJudgement { of: format!("predictions[{}]", predictions.len() - 1), index: None, site: "chemistry:computed_property".to_string(), claim: said.unwrap_or_else(|| format!("The {name} of this molecule is {value} {unit}, calculated as: {method}")), judged: None, judgement: serde_json::json!({ "verdict": "none", "note": "not judged: the call did not ask for the judge" }) });
    };
    let undetermined = "the structure does not determine it here (formula-only input, unresolved hydrogens, unperceived bond orders or an atom outside a table)".to_string();
    for p in properties {
        match p {
            PropertyType::MolecularWeight if analysis.mass_resolved => give(p, analysis.molecular_weight, "g/mol", "a sum of the table's average atomic masses over the formula (molparse::masses)", "molecular_weight", None),
            PropertyType::MolecularWeight => unavailable.push(UnavailableProperty { property: p.clone(), reason: why("hydrogens are unresolved", &why("an element is missing", &undetermined)) }),
            PropertyType::LogP => match stated("log_p") {
                Some((v, u, m)) => give(p, v, u, &m, "log_p", None),
                None => unavailable.push(UnavailableProperty { property: p.clone(), reason: why("log_p / molar_refractivity not computed", &undetermined) }),
            },
            PropertyType::TPSA => match stated("tpsa") {
                Some((v, u, m)) => give(p, v, u, &m, "tpsa", None),
                None => unavailable.push(UnavailableProperty { property: p.clone(), reason: why("tpsa not computed", &undetermined) }),
            },
            PropertyType::HBondAcceptors if has_atoms => match stated("h_bond_acceptors") {
                Some((v, u, m)) => give(p, v, u, &m, "h_bond_acceptors", None),
                None => unavailable.push(UnavailableProperty { property: p.clone(), reason: undetermined.clone() }),
            },
            PropertyType::HBondDonors if has_atoms && analysis.hydrogens_resolved => match stated("h_bond_donors") {
                Some((v, u, m)) => give(p, v, u, &m, "h_bond_donors", None),
                None => unavailable.push(UnavailableProperty { property: p.clone(), reason: why("h_bond_donors not computed", &undetermined) }),
            },
            PropertyType::RotatableBonds if orders_perceived => match stated("rotatable_bonds") {
                Some((v, u, m)) => give(p, v, u, &m, "rotatable_bonds", None),
                None => unavailable.push(UnavailableProperty { property: p.clone(), reason: why("rotatable_bonds not computed", &undetermined) }),
            },
            PropertyType::HBondAcceptors | PropertyType::HBondDonors | PropertyType::RotatableBonds => unavailable.push(UnavailableProperty { property: p.clone(), reason: why("h_bond_donors not computed", &why("rotatable_bonds not computed", &undetermined)) }),
            PropertyType::Lipinski => {
                // the Rule of 5 is a rule: the number of its conditions this molecule breaks, from the four values above
                let parts = (analysis.mass_resolved.then_some(analysis.molecular_weight), stated("log_p").map(|(v, _, _)| v), analysis.hydrogens_resolved.then_some(analysis.properties.h_bond_donors as f64), has_atoms.then_some(analysis.properties.h_bond_acceptors as f64));
                match parts {
                    (Some(mw), Some(lp), Some(hbd), Some(hba)) => {
                        let broken: Vec<&str> = [("molecular weight > 500", mw > 500.0), ("logP > 5", lp > 5.0), ("H-bond donors > 5", hbd > 5.0), ("H-bond acceptors > 10", hba > 10.0)].iter().filter(|(_, b)| *b).map(|(w, _)| *w).collect();
                        give(p, broken.len() as f64, "count of Rule of 5 violations", "Lipinski's Rule of 5: the number of conditions broken among molecular weight > 500, logP > 5, H-bond donors > 5, H-bond acceptors > 10", "lipinski", Some(format!("This molecule breaks {} of Lipinski's Rule of 5 conditions (molecular weight {mw:.1} g/mol, logP {lp:.2}, H-bond donors {hbd}, H-bond acceptors {hba}){}.", broken.len(), if broken.is_empty() { String::new() } else { format!(": {}", broken.join(", ")) })));
                    }
                    _ => unavailable.push(UnavailableProperty { property: p.clone(), reason: "needs the molecular weight, the Crippen logP and both hydrogen counts to be determined, and one of them is not (the reasons are beside the other requested properties)".to_string() }),
                }
            }
            other => unavailable.push(UnavailableProperty {
                property: other.clone(),
                reason: "needs a trained model or experimental data; this pipeline computes only structure-derived quantities (use chem-mcp)".to_string(),
            }),
        }
    }
    if judge {
        let noms: Vec<judge::Nomination> = rows.iter().enumerate().map(|(i, row)| judge::Nomination { id: i as u64, site: "chemistry:computed_property", nominated_by: "a calculation with a stated method (not a measurement)".to_string(), question: format!("{}.\n{}\nIs this claim correct for this molecule as stated?", row.claim, molecule_context(&analysis, &[])) }).collect();
        let ask = |site: &str, p: String| { let site = site.strip_prefix("chemistry:").unwrap_or(site).to_string(); async move { model_call::ask("chemistry", &site, p, 20).await } };
        for (id, verdict, yes) in judge::judge_nominations(&noms, ask).await {
            if let Some(row) = rows.get_mut(id as usize) { row.judged = Some(yes); row.judgement = verdict; }
        }
        for row in rows.iter_mut().filter(|r| r.judged.is_none()) { row.judgement = serde_json::json!({ "verdict": "none", "note": "no verdict came back; the value is unchanged" }); }
    }
    Ok(PropertyPredictions { molecule_id: analysis.molecule_id, predictions, unavailable, claim_judgements: rows })
}

/// NATIVE (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): substructure search with a pattern in SMILES syntax (molparse::substructure_matches). SMARTS-only query syntax is refused
/// BY NAME (never approximated); a search that exhausts its budget is an error saying so (undecided), never a partial list presented as complete.
/// 2026-12-25 (master prompt 0.14, W1.3e): with `judge` each match is asked at `chemistry:substructure_match` with the atoms it names beside it; the matches stay whatever the verdict.
async fn find_substructure(molecule: &MoleculeData, pattern: &str, judge: bool) -> Result<SubstructureResult, String> {
    let smarts_only: Vec<&str> = ["#", "~", "*", ";", ",", "!", "$(", "&"].into_iter().filter(|t| { let inside: String = pattern.split('[').skip(1).filter_map(|x| x.split(']').next()).collect::<Vec<_>>().join(" "); match *t { "~" | "*" | "$(" => pattern.contains(t), "#" => inside.contains('#'), _ => inside.contains(t) } }).collect();
    if !smarts_only.is_empty() { return Err(format!("pattern uses SMARTS query syntax {:?}, which is not native yet (patterns in SMILES syntax are); no matches are fabricated", smarts_only)); }
    let pat = molparse::parse_smiles(pattern).map_err(|e| format!("pattern: {e}"))?;
    let Loaded::Mol(tgt, sm) = load_molecule(molecule)? else { return Err("substructure search needs a structure (SMILES / Molfile / XYZ / PDB), not a formula".into()) };
    let matches = molparse::substructure_matches(&pat, &tgt, 20_000_000).ok_or_else(|| "substructure search budget (20 000 000 steps) exhausted — undecided; no partial list is returned".to_string())?;
    let id = sm.unwrap_or_else(|| tgt.source.clone());
    let total_matches = matches.len();
    let matches: Vec<SubstructureMatch> = matches.into_iter().map(|a| SubstructureMatch { molecule_id: id.clone(), atom_indices: a }).collect();
    let mut claim_judgements: Vec<ClaimJudgement> = Vec::new();
    if judge {
        // each match is asked with the atoms it names (element, index, charge) and the bonds among them beside it
        let noms: Vec<judge::Nomination> = matches.iter().enumerate().map(|(i, m)| {
            let atoms: Vec<String> = m.atom_indices.iter().filter_map(|&k| tgt.atoms.get(k).map(|a| format!("{}{k}{}", a.element, if a.charge != 0 { format!(" ({:+})", a.charge) } else { String::new() }))).collect();
            let bonds: Vec<String> = tgt.bonds.iter().filter(|b| m.atom_indices.contains(&b.a) && m.atom_indices.contains(&b.b)).map(|b| format!("{}{}{}{}{} {}", tgt.atoms[b.a].element, b.a, if b.aromatic { ":" } else { "-" }, tgt.atoms[b.b].element, b.b, if b.aromatic { "aromatic".to_string() } else { format!("order {}", b.order) })).collect();
            judge::Nomination { id: i as u64, site: "chemistry:substructure_match", nominated_by: "an exact subgraph isomorphism of the pattern in the molecule (molparse::substructure_matches)".to_string(), question: format!("In the molecule (SMILES {id}), the pattern {pattern} (a SMILES substructure) matches atoms {}. The bonds among them (a:b is an aromatic bond): {}. Is this match correct: these atoms, joined as the pattern joins them, are that substructure?", atoms.join(", "), if bonds.is_empty() { "none among the matched atoms".to_string() } else { bonds.join(", ") }) }
        }).collect();
        let ask = |site: &str, p: String| { let site = site.strip_prefix("chemistry:").unwrap_or(site).to_string(); async move { model_call::ask("chemistry", &site, p, 20).await } };
        claim_judgements = noms.iter().map(|n| ClaimJudgement { of: "matches".to_string(), index: None, site: n.site.to_string(), claim: n.question.clone(), judged: None, judgement: serde_json::json!({ "verdict": "none", "note": "no verdict came back; the match is unchanged" }) }).collect();
        for (i, verdict, yes) in judge::judge_nominations(&noms, ask).await {
            if let Some(row) = claim_judgements.get_mut(i as usize) { row.judged = Some(yes); row.judgement = verdict; }
        }
    } else {
        claim_judgements.push(ClaimJudgement { of: "matches".to_string(), index: None, site: "chemistry:substructure_match".to_string(), claim: format!("{total_matches} match(es) of the pattern, each an exact subgraph isomorphism"), judged: None, judgement: serde_json::json!({ "verdict": "none", "note": "not judged: the call did not ask for the judge" }) });
    }
    Ok(SubstructureResult { pattern: pattern.to_string(), matches, total_matches, claim_judgements })
}

/// NATIVE (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): similarity of two structures from the native circular fingerprint (molparse::circular_fingerprint, radius 2) as SET
/// measures: Tanimoto |A∩B|/|A∪B|, Dice 2|A∩B|/(|A|+|B|), cosine |A∩B|/√(|A||B|); ECFP4 = Tanimoto on these radius-2 identifiers. MACCS (2026-12-25): Tanimoto over the
/// 166 published keys maccs.rs evaluates for both molecules, with the gaps named. Values compare within this engine only (not RDKit-identical — stated in `common_substructures[0]`).
async fn compare_molecules(molecule1: &MoleculeData, molecule2: &MoleculeData, method: SimilarityMethod) -> Result<SimilarityResult, String> {
    let load = |m: &MoleculeData| -> Result<(molparse::ParsedMol, String), String> { match load_molecule(m)? { Loaded::Mol(p, sm) => { let id = sm.unwrap_or_else(|| p.source.clone()); Ok((p, id)) } Loaded::Formula(..) => Err("similarity needs a structure, not a formula".into()) } };
    let ((a, ida), (b, idb)) = (load(molecule1)?, load(molecule2)?);
    // 2026-12-25 (master prompt 0.14, W1.3e): MACCS was refused as "not native yet" while maccs.rs computes the 166 published keys (a named gap for every key the engine
    // cannot evaluate). It is computed now: Tanimoto over the keys evaluated for BOTH molecules; the result says how many were evaluated, how many are gaps, and the keys set.
    if matches!(method, SimilarityMethod::MACCS) {
        let (ma, mb) = (crate::maccs::compute(&a), crate::maccs::compute(&b));
        let both: Vec<u16> = ma.computed.iter().copied().filter(|k| mb.computed.contains(k)).collect();
        let (sa, sb, shared) = (both.iter().filter(|k| ma.bits.contains(k)).count(), both.iter().filter(|k| mb.bits.contains(k)).count(), both.iter().filter(|k| ma.bits.contains(k) && mb.bits.contains(k)).count());
        if sa + sb == 0 { return Err(format!("MACCS similarity undefined: {} key(s) are evaluated for both molecules and none is set in either", both.len())); }
        let similarity = shared as f64 / (sa + sb - shared) as f64;
        return Ok(SimilarityResult { molecule1_id: ida, molecule2_id: idb, method, similarity, common_substructures: vec![format!("basis: the 166 public MACCS keys (maccs.rs, the published definitions): Tanimoto |A and B| / |A or B| over the {} key(s) evaluated for both molecules ({} of the 166 are gaps for at least one molecule and are left out of both counts); key(s) set: {sa} and {sb}, shared {shared}", both.len(), 166 - both.len())] });
    }
    let (fa, fb) = (molparse::circular_fingerprint(&a, 2), molparse::circular_fingerprint(&b, 2));
    let (i, na, nb) = (fa.intersection(&fb).count() as f64, fa.len() as f64, fb.len() as f64);
    if na == 0.0 || nb == 0.0 { return Err("a molecule has no heavy atoms — similarity undefined".into()); }
    let similarity = match method { SimilarityMethod::Dice => 2.0 * i / (na + nb), SimilarityMethod::Cosine => i / (na * nb).sqrt(), _ => i / (na + nb - i) };
    Ok(SimilarityResult { molecule1_id: ida, molecule2_id: idb, method, similarity, common_substructures: vec![format!("basis: native circular fingerprint radius 2, unfolded identifier sets ({} and {} identifiers, {} shared); not RDKit-identical", na, nb, i)] })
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

async fn persist_chemistry_graph(graph: &mut ChemistryGraph) -> Result<(), String> {
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .filter_map(|n| n.label.to_lowercase().split_whitespace().next().map(String::from))
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("chemistry".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!(
        "Chemistry graph ({} nodes, {} edges)",
        graph.nodes.len(), graph.edges.len()
    );
    let now = chrono::Utc::now().timestamp() as u64;
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Chemistry", "created_at": now,
                "updated_at": now, "provenance": "chemistry-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["chemistry"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let rel = format!("graphs/chemistry_{}.json", new_id);
    let abs = std::path::Path::new(&dir).join(&rel);
    if let Some(parent) = abs.parent() { let _ = std::fs::create_dir_all(parent); }
    std::fs::write(&abs, serde_json::to_string_pretty(&serde_json::json!({
        "graph_id": new_id, "nodes": graph.nodes, "edges": graph.edges,
        // 2026-11-27: everything needed to load the graph back is stored (get_graph used to return an EMPTY graph with invented fields)
        "name": graph.name, "project_id": graph.project_id, "metadata": graph.metadata, "created_at": graph.created_at, "updated_at": graph.updated_at
    })).map_err(|e| e.to_string())?).map_err(|e| format!("graph content write failed: {e}"))?;
    let _ = zsei_query(serde_json::json!({
        "UpdateContainer": { "container_id": new_id, "updates": { "storage": {
            "db_shard_id": null, "vector_index_ref": null, "object_store_path": rel,
            "compression_type": "None" }, "metadata": null, "context": null, "hints": null } }
    })).await;
    graph.graph_id = new_id;
    Ok(())
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored chemistry graph. The structural `CreateGraph` committed the graph with its contested rings undecided and kept
/// its own input beside the graph (shared/graph_enrich.rs). This pass reads that input, builds the graph again with the ring votes, and merges it into the stored one under the
/// same id. Nothing is committed on the way; the kept input leaves only when the pass was written. With `judge: false` the stored graph is returned as it is.
async fn enrich_graph(graph_id: u64, judge: bool) -> Result<(&'static str, ChemistryResult), String> {
    let pending = graph_enrich::read_pending("chemistry", graph_id)?;
    if !judge {
        return Ok(("EnrichGraph", ChemistryResult::Graph(get_graph(graph_id).await?)));
    }
    let ChemistryAction::CreateGraph { analysis, project_id, graph_name, .. } = serde_json::from_value::<ChemistryAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a ChemistryAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let built = create_graph(analysis, project_id, graph_name, true).await;
    graph_enrich::set_replaying(false);
    let graph = built?;
    let rebuilt = serde_json::to_value(&graph).map_err(|e| e.to_string())?;
    // 2026-12-19: this build writes no file of its own, so there is no provisional file to remove. (`finish` would remove `graphs/chemistry_<the build's fresh id>.json` when one
    // exists, and this crate's ids fall in the same range as container ids: another graph's stored file.) The nodes carry no path, so they line up by id under any build id.
    graph_enrich::finish_at(&graph_enrich::graph_path("chemistry", graph_id), graph_id, None, &rebuilt, |q| async move { zsei_query(q).await }).await?;
    if let Err(e) = graph_enrich::drop_pending("chemistry", graph_id) {
        eprintln!("graph_enrich: {e}");
    }
    Ok(("EnrichGraph", ChemistryResult::Graph(get_graph(graph_id).await?)))
}

async fn create_graph(
    analysis: ChemistryAnalysisResult,
    project_id: u64,
    graph_name: Option<String>,
    run_judge: bool,
) -> Result<ChemistryGraph, String> {
    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    let supplied = supplied_records::records(&analysis, &["drug_likeness", "inchi", "inchi_key", "iupac_name", "kinetics", "mechanism", "reaction_centers", "stereochemistry", "structure_3d", "structure_3d_absent_reason", "thermodynamics"]);
    let graph_id = generate_graph_id();
    let now = chrono::Utc::now().to_rfc3339();

    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut node_id_counter: u64 = 1;
    let mut total_atoms = 0;
    let mut total_bonds = 0;
    // 2026-12-19 (operator: "I find it weird it is only there for aromatics when there are so many"; cost is no factor, accuracy is): every claim this build
    // derives by a rule is a NOMINATION, and each is judged in the judged pass with its context beside it. The claims are collected as the build makes them, in both
    // passes alike (the two builds line up); in the structural pass each nominated node and edge says its judgement waits, in the judged pass the verdict's record
    // is written beside the claim. The claim itself is never removed by a verdict: a signal-derived value stays (the operator's literal-honesty ruling).
    let mut nominations: Vec<judge::Nomination> = Vec::new();
    let mut edge_nominations: Vec<judge::Nomination> = Vec::new();
    // 2026-12-25 (master prompt 0.14, W1.3e): claims that ride on a node carrying several (an atom's hybridization and implicit hydrogens, a bond's rotatable flag, the
    // molecule's resonance forms, SMARTS-group hits and MACCS keys): (node, site, where it is on the node, the question). The verdicts are kept on the node.
    let mut riders: Vec<(u64, &'static str, String, String)> = Vec::new();

    // Create molecule nodes
    for molecule in &analysis.molecules {
        let mol_node_id = node_id_counter;
        nodes.push(ChemistryGraphNode {
            node_id: mol_node_id,
            node_type: ChemistryNodeType::Molecule,
            label: molecule.name.clone().unwrap_or_else(|| molecule.formula.clone()),
            content: if molecule.mass_resolved {
                format!("{} (MW: {:.2})", molecule.formula, molecule.molecular_weight)
            } else {
                format!("{} (mass unresolved)", molecule.formula)
            },
            smiles: if molecule.smiles.is_empty() { None } else { Some(molecule.smiles.clone()) },
            properties: {
                let mut props = HashMap::new();
                if molecule.mass_resolved {
                    props.insert("molecular_weight".to_string(), Value::from(molecule.molecular_weight));
                }
                props.insert("formula".to_string(), Value::from(molecule.formula.clone()));
                props.insert("source_format".to_string(), Value::from(molecule.source_format.clone()));
                props.insert("hydrogens_resolved".to_string(), Value::from(molecule.hydrogens_resolved));
                // Intrinsic geometry (docs/SPATIAL_GEOMETRY_LAYER.md): 3D box of the supplied coordinates.
                if let Some(g) = &molecule.geometry {
                    props.insert(
                        "geom".to_string(),
                        serde_json::json!({
                            "frame": g.frame, "kind": "box3d", "unit": g.unit,
                            "min": g.bbox_min, "max": g.bbox_max, "centre": g.centre
                        }),
                    );
                }
                props
            },
            annotations: vec![],
        });
        node_id_counter += 1;
        // LIVE NODE EVENT (2026-10-19, additive, same fire-and-forget
        // pattern as 3D/main.rs's first real producer): best-effort report
        // of this real molecule node as it's added, so a connected live
        // view can show construction progress instead of only the final
        // result. Detached tokio::spawn — never awaited inline.
        {
            let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
            let pid = project_id;
            let gid = graph_id;
            let nid = mol_node_id;
            tokio::spawn(async move {
                let client = reqwest::Client::new();
                if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": pid,
                        "modality": "chemistry",
                        "graph_id": gid,
                        "node_id": nid,
                        "related_node_id": null,
                        "node_type": "Molecule",
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }

        // Create atom nodes
        for atom in &molecule.atoms {
            let atom_node_id = node_id_counter;
            nodes.push(ChemistryGraphNode {
                node_id: atom_node_id,
                node_type: ChemistryNodeType::Atom,
                label: format!("{}{}", atom.element, atom.atom_id),
                content: format!("{} ({})", atom.element, format!("{:?}", atom.hybridization)),
                smiles: None,
                properties: {
                    let mut props = HashMap::new();
                    props.insert("element".to_string(), Value::from(atom.element.clone()));
                    props.insert("atomic_number".to_string(), Value::from(atom.atomic_number));
                    props.insert("formal_charge".to_string(), Value::from(atom.formal_charge));
                    // Intrinsic geometry: the atom's supplied position in the molecule frame.
                    if let (Some(pos), Some(g)) = (&atom.position, &molecule.geometry) {
                        props.insert(
                            "geom".to_string(),
                            serde_json::json!({
                                "frame": g.frame, "kind": "point", "unit": "angstrom",
                                "x": pos.x, "y": pos.y, "z": pos.z
                            }),
                        );
                    }
                    props
                },
                annotations: vec![],
            });

            edges.push(ChemistryGraphEdge {
                edge_id: edges.len() as u64 + 1,
                from_node: mol_node_id,
                to_node: atom_node_id,
                edge_type: ChemistryEdgeType::Contains,
                weight: 1.0,
                properties: HashMap::new(),
            });

            node_id_counter += 1;
            total_atoms += 1;
        }

        // Create bond edges between atoms
        for bond in &molecule.bonds {
            let atom1_node_id = mol_node_id + bond.atom1_id as u64 + 1;
            let atom2_node_id = mol_node_id + bond.atom2_id as u64 + 1;

            edges.push(ChemistryGraphEdge {
                edge_id: edges.len() as u64 + 1,
                from_node: atom1_node_id,
                to_node: atom2_node_id,
                edge_type: ChemistryEdgeType::BondedTo,
                weight: bond.bond_order,
                properties: {
                    let mut props = HashMap::new();
                    if !matches!(bond.bond_type, BondType::Unknown) { props.insert("bond_type".to_string(), serde_json::to_value(&bond.bond_type).unwrap_or(Value::Null)); } // an order outside the named types is not given a name; bond_order stays
                    props
                },
            });

            total_bonds += 1;
        }

        // Create functional group nodes
        let mut fg_nodes: Vec<(u64, Vec<usize>)> = Vec::new();
        for fg in &molecule.functional_groups {
            let fg_node_id = node_id_counter;
            fg_nodes.push((fg_node_id, fg.atoms.clone()));
            nodes.push(ChemistryGraphNode {
                node_id: fg_node_id,
                node_type: ChemistryNodeType::FunctionalGroup,
                label: fg.name.clone(),
                content: format!("{} ({})", fg.name, fg.group_class),
                smiles: Some(fg.smarts.clone()),
                properties: HashMap::new(),
                annotations: vec![],
            });

            edges.push(ChemistryGraphEdge {
                edge_id: edges.len() as u64 + 1,
                from_node: mol_node_id,
                to_node: fg_node_id,
                edge_type: ChemistryEdgeType::Contains,
                weight: 1.0,
                properties: HashMap::new(),
            });

            node_id_counter += 1;
        }

        // ── STRUCTURE THE BONDS STATE, as nodes and edges (2026-12-15) ──
        let atom_node = |id: usize| mol_node_id + id as u64 + 1;
        let n_atoms = molecule.atoms.len();
        let mut add_node = |nodes: &mut Vec<ChemistryGraphNode>, counter: &mut u64, node_type: ChemistryNodeType, label: String, content: String, props: HashMap<String, Value>| -> u64 {
            let id = *counter; *counter += 1;
            nodes.push(ChemistryGraphNode { node_id: id, node_type, label, content, smiles: None, properties: props, annotations: vec![] });
            id
        };
        let add_edge = |edges: &mut Vec<ChemistryGraphEdge>, from: u64, to: u64, edge_type: ChemistryEdgeType, basis: &str| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), Value::from(basis));
            edges.push(ChemistryGraphEdge { edge_id: edges.len() as u64 + 1, from_node: from, to_node: to, edge_type, weight: 1.0, properties });
        };
        // (2026-12-19) the judged question of one derived node: the node's own statement of the claim, then the molecule it is about. `focus` is the claim's own atoms.
        let said = |nodes: &[ChemistryGraphNode], id: u64| nodes.iter().find(|n| n.node_id == id).map(|n| n.content.clone()).unwrap_or_default();
        let nominate = |nominations: &mut Vec<judge::Nomination>, id: u64, site: &'static str, by: &str, claim: String, focus: &[usize]| {
            nominations.push(judge::Nomination { id, site, nominated_by: by.to_string(), question: format!("{claim}. {}\nIs this claim correct for this molecule as stated?", molecule_context(molecule, focus)) });
        };
        for (fg_id, fg_atoms) in &fg_nodes { for a in fg_atoms { if *a < n_atoms { add_edge(&mut edges, atom_node(*a), *fg_id, ChemistryEdgeType::PartOf, "atom of the group"); } } }
        for (i, (fg_id, fg_atoms)) in fg_nodes.iter().enumerate() {
            let fg = &molecule.functional_groups[i];
            nominate(&mut nominations, *fg_id, "chemistry:functional_group", "a SMARTS definition of the group's class matched these atoms", format!("Atoms {} of this molecule form the functional group {} (class {}; the library's definition is the SMARTS {})", fg_atoms.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(", "), fg.name, fg.group_class, fg.smarts), fg_atoms);
        }
        // ── BOND NODES (2026-12-16): the bond as an entity that carries its own properties. The BondedTo edge above stays (nothing is removed); the node adds what the edge cannot hold. ──
        for bond in &molecule.bonds {
            if bond.atom1_id >= n_atoms || bond.atom2_id >= n_atoms { continue; }
            let (ea, eb) = (&molecule.atoms[bond.atom1_id].element, &molecule.atoms[bond.atom2_id].element);
            let mut props: HashMap<String, Value> = HashMap::new();
            props.insert("bond_id".to_string(), Value::from(bond.bond_id as u64));
            props.insert("atom1".to_string(), Value::from(bond.atom1_id as u64));
            props.insert("atom2".to_string(), Value::from(bond.atom2_id as u64));
            if !matches!(bond.bond_type, BondType::Unknown) { props.insert("bond_type".to_string(), serde_json::to_value(&bond.bond_type).unwrap_or(Value::Null)); } // an order outside the named types is not given a name; bond_order stays
            // an order of 0.0 is the perception gap (bond orders not perceived), never a bond of order zero
            if bond.bond_order > 0.0 { props.insert("bond_order".to_string(), Value::from(bond.bond_order as f64)); }
            props.insert("is_aromatic".to_string(), Value::from(bond.is_aromatic));
            props.insert("is_in_ring".to_string(), Value::from(bond.is_in_ring));
            props.insert("is_rotatable".to_string(), Value::from(bond.is_rotatable));
            if let Some(l) = bond.bond_length { props.insert("bond_length_angstrom".to_string(), Value::from(l as f64)); }
            let rings: Vec<&String> = molecule.rings.iter().filter(|r| r.atoms.contains(&bond.atom1_id) && r.atoms.contains(&bond.atom2_id)).map(|r| &r.ring_id).collect();
            if !rings.is_empty() { props.insert("ring_ids".to_string(), serde_json::json!(rings)); }
            if let Some(s) = molecule.structure.as_ref().and_then(|st| st.double_bond_stereo.iter().find(|d| (d.a == bond.atom1_id && d.b == bond.atom2_id) || (d.a == bond.atom2_id && d.b == bond.atom1_id))).and_then(|d| d.stated.clone()) { props.insert("stated_stereo".to_string(), Value::from(s)); }
            let (n1, n2) = (format!("{ea}{}\u{2013}{eb}{}", bond.atom1_id, bond.atom2_id), format!("{eb}{}\u{2013}{ea}{}", bond.atom2_id, bond.atom1_id));
            let flagged: Vec<&String> = molecule.notes.iter().filter(|n| n.starts_with("borderline distance") && (n.contains(&n1) || n.contains(&n2))).collect();
            if !flagged.is_empty() { props.insert("distance_rule_note".to_string(), serde_json::json!(flagged)); }
            let id = add_node(&mut nodes, &mut node_id_counter, ChemistryNodeType::Bond, format!("{ea}{}-{eb}{}", bond.atom1_id, bond.atom2_id), format!("bond {ea}{}\u{2013}{eb}{} ({})", bond.atom1_id, bond.atom2_id, if matches!(bond.bond_type, BondType::Unknown) { format!("order {}", bond.bond_order) } else { format!("{:?}", bond.bond_type) }), props);
            add_edge(&mut edges, mol_node_id, id, ChemistryEdgeType::Contains, "bond of the molecule");
            add_edge(&mut edges, id, atom_node(bond.atom1_id), ChemistryEdgeType::BondedTo, "the bond joins this atom");
            add_edge(&mut edges, id, atom_node(bond.atom2_id), ChemistryEdgeType::BondedTo, "the bond joins this atom");
        }
        // ── PROPERTY NODES (2026-12-16): one per COMPUTED property, with the method it came from. They are calculations, not measurements. The values also stay on the molecule's analysis (nothing moved). ──
        if molecule.properties_computed {
            // 2026-12-25: one list, shared with the analysis actions (`computed_property_items`), so both state a property's method the same way
            for (name, value, unit, method) in computed_property_items(molecule) {
                let mut props: HashMap<String, Value> = HashMap::new();
                props.insert("property".to_string(), Value::from(name));
                props.insert("value".to_string(), value.clone());
                props.insert("unit".to_string(), Value::from(unit));
                props.insert("method".to_string(), Value::from(method));
                props.insert("kind".to_string(), Value::from("calculation, not a measurement"));
                let id = add_node(&mut nodes, &mut node_id_counter, ChemistryNodeType::Property, name.to_string(), format!("{name} = {value} {unit} (calculated: {method})"), props);
                add_edge(&mut edges, mol_node_id, id, ChemistryEdgeType::Contains, "computed property of the molecule");
                nominate(&mut nominations, id, "chemistry:computed_property", "a calculation with a stated method (not a measurement)", format!("The {name} of this molecule is {value} {unit}, calculated as: {method}"), &[]);
            }
        }
        // ── STRUCTURE THE DEFINITIONS IMPLY (2026-12-16, call sites 181-185; structure.rs): stereocentres, stereo double bonds, tautomer sites, fragments, pharmacophore features ──
        // Each is a NOMINATION by a definition on the parsed graph; the stated parity / cis-trans is the file's, never computed; nothing here is a judgement about relevance.
        if let Some(st) = &molecule.structure {
            let pj = |v: serde_json::Result<Value>| v.unwrap_or(Value::Null);
            for c in &st.stereocentres {
                let id = add_node(&mut nodes, &mut node_id_counter, ChemistryNodeType::Stereocentre, format!("Stereocentre {}{}", c.element, c.atom), format!("tetrahedral {} atom {}: four constitutionally different substituents{}", c.element, c.atom, c.stated_parity.as_ref().map(|p| format!("; the file states parity {p}")).unwrap_or_else(|| "; the file states no parity".into())), HashMap::from([("atom".to_string(), Value::from(c.atom)), ("substituents".to_string(), pj(serde_json::to_value(&c.substituents))), ("has_hydrogen".to_string(), Value::from(c.has_hydrogen)), ("stated_parity".to_string(), pj(serde_json::to_value(&c.stated_parity)))]));
                add_edge(&mut edges, mol_node_id, id, ChemistryEdgeType::Contains, "stereocentre of the molecule");
                if c.atom < n_atoms { add_edge(&mut edges, atom_node(c.atom), id, ChemistryEdgeType::PartOf, "the stereocentre is this atom"); }
                nominate(&mut nominations, id, "chemistry:stereocentre", "a definition on the parsed graph (structure.rs): four constitutionally different substituents", format!("This molecule has a stereocentre: {}", said(&nodes, id)), &[c.atom]);
            }
            for r in &st.resonance_sites {
                let id = add_node(&mut nodes, &mut node_id_counter, ChemistryNodeType::ResonanceSite, format!("Resonance {}", r.kind), format!("the pair on atom {} delocalises over atom {} = atom {} ({})", r.donor, r.middle, r.acceptor, r.kind), HashMap::from([("donor".to_string(), Value::from(r.donor)), ("middle".to_string(), Value::from(r.middle)), ("acceptor".to_string(), Value::from(r.acceptor)), ("kind".to_string(), Value::from(r.kind.clone()))]));
                add_edge(&mut edges, mol_node_id, id, ChemistryEdgeType::Contains, "resonance site of the molecule");
                for x in [r.donor, r.middle, r.acceptor] { if x < n_atoms { add_edge(&mut edges, atom_node(x), id, ChemistryEdgeType::PartOf, "atom of the resonance site"); } }
                nominate(&mut nominations, id, "chemistry:resonance_site", "the X-M=Y delocalisation pattern (structure.rs)", format!("This molecule has a resonance site: {}", said(&nodes, id)), &[r.donor, r.middle, r.acceptor]);
            }
            if let Some(forms) = st.resonance_forms.clone() {   // 2026-12-16: the forms the sites imply, on the molecule node
                if let Some(mn) = nodes.iter_mut().find(|n| n.node_id == mol_node_id) { mn.properties.insert("resonance_forms".to_string(), forms); }
            }
            if let Some(mx) = &st.maccs { if let Some(mn) = nodes.iter_mut().find(|n| n.node_id == mol_node_id) { mn.properties.insert("maccs_bits_set".to_string(), pj(serde_json::to_value(&mx.bits))); mn.properties.insert("maccs_keys_computed".to_string(), pj(serde_json::to_value(&mx.computed))); mn.properties.insert("maccs_keys_not_computed".to_string(), pj(serde_json::to_value(&mx.gaps))); } }
            // the SMARTS group library's hits ride on the molecule node (the hand-written group nodes above stay the typed groups: nothing is duplicated, nothing dropped)
            if !st.smarts_groups.is_empty() || !st.group_gaps.is_empty() { if let Some(mn) = nodes.iter_mut().find(|n| n.node_id == mol_node_id) { mn.properties.insert("smarts_groups".to_string(), pj(serde_json::to_value(&st.smarts_groups))); if !st.group_gaps.is_empty() { mn.properties.insert("smarts_group_gaps".to_string(), pj(serde_json::to_value(&st.group_gaps))); } } }
            if !st.stated_marks_off_definition.is_empty() { if let Some(mn) = nodes.iter_mut().find(|n| n.node_id == mol_node_id) { mn.properties.insert("stated_chirality_marks_off_definition".to_string(), pj(serde_json::to_value(&st.stated_marks_off_definition))); } }
            for b in &st.double_bond_stereo {
                let id = add_node(&mut nodes, &mut node_id_counter, ChemistryNodeType::StereoBond, format!("Stereo double bond {}={}", b.a, b.b), format!("double bond {}={} with two different substituents on each end{}", b.a, b.b, b.stated.as_ref().map(|x| format!("; the file states {x}")).unwrap_or_else(|| "; the file states no configuration".into())), HashMap::from([("atoms".to_string(), pj(serde_json::to_value([b.a, b.b]))), ("stated".to_string(), pj(serde_json::to_value(&b.stated)))]));
                add_edge(&mut edges, mol_node_id, id, ChemistryEdgeType::Contains, "stereo double bond of the molecule");
                for x in [b.a, b.b] { if x < n_atoms { add_edge(&mut edges, atom_node(x), id, ChemistryEdgeType::PartOf, "end of the double bond"); } }
                nominate(&mut nominations, id, "chemistry:stereo_double_bond", "a definition on the parsed graph (structure.rs): two different substituents on each end", format!("This molecule has a stereo double bond: {}", said(&nodes, id)), &[b.a, b.b]);
            }
            for t in &st.tautomer_sites {
                let id = add_node(&mut nodes, &mut node_id_counter, ChemistryNodeType::TautomerSite, format!("Tautomer site ({})", t.kind), format!("H on atom {} could shift to atom {} across atom {} ({}){}", t.donor, t.acceptor, t.middle, t.kind, if t.degenerate == Some(true) { "; the move gives the same compound" } else { "" }), HashMap::from([("donor".to_string(), Value::from(t.donor)), ("middle".to_string(), Value::from(t.middle)), ("acceptor".to_string(), Value::from(t.acceptor)), ("kind".to_string(), Value::from(t.kind.clone())), ("degenerate".to_string(), pj(serde_json::to_value(&t.degenerate))), ("status".to_string(), Value::from("nominated by the 1,3-prototropic definition; whether two records are the same compound is the identity_equivalence judge's"))]));
                add_edge(&mut edges, mol_node_id, id, ChemistryEdgeType::Contains, "tautomer site of the molecule");
                for x in [t.donor, t.middle, t.acceptor] { if x < n_atoms { add_edge(&mut edges, atom_node(x), id, ChemistryEdgeType::PartOf, "atom of the site"); } }
                nominate(&mut nominations, id, "chemistry:tautomer_site", "the 1,3-prototropic definition (structure.rs)", format!("This molecule has a tautomer site: {}", said(&nodes, id)), &[t.donor, t.middle, t.acceptor]);
            }
            if st.fragments.len() > 1 {
                for f in &st.fragments {
                    let id = add_node(&mut nodes, &mut node_id_counter, ChemistryNodeType::Fragment, format!("Fragment {}", f.formula.clone().unwrap_or_else(|| format!("{} heavy atoms", f.heavy_atoms))), format!("component of {} atoms, net charge {:+}{}", f.atoms.len(), f.net_charge, if f.nominated_parent { " (nominated parent: most heavy atoms)" } else { "" }), HashMap::from([("atoms".to_string(), pj(serde_json::to_value(&f.atoms))), ("net_charge".to_string(), Value::from(f.net_charge)), ("heavy_atoms".to_string(), Value::from(f.heavy_atoms)), ("formula".to_string(), pj(serde_json::to_value(&f.formula))), ("nominated_parent".to_string(), Value::from(f.nominated_parent))]));
                    add_edge(&mut edges, id, mol_node_id, ChemistryEdgeType::PartOf, "a component of the record");
                    for x in &f.atoms { if *x < n_atoms { add_edge(&mut edges, atom_node(*x), id, ChemistryEdgeType::PartOf, "atom of the fragment"); } }
                    nominate(&mut nominations, id, "chemistry:fragment", "a connected component of the record (structure.rs); the parent is the component with the most heavy atoms", format!("This record has several components. {}", said(&nodes, id)), &f.atoms);
                }
            }
            let mut feat_ids: Vec<u64> = Vec::new();
            for f in &st.features {
                let id = add_node(&mut nodes, &mut node_id_counter, ChemistryNodeType::PharmacophoreFeature, format!("{} {:?}", f.kind, f.atoms), format!("{} on atom(s) {:?}", f.kind, f.atoms), HashMap::from([("kind".to_string(), Value::from(f.kind.clone())), ("atoms".to_string(), pj(serde_json::to_value(&f.atoms))), ("centre_angstrom".to_string(), pj(serde_json::to_value(&f.centre)))]));
                feat_ids.push(id);
                add_edge(&mut edges, mol_node_id, id, ChemistryEdgeType::Contains, "feature of the molecule");
                for x in &f.atoms { if *x < n_atoms { add_edge(&mut edges, atom_node(*x), id, ChemistryEdgeType::PartOf, "atom of the feature"); } }
                nominate(&mut nominations, id, "chemistry:pharmacophore_feature", "a donor / acceptor / aromatic ring / formal charge definition (structure.rs)", format!("This molecule has a pharmacophore feature: {}", said(&nodes, id)), &f.atoms);
            }
            for (x, y, d) in &st.feature_distances { if let (Some(&a), Some(&b)) = (feat_ids.get(*x), feat_ids.get(*y)) { let mut properties = HashMap::new(); properties.insert("distance_angstrom".to_string(), Value::from(*d)); properties.insert("basis".to_string(), Value::from("measured between the features' centres from the file's coordinates")); edges.push(ChemistryGraphEdge { edge_id: edges.len() as u64 + 1, from_node: a, to_node: b, edge_type: ChemistryEdgeType::DistanceTo, weight: 1.0, properties }); } }
            if !st.notes.is_empty() { if let Some(mn) = nodes.iter_mut().find(|n| n.node_id == mol_node_id) { mn.properties.insert("structure_notes".to_string(), pj(serde_json::to_value(&st.notes))); } }
        }
        // ── CLAIMS THAT RIDE ON A NODE CARRYING SEVERAL (2026-12-25, master prompt 0.14, W1.3e) ──
        // An atom's hybridization and implicit hydrogens, a bond's rotatable flag and the molecule's resonance forms, SMARTS-group hits and MACCS keys sat on their
        // nodes as settled facts and no judge saw them. Each is asked at its site with the molecule beside it; the verdicts are kept on the node (`claim_judgements`).
        for (site, of, question, focus) in molecule_claims(molecule) {
            let node = match site {
                "chemistry:hybridization" | "chemistry:implicit_hydrogens" => focus.first().map(|&k| atom_node(k)),
                "chemistry:rotatable_bond" => nodes.iter().find(|n| matches!(n.node_type, ChemistryNodeType::Bond) && n.properties.get("atom1").and_then(Value::as_u64) == focus.first().map(|&k| k as u64) && n.properties.get("atom2").and_then(Value::as_u64) == focus.get(1).map(|&k| k as u64)).map(|n| n.node_id),
                "chemistry:resonance_form" | "chemistry:smarts_group" | "chemistry:maccs_key" => Some(mol_node_id),
                _ => None,   // every other claim has a node of its own, nominated where that node is made (a ring is judged just below)
            };
            if let Some(node) = node {
                riders.push((node, site, of, format!("{question}.\n{}\nIs this claim correct for this molecule as stated?", molecule_context(molecule, &focus))));
            }
        }
        // rings: the minimum cycle basis; aromaticity is the Hückel rule's NOMINATION, judged where the rule leans on an assumption (a charged ring atom, S / P / Se / As past its lowest valence)
        let mut ring_nodes: Vec<(u64, Vec<usize>)> = Vec::new();
        for ring in &molecule.rings {
            let contested = ring.atoms.iter().any(|&a| molecule.atoms.get(a).map(|x| x.formal_charge != 0 || matches!(x.element.as_str(), "S" | "Se" | "P" | "As")).unwrap_or(false));
            let mut aromatic = ring.is_aromatic;
            let mut basis = "Hückel 4n+2 on the stated bond pattern".to_string();
            let mut judgement = serde_json::Value::String(graph_enrich::PENDING_LABEL.to_string());
            // 2026-12-19 (operator: the judge is not for one property): EVERY ring is judged in the judged pass, not only a contested one. The rule nominates, the judge's verdict is
            // the value, and the rule's nomination and the verdict's record both stay on the node. In the structural pass the nomination stands and says it waits.
            if run_judge {
                let described: Vec<String> = ring.atoms.iter().filter_map(|&a| molecule.atoms.get(a)).map(|x| format!("{}{}", x.element, if x.formal_charge != 0 { format!("({:+})", x.formal_charge) } else { String::new() })).collect();
                let q = format!("A ring of {} atoms ({}) in this molecule. A rule based on the Hückel 4n+2 count on the stated bonds says this ring is {}aromatic{}.\n{}\nIs this ring AROMATIC?", ring.size, described.join(" "), if ring.is_aromatic { "" } else { "not " }, if contested { ", but the ring has a charged atom or an S / P / Se / As atom, where the rule leans on an assumption about its electrons" } else { "" }, molecule_context(molecule, &ring.atoms));
                let yes = judge::confirm(|p: String| model_call::ask("chemistry", "ring_aromaticity", p, 20), &q, true).await;
                judgement = judge::verdict_record("chemistry:ring_aromaticity", "Hückel 4n+2 on the stated bond pattern", &q, yes);
                basis = format!("rule nominated {}aromatic; judged {} (strength {})", if ring.is_aromatic { "" } else { "non-" }, if yes { "AROMATIC" } else { "NOT aromatic" }, k_validation::configured_strength());
                aromatic = yes;
            } else {
                basis = if contested { format!("rule nominated {}aromatic; contested (charged or hypervalent ring atom), {}", if ring.is_aromatic { "" } else { "non-" }, graph_enrich::PENDING_LABEL) } else { format!("Hückel 4n+2 on the stated bond pattern; {}", graph_enrich::PENDING_LABEL) };
            }
            // 2026-12-19 (master prompt 0.13 B; corrected, then widened the same day): a ring's aromaticity is a judged one. The rule's nomination is a value derived from the stated
            // bonds, so the structural pass KEEPS it (the operator's literal-honesty ruling: signal-derived values stay) and says of it that it is the rule's and waiting for the
            // judged pass. Only a judged build states aromatic or not as settled. (A first version of this change blanked the nomination; corrected the same day.)
            let waiting = !run_judge;
            let mut props = HashMap::new();
            props.insert("size".to_string(), Value::from(ring.size)); props.insert("aromatic".to_string(), Value::from(aromatic)); props.insert("aromatic_basis".to_string(), Value::from(basis.clone())); props.insert("contested".to_string(), Value::from(contested));
            props.insert("judgement".to_string(), judgement);
            let named = format!("{}-membered {}ring", ring.size, if aromatic { "aromatic " } else { "" });
            let label = if waiting { format!("{named} (the rule's nomination; {})", graph_enrich::PENDING_LABEL) } else { named };
            let said = if waiting { format!("{} by the rule's count on the stated bonds, contested; {}", if aromatic { "aromatic" } else { "not aromatic" }, graph_enrich::PENDING_LABEL) } else if aromatic { "aromatic".to_string() } else { "not aromatic".to_string() };
            let id = add_node(&mut nodes, &mut node_id_counter, ChemistryNodeType::Ring, label, format!("Ring {} of {} atoms, {}; {}", ring.ring_id, ring.size, said, basis), props);
            add_edge(&mut edges, mol_node_id, id, ChemistryEdgeType::Contains, "smallest set of smallest rings");
            for &a in &ring.atoms { if a < n_atoms { add_edge(&mut edges, atom_node(a), id, ChemistryEdgeType::PartOf, "atom of the ring"); } }
            ring_nodes.push((id, ring.atoms.clone()));
        }
        // ring-ring relations by the atoms they share: a bond = fused, one atom = spiro, three or more = bridged
        let mut parent: Vec<usize> = (0..ring_nodes.len()).collect();
        fn find(p: &mut Vec<usize>, x: usize) -> usize { if p[x] != x { let r = find(p, p[x]); p[x] = r; } p[x] }
        for i in 0..ring_nodes.len() { for j in i + 1..ring_nodes.len() {
            let shared = ring_nodes[i].1.iter().filter(|a| ring_nodes[j].1.contains(a)).count();
            if shared == 0 { continue; }
            let (kind, basis) = match shared { 1 => (ChemistryEdgeType::SpiroWith, "the rings share one atom"), 2 => (ChemistryEdgeType::FusedWith, "the rings share a bond"), _ => (ChemistryEdgeType::BridgedWith, "the rings share three or more atoms") };
            add_edge(&mut edges, ring_nodes[i].0, ring_nodes[j].0, kind, basis);
            let (a, b) = (find(&mut parent, i), find(&mut parent, j)); parent[a] = b;
        } }
        // ring systems: the connected groups of rings, when a group holds more than one ring
        let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
        for i in 0..ring_nodes.len() { let r = find(&mut parent, i); groups.entry(r).or_default().push(i); }
        let mut group_list: Vec<Vec<usize>> = groups.into_values().filter(|g| g.len() > 1).collect(); group_list.sort();
        let mut system_atoms: Vec<std::collections::BTreeSet<usize>> = Vec::new();
        for g in &group_list {
            let atoms: std::collections::BTreeSet<usize> = g.iter().flat_map(|&i| ring_nodes[i].1.iter().copied()).collect();
            let mut props = HashMap::new(); props.insert("rings".to_string(), Value::from(g.len())); props.insert("atoms".to_string(), Value::from(atoms.len()));
            let id = add_node(&mut nodes, &mut node_id_counter, ChemistryNodeType::RingSystem, format!("ring system of {} rings", g.len()), format!("{} rings sharing atoms, {} atoms", g.len(), atoms.len()), props);
            add_edge(&mut edges, mol_node_id, id, ChemistryEdgeType::Contains, "connected rings");
            for &i in g { add_edge(&mut edges, ring_nodes[i].0, id, ChemistryEdgeType::PartOf, "ring of the system"); }
            let focus: Vec<usize> = atoms.iter().copied().collect();
            nominate(&mut nominations, id, "chemistry:ring_system", "rings joined by shared atoms (a bond = fused, one atom = spiro, three or more = bridged)", format!("This molecule has a ring system: {}", said(&nodes, id)), &focus);
            system_atoms.push(atoms);
        }
        // a functional group is a substituent on a ring when one of its atoms is bonded to a ring atom without being in the ring itself
        for (fg_id, fg_atoms) in &fg_nodes {
            for (rid, ratoms) in &ring_nodes {
                if fg_atoms.iter().all(|a| ratoms.contains(a)) { continue; }
                let touches = molecule.bonds.iter().any(|b| (fg_atoms.contains(&b.atom1_id) && !ratoms.contains(&b.atom1_id) && ratoms.contains(&b.atom2_id)) || (fg_atoms.contains(&b.atom2_id) && !ratoms.contains(&b.atom2_id) && ratoms.contains(&b.atom1_id)));
                if touches {
                    let eid = edges.len() as u64 + 1;
                    add_edge(&mut edges, *fg_id, *rid, ChemistryEdgeType::SubstituentOn, "a group atom is bonded to a ring atom");
                    let focus: Vec<usize> = fg_atoms.iter().chain(ratoms.iter()).copied().collect();
                    nominate(&mut edge_nominations, eid, "chemistry:substituent_on", "a group atom is bonded to a ring atom without being in the ring", format!("The functional group {} is a substituent on the ring {}: one of its atoms is bonded to a ring atom and it is not itself part of the ring", nodes.iter().find(|n| n.node_id == *fg_id).map(|n| n.label.clone()).unwrap_or_default(), nodes.iter().find(|n| n.node_id == *rid).map(|n| n.label.clone()).unwrap_or_default()), &focus);
                }
            }
        }
        // conjugated systems: atoms joined by multiple or aromatic bonds, and single bonds between two atoms that each carry one; a system holds at least two such bonds
        let unsat: Vec<bool> = {
            let mut u = vec![false; n_atoms];
            for b in &molecule.bonds { if b.bond_order >= 2.0 || format!("{:?}", b.bond_type).to_lowercase().contains("arom") { if b.atom1_id < n_atoms { u[b.atom1_id] = true; } if b.atom2_id < n_atoms { u[b.atom2_id] = true; } } }
            u
        };
        let mut cp: Vec<usize> = (0..n_atoms).collect();
        let mut multiple_bonds = 0usize;
        for b in &molecule.bonds {
            if b.atom1_id >= n_atoms || b.atom2_id >= n_atoms { continue; }
            let multiple = b.bond_order >= 2.0 || format!("{:?}", b.bond_type).to_lowercase().contains("arom");
            if multiple || (unsat[b.atom1_id] && unsat[b.atom2_id]) { let (x, y) = (find(&mut cp, b.atom1_id), find(&mut cp, b.atom2_id)); cp[x] = y; }
            if multiple { multiple_bonds += 1; }
        }
        let _ = multiple_bonds;
        let mut comps: HashMap<usize, Vec<usize>> = HashMap::new();
        for a in 0..n_atoms { if unsat[a] { let r = find(&mut cp, a); comps.entry(r).or_default().push(a); } }
        let mut comp_list: Vec<Vec<usize>> = comps.into_values().filter(|c| c.len() >= 4).collect(); comp_list.sort();
        for c in &comp_list {
            let mut props = HashMap::new(); props.insert("atoms".to_string(), Value::from(c.len()));
            let id = add_node(&mut nodes, &mut node_id_counter, ChemistryNodeType::ConjugatedSystem, format!("conjugated system of {} atoms", c.len()), format!("{} atoms joined by alternating multiple / aromatic and single bonds", c.len()), props);
            add_edge(&mut edges, mol_node_id, id, ChemistryEdgeType::Contains, "stated bond pattern");
            for &a in c { add_edge(&mut edges, atom_node(a), id, ChemistryEdgeType::PartOf, "atom of the system"); }
            nominate(&mut nominations, id, "chemistry:conjugated_system", "atoms joined by alternating multiple / aromatic and single bonds", format!("This molecule has a conjugated system: {}", said(&nodes, id)), c);
        }
        // scaffold: rings plus the chains between them (terminal non-ring atoms removed again and again)
        if !ring_nodes.is_empty() {
            let in_ring: std::collections::BTreeSet<usize> = ring_nodes.iter().flat_map(|r| r.1.iter().copied()).collect();
            let mut keep: std::collections::BTreeSet<usize> = (0..n_atoms).filter(|a| molecule.atoms.get(*a).map(|x| x.element != "H").unwrap_or(false)).collect();
            loop {
                let drop: Vec<usize> = keep.iter().copied().filter(|a| !in_ring.contains(a) && molecule.bonds.iter().filter(|b| (b.atom1_id == *a && keep.contains(&b.atom2_id)) || (b.atom2_id == *a && keep.contains(&b.atom1_id))).count() <= 1).collect();
                if drop.is_empty() { break; }
                for a in drop { keep.remove(&a); }
            }
            let mut props = HashMap::new(); props.insert("atoms".to_string(), Value::from(keep.len())); props.insert("heavy_atoms_total".to_string(), Value::from(n_atoms));
            let id = add_node(&mut nodes, &mut node_id_counter, ChemistryNodeType::Scaffold, format!("scaffold of {} atoms", keep.len()), format!("rings and the chains joining them: {} of {} atoms", keep.len(), n_atoms), props);
            add_edge(&mut edges, mol_node_id, id, ChemistryEdgeType::Contains, "side chains removed");
            for &a in &keep { add_edge(&mut edges, atom_node(a), id, ChemistryEdgeType::PartOf, "atom of the scaffold"); }
            let focus: Vec<usize> = keep.iter().copied().collect();
            nominate(&mut nominations, id, "chemistry:scaffold", "rings plus the chains between them (side chains removed)", format!("This molecule has a scaffold: {}", said(&nodes, id)), &focus);
        }
    }

    // Create reaction nodes
    for reaction in &analysis.reactions {
        let rxn_node_id = node_id_counter;
        nodes.push(ChemistryGraphNode {
            node_id: rxn_node_id,
            node_type: ChemistryNodeType::Reaction,
            label: reaction.reaction_name.clone().unwrap_or_else(|| if matches!(reaction.reaction_type, ReactionType::Unknown) { format!("reaction {}", reaction.reaction_id) } else { format!("{:?}", reaction.reaction_type) }),
            content: reaction.reaction_smiles.clone(),
            smiles: Some(reaction.reaction_smiles.clone()),
            // 2026-12-15: the node used to carry NOTHING but the SMILES (properties was empty): reaction_id, the type, is_balanced, balanced_equation, atom_mapping, the mechanism and every other stated
            // field of ReactionAnalysis (the reaction_balance judge's own input) were in the analysis and never in the graph. The whole stated structure is the node's properties, so a field added later
            // cannot be missed either; the name and SMILES stay as label and content.
            properties: match serde_json::to_value(reaction) { Ok(Value::Object(m)) => m.into_iter().filter(|(k, _)| k != "reaction_smiles" && k != "reaction_name").collect(), _ => HashMap::new() },
            annotations: vec![],
        });
        node_id_counter += 1;
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): PATHWAYS and part-whole. (1) each `analysis.pathways` entry becomes a Pathway node; its reaction strings are matched to Reaction nodes by label or reaction SMILES (exact); matched reactions are Contained by the pathway in order and consecutive ones get `PrecedesIn` (a→b) and the stored inverse `FollowsIn` (b→a). A reaction string with no node is listed in the pathway's `unmatched_reactions` property — no node is invented. (2) `PartOf` = the stored inverse of every `Contains` (child → parent) so part-whole is reachable inbound.
    for pw in &analysis.pathways {
        let pid = node_id_counter; node_id_counter += 1;
        let (mut matched, mut unmatched): (Vec<u64>, Vec<String>) = (Vec::new(), Vec::new());
        for r in &pw.reactions { match nodes.iter().find(|n| n.node_type == ChemistryNodeType::Reaction && (n.label == *r || n.content == *r)) { Some(n) => matched.push(n.node_id), None => unmatched.push(r.clone()) } }
        let mut props = HashMap::new(); props.insert("unmatched_reactions".to_string(), Value::from(unmatched)); props.insert("total_steps".to_string(), Value::from(pw.total_steps as u64));
        nodes.push(ChemistryGraphNode { node_id: pid, node_type: ChemistryNodeType::Pathway, label: pw.name.clone(), content: format!("{:?} pathway, {} reactions", pw.pathway_type, pw.reactions.len()), smiles: None, properties: props, annotations: vec![] });
        for m in &matched { let id = edges.len() as u64 + 1; edges.push(ChemistryGraphEdge { edge_id: id, from_node: pid, to_node: *m, edge_type: ChemistryEdgeType::Contains, weight: 1.0, properties: HashMap::new() }); }
        for w in matched.windows(2) {
            let id = edges.len() as u64 + 1; edges.push(ChemistryGraphEdge { edge_id: id, from_node: w[0], to_node: w[1], edge_type: ChemistryEdgeType::PrecedesIn, weight: 1.0, properties: HashMap::new() });
            let id = edges.len() as u64 + 1; edges.push(ChemistryGraphEdge { edge_id: id, from_node: w[1], to_node: w[0], edge_type: ChemistryEdgeType::FollowsIn, weight: 1.0, properties: HashMap::new() });
        }
    }
    {
        let parts: Vec<(u64, u64)> = edges.iter().filter(|e| e.edge_type == ChemistryEdgeType::Contains).map(|e| (e.to_node, e.from_node)).collect();
        for (child, parent) in parts { let id = edges.len() as u64 + 1; edges.push(ChemistryGraphEdge { edge_id: id, from_node: child, to_node: parent, edge_type: ChemistryEdgeType::PartOf, weight: 1.0, properties: HashMap::new() }); }
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14; REVISED same day — operator: "is exact matching a rule? shouldn't this be smarter, on the graph"): REACTION PARTICIPANTS from each reaction's own SMILES ("reactants>agents>products", components split on '.').
    // A component is the SAME molecule as a Molecule node when their PARSED MOLECULAR GRAPHS are isomorphic (molparse::identity_key as the candidate index + molparse::same_molecule to confirm) — string spelling no longer matters ("CCO" = "OCC"). Stereo is not distinguished (constitution identity, stated).
    // Every component gets an outcome on the reaction node: matched (edge written) · `unresolved_components` (parsed, no Molecule in this graph has that constitution — a real compound this graph has not seen: kept for the compound hub / review, never guessed) · `undecided_components` (isomorphism search budget exhausted) · `unparsed_components` (the parser rejected it, with its error).
    // Edges: `Produces` reaction → product molecule, `ReactsWith` between matched reactants, `CatalyzedBy` reaction → agent molecule.
    {
        let mut by_key: HashMap<String, Vec<(u64, molparse::ParsedMol)>> = HashMap::new();
        for n in nodes.iter().filter(|n| n.node_type == ChemistryNodeType::Molecule) { if let Some(sm) = &n.smiles { if let Ok(m) = molparse::parse_smiles(sm) { by_key.entry(molparse::identity_key(&m)).or_default().push((n.node_id, m)); } } }
        let rxns: Vec<(u64, String)> = nodes.iter().filter(|n| n.node_type == ChemistryNodeType::Reaction).filter_map(|n| n.smiles.clone().map(|s| (n.node_id, s))).collect();
        for (rid, rs) in rxns {
            let parts: Vec<&str> = rs.split('>').collect();
            if parts.len() != 3 { continue; }
            let comps = |p: &str| p.split('.').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>();
            let (re, ag, pr) = (comps(parts[0]), comps(parts[1]), comps(parts[2]));
            let (mut unresolved, mut undecided, mut unparsed): (Vec<String>, Vec<String>, Vec<String>) = (Vec::new(), Vec::new(), Vec::new());
            // F8 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): ATOM BALANCE — a conservation CONSTRAINT (independent of the matching): element counts of all reactants vs all products
            // (agents excluded). Reaction SMILES carries no stoichiometric coefficients, so an imbalance can be a missing coefficient rather than a parse error — recorded as
            // evidence for review (`atom_balance`), never used to rewrite the reaction.
            let sum = |cs: &Vec<String>| -> Option<(std::collections::BTreeMap<String, i64>, bool)> { let mut m = std::collections::BTreeMap::new(); let mut hr = true; for c in cs { let p = molparse::parse_smiles(c).ok()?; let cp = molparse::composition(&p); hr &= cp.hydrogens_resolved; for (k, v) in cp.counts { *m.entry(k).or_insert(0i64) += v as i64; } } Some((m, hr)) };
            let balance = match (sum(&re), sum(&pr)) { (Some((a, ha)), Some((b, hb))) => { let mut diff = std::collections::BTreeMap::new(); for k in a.keys().chain(b.keys()) { let d = b.get(k).copied().unwrap_or(0) - a.get(k).copied().unwrap_or(0); if d != 0 { diff.insert(k.clone(), d); } } serde_json::json!({"balanced": diff.is_empty(), "products_minus_reactants": diff, "hydrogens_resolved": ha && hb, "note": "no stoichiometric coefficients in reaction SMILES — an imbalance may be a coefficient, not an error"}) } _ => serde_json::json!({"balanced": null, "reason": "a component did not parse"}) };
            let mut look = |c: &String| -> Option<u64> {
                let m = match molparse::parse_smiles(c) { Ok(m) => m, Err(e) => { unparsed.push(format!("{c}: {e}")); return None; } };
                let mut saw_undecided = false;
                for (nid, cand) in by_key.get(&molparse::identity_key(&m)).map(|v| v.as_slice()).unwrap_or(&[]) {
                    match molparse::same_molecule(&m, cand) { Some(true) => return Some(*nid), None => saw_undecided = true, Some(false) => {} }
                }
                if saw_undecided { undecided.push(c.clone()); } else { unresolved.push(c.clone()); }
                None
            };
            let re_n: Vec<u64> = re.iter().filter_map(|c| look(c)).collect(); let ag_n: Vec<u64> = ag.iter().filter_map(|c| look(c)).collect(); let pr_n: Vec<u64> = pr.iter().filter_map(|c| look(c)).collect();
            // 2026-12-19 (operator: nothing that waits on a judgement is only listed): a component the isomorphism search left UNDECIDED is put to the judge, once per candidate
            // molecule of the same composition key, with both structures shown. A YES writes the participant's edges exactly as a decided match writes them (each edge's basis says
            // the match is the judge's) and the verdict goes on the reaction node; a NO, or no candidate confirmed, leaves it in `undecided_components` as before.
            let mut judged_matches: Vec<Value> = Vec::new();
            if run_judge && !undecided.is_empty() {
                let mut still_undecided: Vec<String> = Vec::new();
                for c in &undecided {
                    let candidates: Vec<(u64, String, String)> = molparse::parse_smiles(c).ok().map(|m| molparse::identity_key(&m)).and_then(|k| by_key.get(&k)).map(|v| v.iter().filter_map(|(nid, _)| nodes.iter().find(|n| n.node_id == *nid).map(|n| (*nid, n.label.clone(), n.smiles.clone().unwrap_or_default()))).collect()).unwrap_or_default();
                    let mut hit: Option<(u64, Value)> = None;
                    for (nid, label, csmiles) in &candidates {
                        let q = format!("A reaction names the component {c} as a participant. This graph holds a molecule {label} (SMILES {csmiles}). An exact molecular-graph comparison ran out of its search budget and could not decide.\nIs {c} the SAME compound as {csmiles} (the same constitution; stereo is not counted)?");
                        if judge::confirm(|p: String| model_call::ask("chemistry", "undecided_component", p, 20), &q, true).await {
                            hit = Some((*nid, judge::verdict_record("chemistry:undecided_component", "molecular-graph isomorphism left undecided (search budget)", &q, true)));
                            break;
                        }
                        judge::record_unresolved("chemistry:undecided_component", &format!("{c} against {csmiles}"), &q);   // a NO is kept for review, never dropped
                    }
                    match hit {
                        Some((nid, verdict)) => {
                            let role = if re.contains(c) { "reactant" } else if ag.contains(c) { "agent" } else if pr.contains(c) { "product" } else { "unplaced" };
                            let said = "judged the same compound as the reaction component (the isomorphism search was undecided)";
                            let marked = |extra: Option<(&str, u64)>| { let mut p = HashMap::new(); p.insert("basis".to_string(), Value::from(said)); p.insert("judged".to_string(), Value::from(true)); p.insert("component".to_string(), Value::from(c.clone())); if let Some((k, v)) = extra { p.insert(k.to_string(), Value::from(v)); } p };
                            match role {
                                "product" => { let id = edges.len() as u64 + 1; edges.push(ChemistryGraphEdge { edge_id: id, from_node: rid, to_node: nid, edge_type: ChemistryEdgeType::Produces, weight: 1.0, properties: marked(None) }); }
                                "agent" => { let id = edges.len() as u64 + 1; edges.push(ChemistryGraphEdge { edge_id: id, from_node: rid, to_node: nid, edge_type: ChemistryEdgeType::CatalyzedBy, weight: 1.0, properties: marked(None) }); }
                                "reactant" => { for other in &re_n { if *other != nid { let id = edges.len() as u64 + 1; edges.push(ChemistryGraphEdge { edge_id: id, from_node: nid, to_node: *other, edge_type: ChemistryEdgeType::ReactsWith, weight: 1.0, properties: marked(Some(("reaction_node", rid))) }); } } }
                                _ => {}
                            }
                            judged_matches.push(serde_json::json!({ "component": c, "role": role, "molecule_node": nid, "judgement": verdict }));
                        }
                        None => still_undecided.push(c.clone()),
                    }
                }
                undecided = still_undecided;
            }
            for p in &pr_n { let id = edges.len() as u64 + 1; edges.push(ChemistryGraphEdge { edge_id: id, from_node: rid, to_node: *p, edge_type: ChemistryEdgeType::Produces, weight: 1.0, properties: HashMap::new() }); }
            for a in &ag_n { let id = edges.len() as u64 + 1; edges.push(ChemistryGraphEdge { edge_id: id, from_node: rid, to_node: *a, edge_type: ChemistryEdgeType::CatalyzedBy, weight: 1.0, properties: HashMap::new() }); }
            for i in 0..re_n.len() { for j in (i + 1)..re_n.len() { let id = edges.len() as u64 + 1; edges.push(ChemistryGraphEdge { edge_id: id, from_node: re_n[i], to_node: re_n[j], edge_type: ChemistryEdgeType::ReactsWith, weight: 1.0, properties: { let mut p = HashMap::new(); p.insert("reaction_node".to_string(), Value::from(rid)); p } }); } }
            if let Some(n) = nodes.iter_mut().find(|n| n.node_id == rid) {
                n.properties.insert("identity_basis".to_string(), Value::from("molecular-graph isomorphism (constitution; stereo not distinguished)"));
                n.properties.insert("atom_balance".to_string(), balance.clone());
                for (k, v) in [("unresolved_components", unresolved), ("undecided_components", undecided), ("unparsed_components", unparsed)] { if !v.is_empty() { n.properties.insert(k.to_string(), Value::from(v)); } }
                if !judged_matches.is_empty() { n.properties.insert("judged_components".to_string(), serde_json::json!(judged_matches)); }
            }
        }
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): ISOMERS — Molecule nodes with the SAME molecular formula (the parser's own formula) whose molecular graphs are
    // NOT the same constitution (same_molecule = Some(false)) get `IsomerOf` {kind: constitutional}; the same constitution with different tetrahedral or cis/trans stereo
    // (same_molecule_stereo = Some(false)) gets `IsomerOf` {kind: stereoisomer}. Undecided pairs (search budget) are listed on the nodes (`isomer_undecided`), never an edge.
    {
        let mols: Vec<(u64, String, molparse::ParsedMol)> = nodes.iter().filter(|n| n.node_type == ChemistryNodeType::Molecule).filter_map(|n| { let f = n.properties.get("formula")?.as_str()?.to_string(); let m = molparse::parse_smiles(n.smiles.as_ref()?).ok()?; Some((n.node_id, f, m)) }).collect();
        let mut by_f: HashMap<&str, Vec<usize>> = HashMap::new(); for (i, m) in mols.iter().enumerate() { by_f.entry(m.1.as_str()).or_default().push(i); }
        let mut undecided: HashMap<u64, Vec<u64>> = HashMap::new();
        for idx in by_f.values() { for x in 0..idx.len() { for y in (x + 1)..idx.len() {
            let (a, b) = (&mols[idx[x]], &mols[idx[y]]);
            let kind = match molparse::same_molecule(&a.2, &b.2) { Some(false) => Some("constitutional"), Some(true) => match molparse::same_molecule_stereo(&a.2, &b.2) { Some(false) => Some("stereoisomer"), Some(true) => None, None => { undecided.entry(a.0).or_default().push(b.0); None } }, None => { undecided.entry(a.0).or_default().push(b.0); None } };
            if let Some(k) = kind {
                let id = edges.len() as u64 + 1; edges.push(ChemistryGraphEdge { edge_id: id, from_node: a.0, to_node: b.0, edge_type: ChemistryEdgeType::IsomerOf, weight: 1.0, properties: { let mut p = HashMap::new(); p.insert("kind".to_string(), Value::from(k)); p.insert("formula".to_string(), Value::from(a.1.clone())); p } });
                // (2026-12-19) the comparison's claim is judged with both structures shown
                let (name, structure) = (|nid: u64| nodes.iter().find(|n| n.node_id == nid).map(|n| n.label.clone()).unwrap_or_default(), |nid: u64| nodes.iter().find(|n| n.node_id == nid).and_then(|n| n.smiles.clone()).unwrap_or_default());
                edge_nominations.push(judge::Nomination { id, site: "chemistry:isomer_of", nominated_by: "the same formula by the parser, and a molecular-graph comparison (molparse::same_molecule)".to_string(), question: format!("Two molecules in this record have the same molecular formula {}. {} (SMILES {}) and {} (SMILES {}) are {} isomers.\nIs this claim correct?", a.1, name(a.0), structure(a.0), name(b.0), structure(b.0), if k == "constitutional" { "constitutional (a different connectivity)" } else { "stereo (the same connectivity, a different stereo)" }) });
            }
        } } }
        // 2026-12-19 (operator: nothing that waits on a judgement is only listed): a pair the stereo comparison left undecided is put to the judge with both structures
        // shown. A YES writes the IsomerOf edge exactly as a decided comparison does (its basis says the verdict is the judge's); a NO leaves the pair listed, and is kept for review.
        if run_judge {
            let mut decided: Vec<(u64, u64)> = Vec::new();
            for (a, bs) in &undecided {
                for b in bs {
                    let (name, structure, formula) = (|nid: u64| nodes.iter().find(|n| n.node_id == nid).map(|n| n.label.clone()).unwrap_or_default(), |nid: u64| nodes.iter().find(|n| n.node_id == nid).and_then(|n| n.smiles.clone()).unwrap_or_default(), |nid: u64| mols.iter().find(|m| m.0 == nid).map(|m| m.1.clone()).unwrap_or_default());
                    let q = format!("Two molecules in this record have the same formula {} and the same connectivity by an exact comparison; their stereo comparison ran out of its search budget: {} (SMILES {}) and {} (SMILES {}).\nAre they STEREOISOMERS (the same connectivity and a different stereo)?", formula(*a), name(*a), structure(*a), name(*b), structure(*b));
                    if judge::confirm(|p: String| model_call::ask("chemistry", "undecided_isomer_pair", p, 20), &q, true).await {
                        let id = edges.len() as u64 + 1;
                        let mut p = HashMap::new();
                        p.insert("kind".to_string(), Value::from("stereoisomer")); p.insert("formula".to_string(), Value::from(formula(*a))); p.insert("basis".to_string(), Value::from("judged stereoisomers (the stereo comparison was undecided)")); p.insert("judged".to_string(), Value::from(true));
                        edges.push(ChemistryGraphEdge { edge_id: id, from_node: *a, to_node: *b, edge_type: ChemistryEdgeType::IsomerOf, weight: 1.0, properties: p });
                        decided.push((*a, *b));
                    } else {
                        judge::record_unresolved("chemistry:undecided_isomer_pair", &format!("nodes {a} and {b}"), &q);
                    }
                }
            }
            for (a, b) in decided { if let Some(v) = undecided.get_mut(&a) { v.retain(|x| *x != b); } }
            undecided.retain(|_, v| !v.is_empty());
        }
        for n in nodes.iter_mut() { if let Some(v) = undecided.get(&n.node_id) { n.properties.insert("isomer_undecided".to_string(), serde_json::json!(v)); } }
    }

    // 2026-12-19: THE WHOLE GRAPH'S SEMANTIC RELATIONS. Every executor-template crate asks the model for typed relations over its nodes and votes each one (HOOK 2).
    // This crate never had it: no model ever saw this graph whole, and only the relations the rules write existed. Now every node is shown (in windows sized to
    // the reading model), each proposal is checked against the node ids and voted, a refused or untypable one is kept for review, and a confirmed one is an
    // edge with its evidence. Structural pass: none are asked, so the two builds line up by node id.
    let mut proposed: Vec<(u64, u64, ChemistryEdgeType, String)> = Vec::new();
    if run_judge { proposed = infer_semantic_relationships_validated(&nodes).await; }

    let nodes_len = nodes.len();
    let edge_count = edges.len();
    let mut final_graph = ChemistryGraph {
        graph_id,
        name: graph_name.unwrap_or_else(|| format!("Chemistry Graph {}", graph_id)),
        modality: MODALITY.to_string(),
        project_id,
        nodes,
        edges,
        metadata: GraphMetadata {
            node_count: nodes_len,
            edge_count: edge_count,
            molecule_count: analysis.molecules.len(),
            reaction_count: analysis.reactions.len(),
            total_atoms,
            total_bonds,
            // 2026-12-19 (master prompt 0.13 B; widened the same day): true only of a build that judged (the structural pass says of itself that no judgement was asked)
            semantic_enriched: run_judge,
            cross_modal_links: 0,
            persist_error: None,
        },
        created_at: now.clone(),
        updated_at: now,
    };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, None, &supplied) {
        eprintln!("chemistry create_graph: supplied records not drawn: {e}");
    }
    for (from, to, edge_type, evidence) in proposed {
        if final_graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && e.edge_type == edge_type) {
            // a rule already wrote this relation; the model's evidence for it is kept for review, not written as a second edge of the same kind
            judge::record_unresolved("chemistry:proposed_relation", &format!("{from} -> {to} {edge_type:?} (a rule already wrote it)"), &evidence);
            continue;
        }
        let mut properties = HashMap::new();
        properties.insert("basis".to_string(), Value::from("proposed by the model over the whole graph and voted (chemistry:proposed_relation)"));
        properties.insert("judged".to_string(), Value::from(true));
        properties.insert("evidence".to_string(), Value::from(evidence));
        let id = final_graph.edges.len() as u64 + 1;
        final_graph.edges.push(ChemistryGraphEdge { edge_id: id, from_node: from, to_node: to, edge_type, weight: 1.0, properties });
    }
    if run_judge {
        // every nomination is judged with its context; the verdict's record is written beside the claim, which stays whatever the verdict
        let ask = |site: &str, p: String| { let site = site.strip_prefix("chemistry:").unwrap_or(site).to_string(); async move { model_call::ask("chemistry", &site, p, 20).await } };
        for (id, verdict, yes) in judge::judge_nominations(&nominations, ask).await {
            if let Some(n) = final_graph.nodes.iter_mut().find(|n| n.node_id == id) { n.properties.insert("judged".to_string(), Value::from(yes)); n.properties.insert("judgement".to_string(), verdict); }
        }
        for (id, verdict, yes) in judge::judge_nominations(&edge_nominations, ask).await {
            if let Some(e) = final_graph.edges.iter_mut().find(|e| e.edge_id == id) { e.properties.insert("judged".to_string(), Value::from(yes)); e.properties.insert("judgement".to_string(), verdict); }
        }
        if !riders.is_empty() {
            // the claims that ride on a node carrying several: one question each, every verdict kept on its node
            let list: Vec<judge::Nomination> = riders.iter().enumerate().map(|(i, (_, site, _, question))| judge::Nomination { id: i as u64, site: *site, nominated_by: "a rule of this pipeline on the parsed structure".to_string(), question: question.clone() }).collect();
            let mut rows: Vec<Value> = riders.iter().map(|(_, site, of, _)| serde_json::json!({ "site": site, "of": of, "judged": null, "judgement": { "verdict": "none", "note": "no verdict came back; the claim is unchanged and says it was not judged" } })).collect();
            for (id, verdict, yes) in judge::judge_nominations(&list, ask).await {
                if let Some(row) = rows.get_mut(id as usize) { row["judged"] = Value::from(yes); row["judgement"] = verdict; }
            }
            let mut done: Vec<u64> = Vec::new();
            for (node, _, _, _) in &riders {
                if done.contains(node) { continue; }
                done.push(*node);
                if let Some(n) = final_graph.nodes.iter_mut().find(|x| x.node_id == *node) {
                    let mine: Vec<Value> = rows.iter().zip(&riders).filter(|(_, (r, _, _, _))| r == node).map(|(row, _)| row.clone()).collect();
                    n.properties.insert("claim_judgements".to_string(), Value::Array(mine));
                }
            }
        }
    } else {
        // the structural pass: each nominated node and edge says its judgement waits for the judged pass
        let waiting = || Value::String(graph_enrich::PENDING_LABEL.to_string());
        for n in &nominations { if let Some(node) = final_graph.nodes.iter_mut().find(|x| x.node_id == n.id) { node.properties.insert("judged".to_string(), Value::Null); node.properties.insert("judgement".to_string(), waiting()); } }
        for n in &edge_nominations { if let Some(edge) = final_graph.edges.iter_mut().find(|x| x.edge_id == n.id) { edge.properties.insert("judged".to_string(), Value::Null); edge.properties.insert("judgement".to_string(), waiting()); } }
        // and each claim that rides on a node says so on its node
        for (node, site, of, _) in &riders {
            if let Some(x) = final_graph.nodes.iter_mut().find(|x| x.node_id == *node) {
                x.properties.insert("judged".to_string(), Value::Null);
                match x.properties.entry("claim_judgements".to_string()).or_insert_with(|| Value::Array(Vec::new())) {
                    Value::Array(items) => items.push(serde_json::json!({ "site": site, "of": of, "judged": null, "judgement": waiting() })),
                    _ => {}
                }
            }
        }
    }
    // the counts say what the graph holds after the additions above (they were taken before them)
    final_graph.metadata.node_count = final_graph.nodes.len();
    final_graph.metadata.edge_count = final_graph.edges.len();
    Ok(final_graph)
}

/// (2026-12-19) What a judged question shows of the molecule a claim is about: its name (when the source states one), its formula and its SMILES (the SMILES
/// whole when it fits a quarter of the reading window, the house rule for what one call may carry; else stated by its length, never silently cut), and the
/// atoms within two bonds of the claim's own atoms (element and index as the graph names them, charge, hybridisation) with the bonds among them. An empty
/// `focus` is a claim about the whole molecule: every atom is shown.
fn molecule_context(molecule: &MoleculeAnalysis, focus: &[usize]) -> String {
    let n = molecule.atoms.len();
    let mut shown: std::collections::BTreeSet<usize> = if focus.is_empty() { (0..n).collect() } else { focus.iter().copied().filter(|a| *a < n).collect() };
    if !focus.is_empty() {
        for _ in 0..2 {
            let next: Vec<usize> = molecule.bonds.iter().filter(|b| b.atom1_id < n && b.atom2_id < n && (shown.contains(&b.atom1_id) != shown.contains(&b.atom2_id))).flat_map(|b| [b.atom1_id, b.atom2_id]).collect();
            shown.extend(next);
        }
    }
    let atoms: Vec<String> = shown.iter().filter_map(|&a| molecule.atoms.get(a).map(|x| format!("{}{}{} ({:?})", x.element, x.atom_id, if x.formal_charge != 0 { format!("({:+})", x.formal_charge) } else { String::new() }, x.hybridization))).collect();
    let bonds: Vec<String> = molecule.bonds.iter().filter(|b| b.atom1_id < n && b.atom2_id < n && shown.contains(&b.atom1_id) && shown.contains(&b.atom2_id)).map(|b| format!("{}{}{}{}{}", molecule.atoms[b.atom1_id].element, molecule.atoms[b.atom1_id].atom_id, if b.is_aromatic { ":" } else { "-" }, molecule.atoms[b.atom2_id].element, molecule.atoms[b.atom2_id].atom_id)).collect();
    let named = molecule.name.as_ref().map(|s| format!(" named {s}")).unwrap_or_default();
    let smiles = if molecule.smiles.is_empty() { String::new() } else {
        let len = molecule.smiles.chars().count();
        match semantic_relations::reading_window_tokens() { Some(w) if len > w / 4 => format!("; its SMILES is {len} characters, more than a quarter of the reading window, so the atoms and bonds follow instead"), _ => format!("; SMILES {}", molecule.smiles) }
    };
    format!("The molecule has formula {}{named}{smiles}. Atoms{}: {}. Bonds among them (a:b is an aromatic bond): {}.", molecule.formula, if focus.is_empty() { "" } else { " within two bonds of the claim's own atoms" }, if atoms.is_empty() { "none stated".to_string() } else { atoms.join(", ") }, if bonds.is_empty() { "none".to_string() } else { bonds.join(", ") })
}

/// The edge types the model may name for a proposed relation, by the names the graph stores; any other name is no edge (the proposal is kept for review).
fn map_chem_edge_str(s: &str) -> Option<ChemistryEdgeType> {
    Some(match s.trim() {
        "Contains" => ChemistryEdgeType::Contains,
        "BondedTo" => ChemistryEdgeType::BondedTo,
        "PartOf" => ChemistryEdgeType::PartOf,
        "FusedWith" => ChemistryEdgeType::FusedWith,
        "SpiroWith" => ChemistryEdgeType::SpiroWith,
        "BridgedWith" => ChemistryEdgeType::BridgedWith,
        "SubstituentOn" => ChemistryEdgeType::SubstituentOn,
        "DistanceTo" => ChemistryEdgeType::DistanceTo,
        "ReactsWith" => ChemistryEdgeType::ReactsWith,
        "Produces" => ChemistryEdgeType::Produces,
        "CatalyzedBy" => ChemistryEdgeType::CatalyzedBy,
        "SimilarTo" => ChemistryEdgeType::SimilarTo,
        "IsomerOf" => ChemistryEdgeType::IsomerOf,
        "PrecedesIn" => ChemistryEdgeType::PrecedesIn,
        "FollowsIn" => ChemistryEdgeType::FollowsIn,
        "DescribedBy" => ChemistryEdgeType::DescribedBy,
        "ImplementedBy" => ChemistryEdgeType::ImplementedBy,
        _ => return None,
    })
}

/// (2026-12-19) One window of the graph: the model proposes typed relations among the nodes shown; each is checked against the ids of THAT window (`from`,
/// `to` must be ids shown, never invented) and the relation against the ZSEI names and this graph's edge types. A proposal that fails a check is not an edge.
async fn infer_semantic_relationships_window(nodes: &[ChemistryGraphNode]) -> Vec<(u64, u64, ChemistryEdgeType, String)> {
    if nodes.len() < 2 { return vec![]; }
    let node_list: Vec<serde_json::Value> = nodes.iter().map(|n| serde_json::json!({ "node_id": n.node_id, "type": format!("{:?}", n.node_type), "label": n.label, "content": n.content })).collect();
    let prompt = format!(r#"Identify the semantic relationships between these nodes of a chemistry graph (a record's molecules with their atoms, bonds, functional groups, rings, properties and derived structures, its reactions and pathways).

Nodes: {}

Edge types this graph holds: Contains, BondedTo, PartOf, FusedWith, SpiroWith, BridgedWith, SubstituentOn, DistanceTo, ReactsWith, Produces, CatalyzedBy, SimilarTo, IsomerOf, PrecedesIn, FollowsIn, DescribedBy, ImplementedBy

Give each item "edge_type" (one of those names), "relation" (one of: {}), "reason" (a short reason) and "evidence" (what in the two nodes' own content states it). Propose a relationship only where the nodes' own content supports it: a relation a rule already wrote is of no interest; one no rule could write (a structural family, a shared mechanism, a compound a pathway's step is an example of) is.

Return ONLY a valid JSON array:
[{{"from_node_id": N, "to_node_id": M, "edge_type": "TypeName", "reason": "brief", "relation": "RelationName", "evidence": "short reason"}}]"#,
        serde_json::to_string_pretty(&node_list).unwrap_or_default(),
        semantic_relations::ZSEI_RELATIONS.join(", "));
    let raw = match model_call::ask("chemistry", "proposed_relation", prompt, semantic_relations::reply_budget_tokens()).await {
        Ok(raw) => raw,
        Err(e) => { eprintln!("chemistry semantic relations: the proposal call failed, so this window proposed nothing: {e}"); return vec![]; }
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
    // every proposal is either an edge to vote on or a row for review: none is dropped without a record
    let mut edges: Vec<(u64, u64, ChemistryEdgeType, String)> = Vec::new();
    for v in &items {
        let shown = v.to_string();
        let (Some(from), Some(to)) = (v["from_node_id"].as_u64(), v["to_node_id"].as_u64()) else {
            judge::record_unresolved("chemistry:proposed_relation", &shown, "a node id that is not a number, so no node of this window");
            continue;
        };
        let label = v["relation"].as_str().unwrap_or("").trim().to_string();
        if !accepted.contains(&(from.to_string(), to.to_string(), label)) {
            judge::record_unresolved("chemistry:proposed_relation", &shown, "not accepted by the structural check: a node id not shown in this window, a pair of one node with itself, or a relation name with no ZSEI mapping");
            continue;
        }
        match map_chem_edge_str(v["edge_type"].as_str().unwrap_or("")) {
            Some(edge_type) => edges.push((from, to, edge_type, v["reason"].as_str().unwrap_or("").to_string())),
            None => judge::record_unresolved("chemistry:proposed_relation", &shown, "an edge_type this graph does not hold"),
        }
    }
    edges
}

/// (2026-12-19) The whole graph, in windows that each fit the reading model (every node is in at least one); each proposal is then voted, and a refused one is kept
/// for review in the store the host's meta loop reads. Returns the confirmed ones `(from, to, edge type, reason)`.
async fn infer_semantic_relationships_validated(nodes: &[ChemistryGraphNode]) -> Vec<(u64, u64, ChemistryEdgeType, String)> {
    if nodes.len() < 2 { return vec![]; }
    let mut all: Vec<(u64, u64, ChemistryEdgeType, String)> = Vec::new();
    for (a, b) in semantic_relations::windows_for(&nodes.iter().map(|n| n.content.len()).collect::<Vec<usize>>()) {
        for e in infer_semantic_relationships_window(&nodes[a..b]).await {
            if !all.iter().any(|x| x.0 == e.0 && x.1 == e.1 && x.2 == e.2) { all.push(e); }
        }
    }
    let describe = |id: &u64| nodes.iter().find(|n| n.node_id == *id).map(|n| format!("{:?}: {}", n.node_type, n.content));
    let (kept, refused) = judge::vote_relations("chemistry:proposed_relation", all, describe, |p: String| async move { model_call::ask("chemistry", "proposed_relation", p, 20).await }).await;
    for (what, why) in refused { judge::record_unresolved("chemistry:proposed_relation", &what, &why); }
    kept
}

async fn update_graph(graph_id: u64, updates: ChemistryGraphUpdate) -> Result<ChemistryGraph, String> {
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
        let abs = std::path::Path::new(&dir).join(format!("graphs/chemistry_{}.json", graph_id));
        let tmp = abs.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&graph).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &abs).map_err(|e| format!("graph update NOT saved ({}): {e}", abs.display()))?;
    }
    Ok(graph)
}

async fn query_graph(graph_id: u64, query: ChemistryQuery) -> Result<QueryResult, String> {
    let graph = get_graph(graph_id).await?;
    let limit = query.limit.unwrap_or(usize::MAX);   // 2026-11-27: no default cap (was 100); a caller states a limit when it wants one

    let (nodes, edges) = match query.query_type.clone() {
        ChemistryQueryType::GetNodesByType { node_type } => {
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| n.node_type == node_type)
                .take(limit)
                .cloned()
                .collect();
            (matching_nodes, vec![])
        }

        ChemistryQueryType::FindByFunctionalGroup { group_name } => {
            let group_lower = group_name.to_lowercase();
            let matching_nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| {
                    n.node_type == ChemistryNodeType::FunctionalGroup
                        && n.label.to_lowercase().contains(&group_lower)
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

async fn get_graph(graph_id: u64) -> Result<ChemistryGraph, String> {
    // 2026-11-27: this returned an EMPTY graph (no nodes, no edges) with invented fields (project 1, "now" timestamps)
    // for ANY graph id — every action that loads a graph worked on nothing. It now loads the persisted sidecar (graphs/chemistry_<id>.json, written by persist_chemistry_graph);
    // a parse failure is an error; fields an older sidecar did not store are STATED unknowns (0 / NaN / empty), never invented.
    let dir = env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let abs = std::path::Path::new(&dir).join(format!("graphs/chemistry_{}.json", graph_id));
    let raw = std::fs::read_to_string(&abs).map_err(|e| format!("no persisted chemistry graph at {}: {e}", abs.display()))?;
    let sidecar: serde_json::Value = serde_json::from_str(&raw).map_err(|e| format!("corrupt chemistry graph sidecar {}: {e}", abs.display()))?;
    let nodes = serde_json::from_value(sidecar.get("nodes").cloned().unwrap_or(serde_json::json!([])))
        .map_err(|e| format!("chemistry graph sidecar {}: nodes do not match the node schema: {e}", abs.display()))?;
    let edges = serde_json::from_value(sidecar.get("edges").cloned().unwrap_or(serde_json::json!([])))
        .map_err(|e| format!("chemistry graph sidecar {}: edges do not match the edge schema: {e}", abs.display()))?;
    Ok(ChemistryGraph {
        graph_id,
        name: sidecar.get("name").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| format!("chemistry graph {}", graph_id)),
        modality: MODALITY.to_string(),
        project_id: sidecar.get("project_id").and_then(|v| v.as_u64()).unwrap_or(0),
        nodes,
        edges,
        metadata: sidecar.get("metadata").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default(),
        created_at: sidecar.get("created_at").and_then(|v| v.as_str()).map(String::from).unwrap_or_default(),
        updated_at: sidecar.get("updated_at").and_then(|v| v.as_str()).map(String::from).unwrap_or_default(),
    })
}

/// Append one real ZSEI Relation (RelatedTo, discovered_via Manual) to a
/// container's existing `context.relationships`, preserving every other
/// context field exactly (ContainerUpdate.context is a full replace, not a
/// merge). Idempotent: skips the write if an edge to target_id already
/// exists, since this is called from both directions by link_to_modality.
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
        r.get("target_id").and_then(|t| t.as_u64()) == Some(target_id)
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
    chemistry_graph_id: u64,
    target_graph_id: u64,
    _target_modality: &str,
    relationship: CrossModalityRelation,
) -> Result<LinkResult, String> {
    // Real, bidirectional, idempotent ZSEI relationship — both containers
    // must actually exist; this used to unconditionally fabricate a
    // "success" LinkResult for any graph_id, real or not, with nothing
    // behind it. An honest error here is correct behavior, not a regression.
    add_relationship(chemistry_graph_id, target_graph_id).await?;
    add_relationship(target_graph_id, chemistry_graph_id).await?;

    Ok(LinkResult {
        link_id: generate_graph_id(),
        source_graph_id: chemistry_graph_id,
        target_graph_id,
        relationship: format!("{:?}", relationship),
        created_at: chrono::Utc::now().to_rfc3339(),
    })
}

/// 2026-12-30 (C2, ZCode's plan of 2026-12-12 "7 gen-1 honest zeros made real"): the semantic hook, built. It had answered "not built" since 2026-11-27 (it had reported success
/// with zero work before that). `OnGraphCreated` and `OnInferRelationships` run the voted inference this crate's graph build already has (`infer_semantic_relationships_validated`:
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
    let path = std::path::Path::new(&dir).join(format!("graphs/chemistry_{}.json", graph_id));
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
                    properties.insert("basis".to_string(), Value::from("proposed by the model over the whole graph and voted (chemistry:proposed_relation), by the hook OnInferRelationships"));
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
    if source_graph::intercept_judged("chemistry", source_graph::record_starts, judge::confirm_blocking) {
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
        eprintln!("Usage: chemistry --input '<json>' (or JSON on stdin)");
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
    async fn test_analyze_molecule() {
        let input = serde_json::json!({
            "action": {
                "type": "AnalyzeMolecule",
                "molecule": {"SMILES": "CO"},
                "compute_properties": true,
                "find_functional_groups": true,
                "generate_3d": false
            }
        });

        let result = execute(input).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_analyze_molecule_is_real_not_methanol() {
        let input = serde_json::json!({
            "action": {"type": "AnalyzeMolecule", "molecule": {"SMILES": "CCO"},
                       "compute_properties": true, "find_functional_groups": true, "generate_3d": true}
        });
        let out = execute(input).await.unwrap();
        let mol = &out["result"];
        assert_eq!(mol["formula"], "C2H6O");
        assert!((mol["molecular_weight"].as_f64().unwrap() - 46.069).abs() < 0.01);
        // 3D was requested for a coordinate-free SMILES: absent, with a reason, never invented.
        assert!(mol["structure_3d"].is_null());
        assert!(mol["structure_3d_absent_reason"].as_str().unwrap().contains("conformer generator"));
        assert!(mol["drug_likeness"].is_null());
    }

    #[tokio::test]
    async fn test_different_inputs_give_different_answers() {
        let a = execute(serde_json::json!({"action": {"type": "AnalyzeMolecule", "molecule": {"SMILES": "c1ccccc1"}}})).await.unwrap();
        let b = execute(serde_json::json!({"action": {"type": "AnalyzeMolecule", "molecule": {"SMILES": "CC(=O)O"}}})).await.unwrap();
        assert_eq!(a["result"]["formula"], "C6H6");
        assert_eq!(b["result"]["formula"], "C2H4O2");
    }

    #[tokio::test]
    async fn test_molfile_geometry_comes_from_coordinates() {
        let mol = "water\n  t\n\n  3  2  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.1173 O   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000    0.7572   -0.4692 H   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000   -0.7572   -0.4692 H   0  0  0  0  0  0  0  0  0  0  0  0\n  1  2  1  0\n  1  3  1  0\nM  END\n";
        let out = execute(serde_json::json!({"action": {"type": "AnalyzeMolecule", "molecule": {"MolFile": mol}, "generate_3d": true}})).await.unwrap();
        let m = &out["result"];
        assert!(m["structure_3d"]["force_field"].is_null());
        assert!(m["structure_3d"]["energy"].is_null());
        let l = m["bonds"][0]["bond_length"].as_f64().unwrap();
        assert!((l - 0.9578).abs() < 0.001);
        assert!(m["geometry"]["frame"].as_str().unwrap().starts_with("molecule:"));
    }

    #[tokio::test]
    async fn test_name_and_cas_are_refused_not_guessed() {
        let r = execute(serde_json::json!({"action": {"type": "AnalyzeMolecule", "molecule": {"Name": "aspirin"}}})).await;
        assert!(r.is_err());
        assert!(r.unwrap_err().contains("no structure is guessed"));
    }

    #[test]
    fn coefficients_are_the_smallest_whole_ones() {
        let c = |f: &[(&str, u32)]| f.iter().map(|(e, n)| (e.to_string(), *n)).collect::<std::collections::BTreeMap<_, _>>();
        let h2o = c(&[("H", 2), ("O", 1)]);
        assert_eq!(balance_coefficients(&[c(&[("H", 2)]), c(&[("O", 2)]), h2o.clone()], 2).unwrap(), vec![2, 1, 2]);
        // propane burning: C3H8 + 5 O2 -> 3 CO2 + 4 H2O
        assert_eq!(balance_coefficients(&[c(&[("C", 3), ("H", 8)]), c(&[("O", 2)]), c(&[("C", 1), ("O", 2)]), h2o.clone()], 2).unwrap(), vec![1, 5, 3, 4]);
        // permanganate and hydrochloric acid: 2 KMnO4 + 16 HCl -> 2 KCl + 2 MnCl2 + 5 Cl2 + 8 H2O
        let species = [c(&[("K", 1), ("Mn", 1), ("O", 4)]), c(&[("H", 1), ("Cl", 1)]), c(&[("K", 1), ("Cl", 1)]), c(&[("Mn", 1), ("Cl", 2)]), c(&[("Cl", 2)]), h2o.clone()];
        assert_eq!(balance_coefficients(&species, 2).unwrap(), vec![2, 16, 2, 2, 5, 8]);
        assert!(balance_coefficients(&[c(&[("H", 2)]), c(&[("O", 2)])], 1).is_err(), "nothing conserves");
    }

    #[tokio::test]
    async fn test_reaction_balance_is_computed_and_the_rest_is_absent() {
        let input = serde_json::json!({
            "action": {"type": "AnalyzeReaction",
                "reaction": {"reactants": [{"SMILES": "CCBr"}], "products": [{"SMILES": "CCO"}], "reagents": [{"SMILES": "[OH-]"}], "conditions": null, "reaction_smiles": null},
                "balance": true, "predict_mechanism": true, "compute_thermodynamics": true}
        });
        let out = execute(input).await.unwrap();
        let r = &out["result"];
        assert_eq!(r["balance_determined"], true);
        assert_eq!(r["is_balanced"], false); // CCBr -> CCO is not element-balanced
        assert!(r["mechanism"].is_null() && r["thermodynamics"].is_null() && r["kinetics"].is_null());
        assert_eq!(r["reaction_smiles"], "CCBr>>CCO");
        let bal = execute(serde_json::json!({
            "action": {"type": "AnalyzeReaction",
                "reaction": {"reactants": [{"SMILES": "C"}, {"SMILES": "O=O"}], "products": [{"SMILES": "O=C=O"}, {"SMILES": "O"}], "reagents": [], "conditions": null, "reaction_smiles": null},
                "balance": true, "predict_mechanism": false, "compute_thermodynamics": false}
        })).await.unwrap();
        // CH4 + O2 -> CO2 + H2O is NOT balanced as written (H4 vs H2): the check must say so.
        assert_eq!(bal["result"]["is_balanced"], false);
    }

    #[tokio::test]
    async fn test_substructure_and_similarity_are_not_fabricated() {
        let s = execute(serde_json::json!({"action": {"type": "FindSubstructure", "molecule": {"SMILES": "CCO"}, "pattern": "[OX2H]"}})).await;
        assert!(s.is_err());
        // 2026-11-30: similarity is MEASURED natively since 2026-11-26 (83335c4, similarity.rs fingerprints; CALL_SITE review row 35): the
        // "not fabricated" check is now that the value is the real measure — identical molecules 1, different molecules strictly between 0 and 1
        let same = execute(serde_json::json!({"action": {"type": "CompareMolecules", "molecule1": {"SMILES": "CCO"}, "molecule2": {"SMILES": "OCC"}, "method": "Tanimoto"}})).await.unwrap();
        let c = execute(serde_json::json!({"action": {"type": "CompareMolecules", "molecule1": {"SMILES": "CCO"}, "molecule2": {"SMILES": "CCN"}, "method": "Tanimoto"}})).await.unwrap();
        let val = |v: &serde_json::Value| -> f64 { let r = &v["result"]; r["similarity"].as_f64().expect("SimilarityResult.similarity") };
        assert!((val(&same) - 1.0).abs() < 1e-9, "same molecule: {}", same);
        assert!(val(&c) > 0.0 && val(&c) < 1.0, "CCO vs CCN: {}", c);
    }

    #[tokio::test]
    async fn test_predict_properties_only_returns_computable_values() {
        let out = execute(serde_json::json!({"action": {"type": "PredictProperties", "molecule": {"SMILES": "CCO"},
            "properties": ["MolecularWeight", "LogP", "HBondDonors", "Toxicity"]}})).await.unwrap();
        let p = &out["result"];
        // 2026-12-25 (master prompt 0.14, W1.3e): LogP is computed here (Wildman-Crippen) and was refused as "needs a trained model"; only Toxicity is unavailable.
        // The call states no judge, so each value's claim says it was not judged.
        assert_eq!(p["predictions"].as_array().unwrap().len(), 3);
        assert_eq!(p["unavailable"].as_array().unwrap().len(), 1);
        assert!(p["predictions"].as_array().unwrap().iter().any(|x| x["property"] == "LogP"), "{p}");
        assert!(p["claim_judgements"].as_array().map_or(false, |a| a.len() == 3 && a.iter().all(|r| r["judged"].is_null())), "{p}");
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
        let out = results_as_analysis(serde_json::json!({ "success": true, "action": "AnalyzeMolecule", "result": { "atoms": [1, 2], "bonds": [1] } }));
        assert_eq!(out["analysis"]["metadata"], serde_json::json!({ "molecule_count": 1, "reaction_count": 0, "total_atoms": 2, "total_bonds": 1 }));
        for other in [serde_json::json!({ "success": false, "action": "AnalyzeMolecule", "result": {} }), serde_json::json!({ "success": true, "action": "PredictProperties", "result": {} })] {
            assert!(results_as_analysis(other).get("analysis").is_none());
        }
    }
}
