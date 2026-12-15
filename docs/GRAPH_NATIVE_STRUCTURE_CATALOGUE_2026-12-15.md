# Graph-native structure catalogue: declared node types with no construction site (2026-12-15)

Method (tools/calibration/node_type_catalogue.py): for each modality crate, every variant of its node-type enum, counted by `Type::Variant` uses in the crate's sources. A type with no use is designed in the vocabulary and never built. Some may be built through a string map or another enum: each row must be checked before it is built. Each is a structure the graph should hold: nominated by a rule where the source states it, judged where the rule only leans on an assumption (aromaticity is one case among many).

| modality | declared | never built | the types |
|---|---|---|---|
| 3D | 16 | 5 | Curve CompositorNodeTree Sound IDProperty SpatialRelationshipNode |
| BCI | 24 | 5 | CSPComponentNode ERPComponentNode ElectrodeNode BrainRegionNode CrossModalCommandRef |
| CAD | 24 | 3 | SketchConstraintNode DrawingAnnotationNode JointGeometryNode |
| IMU | 18 | 2 | BodySegmentNode MagneticFieldNode |
| audio | 11 | 4 | Chord Beat Event Note |
| biology | 13 | 1 | SignalingEventNode |
| chemistry | 11 | 2 | Bond Property |
| code | 11 | 3 | Module Export Block |
| control | 22 | 4 | SetPointNode ZeroNode IdentifiedModelNode CrossModalRef |
| depth | 16 | 3 | PointCloudNode NormalVectorField RegistrationResultNode |
| dna | 12 | 2 | Motif Domain |
| eeg | 10 | 4 | Epoch Band ERP Connectivity |
| electromagnetic | 17 | 3 | UnclassifiedSignalNode MultipathComponentNode FrequencyAllocationNode |
| geospatial | 20 | 6 | BoundaryNode TrajectoryPointNode RasterLayerNode NetworkNodeGeo NetworkEdgeGeo TopologyNode |
| haptic | 19 | 1 | SensorGeometryNode |
| hyperspectral | 18 | 4 | ChemicalMapNode GeographicRegionNode BandStatisticsNode CrossModalMaterialRef |
| image | 8 | 1 | Quality |
| kinematics | 20 | 3 | JointMomentNode COMTrajectoryNode MechanismJointNode |
| math | 28 | 20 | Parenthesis Fraction Root Subscript Superscript Integral Derivative Limit Sum Product Matrix Vector Determinant Quantifier Connective Relation SetBuilder SetOp Piecewise Undefined |
| network | 9 | 0 |  |
| proteomics | 28 | 6 | ProteinIsoformNode GlycosylationNode UbiquitinationNode AlignmentNode OrthologNode PeptideNode |
| radar | 20 | 5 | RangeDopplerCell SARImagePatch PolarimetricDecompositionNode BeamPattern InterferenceSource |
| sonar | 24 | 5 | SonarTrack SideScanStripe SASImagePatch SubsurfaceFeatureNode GeographicLocation |
| sound | 19 | 3 | BackgroundEventNode TemporalContextNode GeographicLocationNode |
| text | 158 | 146 | MainClause SubordinateClause RelativeClause ComplementClause AdverbialClause ConditionalClause ComparativeClause CoordinateClause ParentheticalClause EllipticalClause QuotedClause Phrase NounPhrase VerbPhrase AdjectivePhrase AdverbPhrase InfinitivePhrase ParticipialPhrase GerundPhrase AbsolutePhrase AppositivePhrase CoordinatePhrase ParentheticalPhrase Predicate Verb AuxiliaryVerb ModalVerb PhrasalVerb Copula PredicateComplement PredicateNominative PredicateAdjective ImpliedSubject ExpletiveSubject IndirectObject ObjectComplement SubjectComplement Complement Noun CommonNoun ProperNoun CollectiveNoun MassNoun CountNoun ConcreteNoun AbstractNoun CompoundNoun Pronoun PersonalPronoun ReflexivePronoun ReciprocalPronoun RelativePronoun DemonstrativePronoun InterrogativePronoun IndefinitePronoun PossessivePronoun Determiner Article Demonstrative PossessiveDeterminer Quantifier Numeral DistributiveDeterminer Modifier AttributiveAdjective PredicativeAdjective ComparativeAdjective SuperlativeAdjective AdverbOfPlace AdverbOfManner AdverbOfDegree AdverbOfFrequency SentenceAdverb Preposition SimplePreposition CompoundPreposition PhrasalPreposition Conjunction CoordinatingConjunction SubordinatingConjunction CorrelativeConjunction RelativePronounClause RelativeModifier AdjectivalModifier AdverbialModifier NominalModifier DeterminerModifier PossessiveModifier NumericModifier QuantifierModifier Apposition Vocative Parenthetical PrepositionalObject ObjectOfPreposition ComplementOfPreposition InfinitiveMarker Infinitive Gerund PresentParticiple PastParticiple ClauseSubject ClausePredicate ClauseObject ClauseComplement ClauseModifier Negation NegativeMarker NegativeDeterminer NegativePronoun QuestionMarker InterrogativeWord TagQuestion WhPhrase Comparison ComparativeMarker SuperlativeMarker EqualityMarker Coordination Coordinator CoordinatedElement AgreementMarker CaseMarker NumberMarker GenderMarker PersonMarker Punctuation Comma Period Colon Semicolon Dash Hyphen Parenthesis Quotation Apostrophe Ellipsis Exclamation QuestionMark Document Token Word Symbol Number Letter Unknown |
| thermal | 19 | 3 | RegionNode EmissivityZoneNode GeographicLocationNode |
| video | 8 | 0 |  |

Total: 603 declared, 244 never built.

## Built since this catalogue was started
- chemistry: Ring, RingSystem, ConjugatedSystem, Scaffold nodes; FusedWith / SpiroWith / BridgedWith / SubstituentOn edges; atoms PartOf their groups, rings and scaffold; ring aromaticity nominated by the rule and judged where contested (charged or hypervalent ring atom). Checked on caffeine, naphthalene, spiro, bridged, aspirin, biphenyl.
- thermal: RegionNode drawn from the region graph with parent edges; supplied records attach.
- eeg: Band nodes, each channel joined to every band with its measured absolute and relative power on the edge (the graph alone answers which channels carry most alpha: O1, Oz, Iz).
- math: the parsed expression tree is nodes and edges (Integral, Sum, Limit, Fraction, Root, Matrix, Quantifier with BindsVariable, Relation, SetOp, SetBuilder, Piecewise ... 20 declared types now constructible); structure parser never refuses, unread fragments kept and judged (call site 167).
- sonar: every echo is a SonarEcho node (583 on the held recordings) in one SonarTrack per channel, PartOf the track and joined in ping order by Precedes; Sv / TS in the echo.
- audio: Beat nodes (downbeat marked) PartOf their music section and ordered by Precedes; number lists (energy curve, histogram) are one record.
- haptic: ForceTorqueSample nodes in time order; electromagnetic: the per-signal measures on the signal node (no duplicate record).
- geospatial: TopologyNode summary and one node per connected group of neighbouring regions (150 + 3 pairs; 21 singletons = the 25 components).
- hyperspectral: BandStatisticsNode per band (200 on Indian Pines); signature nodes carry the whole spectrum.

## Doctrine for this work (operator, 2026-12-15)
Flat -> Tree -> Graph: a list the analysis holds flat becomes a tree where it has structure and a graph node and edge where applicable; a parser keeps what it cannot read and sends it to a judge at that point (rule nominates, yes/no strength-N judge confirms), it never refuses.
## Next, by what the source already states (already measured, so only the node is missing)
eeg Band / Epoch / Connectivity (320 band powers measured); geospatial Topology / Boundary (adjacency measured, 314); hyperspectral BandStatistics (200 bands measured); sonar SideScanStripe / SubsurfaceFeature / Track; radar RangeDopplerCell / BeamPattern; math (20 expression structures: integral, derivative, sum, matrix ...); text (146 grammar structures); dna Motif / Domain; kinematics JointMoment / COMTrajectory; proteomics Peptide / Isoform / glycosylation / ubiquitination; BCI Electrode / BrainRegion / ERP / CSP; audio Beat / Note / Chord / Event; CAD SketchConstraint / DrawingAnnotation / JointGeometry; 3D Curve / SpatialRelationship.

## Also to capture in chemistry (beyond what is built)
stereocentres and double-bond geometry (stated by the input); donors and acceptors per atom; resonance / tautomer candidates (rule nominates, judge confirms); partial charges as edges to the atoms; reaction centres; pharmacophore features; similarity edges (SimilarTo, judged); the 3D conformer of the same molecule as a cross-modal link; spectra (NMR / MS) linked to the atoms they assign.

## Text grammar types (checked 2026-12-15)
The 146 grammar types the catalogue counts as "never built" in text are built dynamically: `json_to_grammar_node` (text/main.rs ~8613) converts the model's `node_type` string to `GrammarNodeType` through serde, and the span-containment check keeps children inside parents. They have no static construction site by design; whether each appears is a property of a real host run's grammar_tree output, to be counted in pass 2. After typed lists for code exports, depth registrations, proteomics alignments and the thermal emissivity map, the catalogue reads 605 declared / 188 never built, of which 146 are text's model-built grammar types.
