# Emission triage K16 — declared but never emitted (first-pass by NAME; confirm at each call site in K17)

Generated from tools/relationship_audit/emission_baseline.json minus reserved_edge_types.json. Classes: DERIVE (emit in the builder), CROSS (cross-modal/link pass), ANALYSIS (needs a computed product / measurement). **This is a heuristic ordering of work, not a verdict.**

| modality | never emitted | DERIVE | CROSS | ANALYSIS |
|---|---|---|---|---|
| 3D | 12 | 0 | 0 | 12 |
| CAD | 9 | 0 | 0 | 9 |
| IMU | 4 | 0 | 0 | 4 |
| biology | 20 | 0 | 0 | 20 |
| chemistry | 3 | 0 | 0 | 3 |
| code | 7 | 0 | 0 | 7 |
| control | 7 | 0 | 0 | 7 |
| depth | 6 | 0 | 0 | 6 |
| dna | 7 | 0 | 0 | 7 |
| electromagnetic | 7 | 0 | 0 | 7 |
| geospatial | 7 | 0 | 0 | 7 |
| haptic | 7 | 0 | 0 | 7 |
| hyperspectral | 3 | 0 | 0 | 3 |
| image | 4 | 0 | 0 | 4 |
| kinematics | 5 | 0 | 0 | 5 |
| math | 10 | 0 | 0 | 10 |
| network | 11 | 0 | 0 | 11 |
| proteomics | 8 | 0 | 0 | 8 |
| radar | 19 | 0 | 0 | 19 |
| sonar | 10 | 0 | 0 | 10 |
| sound | 8 | 0 | 0 | 8 |
| thermal | 6 | 0 | 1 | 5 |
| video | 5 | 0 | 0 | 5 |
| **total** | **185** | **0** | **1** | **184** |

## 3D — 12 types

- **ANALYSIS** (12): BoundTo, DrivenBy, Animates, Drives, KeyframeAt, NLABlends, ModifiesAnimation, CollidesWith, CachedAs, ShaderConnectsTo, UVLayerOf, SimilarTo

## CAD — 9 types

- **ANALYSIS** (9): ParametricDrivesFeature, ConstrainsComponent, ToleranceChain, GDTAppliesTo, DatumOf, RequiresMaterial, ConstraintLimitsDeformation, ToleranceAffectsAssemblyFit, MatesWidth

## IMU — 4 types

- **ANALYSIS** (4): AcceleratesAlong, RotatesAbout, ExperiencesForce, SensorMeasures

## biology — 20 types

- **ANALYSIS** (20): CatalyzedBy, UpstreamOf, DownstreamOf, SubstrateOf, ProductOf, BoundTo, Transcribes, ExpressedIn, DrivesProcess, InhibitsProcess, OccursIn, Differentiates, CommunicatesWith, LigandReceptorOf, LocatedIn, PathologyOf, RegulatesOrgan, CorrelatesWith, CausesDisease, PhenotypeOf

## chemistry — 3 types

- **ANALYSIS** (3): SimilarTo, IsomerOf, ImplementedBy

## code — 7 types

- **ANALYSIS** (7): DependsOn, References, RelatesTo, SimilarTo, AlternativeTo, Refactors, Tests

## control — 7 types

- **ANALYSIS** (7): Stabilizes, OutputsTrajectory, FeedforwardTo, NoisyFrom, OutputToZero, SetPointFor, GainScheduledBy

## depth — 6 types

- **ANALYSIS** (6): DistanceTo, SurfaceGeometryOf, FillsVolume, ReconstructedFrom, ScanCoverage, NormalField

## dna — 7 types

- **ANALYSIS** (7): TranscribesTo, TranslatesTo, RegulatedBy, Regulates, HomologousTo, SimilarTo, ImplementedBy

## electromagnetic — 7 types

- **ANALYSIS** (7): ObstructedBy, ReflectsFrom, DiffractsAround, TDOALocalizes, AntennaPatternOf, TemporallyCorrelatedWith, PropagationModelOf

## geospatial — 7 types

- **ANALYSIS** (7): LocatedAt, ConnectsTo, ServedBy, ChangedTo, DerivedFromTerrain, OnRoute, NearTo

## haptic — 7 types

- **ANALYSIS** (7): CausesVibration, CharacterizesMaterial, CorrelatesWithNormal, SlidesOn, IdentifiesMaterial, DeformsUnder, ContactLocatedAt

## hyperspectral — 3 types

- **ANALYSIS** (3): SimilarSpectralCurve, TemporalChangeFrom, ClassifiedAs

## image — 4 types

- **ANALYSIS** (4): SimilarTo, Describes, ImplementedBy, Represents

## kinematics — 5 types

- **ANALYSIS** (5): DrivesJoint, GearMatesTo, TransmittedThrough, BioKinematicToMecha, GRFAppliesAt

## math — 10 types

- **ANALYSIS** (10): Derives, Requires, Implies, References, Generalizes, Specializes, Contradicts, SimilarTo, ImplementedBy, RepresentedBy

## network — 11 types

- **ANALYSIS** (11): RoutedThrough, ConnectedViaSwitch, LoadBalancedBy, AdvertisesPrefix, ResolvedBy, ForwardedBy, TunneledThrough, EncapsulatedIn, MirroredBy, BlockedBy, NAT_ted_To

## proteomics — 8 types

- **ANALYSIS** (8): Catalyzes, Inhibits, ColocalizesWithProtein, InhibitedBy, ActivatedBy, SubstrateOf, CoexpressedWith, DerivedFromGene

## radar — 19 types

- **ANALYSIS** (19): DetectedAtRange, InterferesWith, DerivedFromPulse, LocatedAt, Performs, Implies, Contradicts, Elaborates, Summarizes, Supports, CausedBy, Enables, Prevents, FunctionalRole, InstanceOf, DerivedFrom, VersionOf, RefinesTo, ForkedFrom

## sonar — 10 types

- **ANALYSIS** (10): DetectedAtRange, ReconstructsTo, PenetratesTo, SpeciesSignature, MovingWithVelocity, BeamformedFrom, ShadowedBy, PropagatesThrough, ScatteredBy, RefractedBy

## sound — 8 types

- **ANALYSIS** (8): ReconstructsTo, DerivedFromRawWaveform, ExpressesState, SameIndividualAs, PropagatesVia, MaskingOf, AmplitudeModulatedBy, HarmonicOf

## thermal — 6 types

- **CROSS** (1): ThermalBridgeTo
- **ANALYSIS** (5): AffectsBiologicalProcess, CausesExpansion, CausesContraction, HeatFluxThrough, EvolutionOf

## video — 5 types

- **ANALYSIS** (5): AppearsIn, SimilarTo, TransitionsTo, ContinuesFrom, TranscribedAs

