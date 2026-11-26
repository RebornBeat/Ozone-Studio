# Emission triage K16 — declared but never emitted (first-pass by NAME; confirm at each call site in K17)

Generated from tools/relationship_audit/emission_baseline.json minus reserved_edge_types.json. Classes: DERIVE (emit in the builder), CROSS (cross-modal/link pass), ANALYSIS (needs a computed product / measurement). **This is a heuristic ordering of work, not a verdict.**

| modality | never emitted | DERIVE | CROSS | ANALYSIS |
|---|---|---|---|---|
| 3D | 15 | 0 | 3 | 12 |
| CAD | 9 | 0 | 0 | 9 |
| IMU | 4 | 0 | 0 | 4 |
| biology | 24 | 0 | 0 | 24 |
| chemistry | 7 | 0 | 1 | 6 |
| code | 9 | 0 | 0 | 9 |
| control | 7 | 0 | 0 | 7 |
| depth | 6 | 0 | 0 | 6 |
| dna | 8 | 0 | 1 | 7 |
| electromagnetic | 7 | 0 | 0 | 7 |
| geospatial | 9 | 0 | 1 | 8 |
| haptic | 7 | 0 | 0 | 7 |
| hyperspectral | 3 | 0 | 0 | 3 |
| image | 5 | 0 | 1 | 4 |
| kinematics | 5 | 0 | 0 | 5 |
| math | 12 | 0 | 0 | 12 |
| network | 11 | 0 | 0 | 11 |
| proteomics | 8 | 0 | 0 | 8 |
| radar | 19 | 0 | 0 | 19 |
| sonar | 12 | 0 | 2 | 10 |
| sound | 8 | 0 | 0 | 8 |
| thermal | 6 | 0 | 1 | 5 |
| video | 7 | 0 | 2 | 5 |
| **total** | **208** | **0** | **12** | **196** |

## 3D — 15 types

- **CROSS** (3): ExportsToMJCF, SoundDescribes, MaterialFrom126
- **ANALYSIS** (12): BoundTo, DrivenBy, Animates, Drives, KeyframeAt, NLABlends, ModifiesAnimation, CollidesWith, CachedAs, ShaderConnectsTo, UVLayerOf, SimilarTo

## CAD — 9 types

- **ANALYSIS** (9): ParametricDrivesFeature, ConstrainsComponent, ToleranceChain, GDTAppliesTo, DatumOf, RequiresMaterial, ConstraintLimitsDeformation, ToleranceAffectsAssemblyFit, MatesWidth

## IMU — 4 types

- **ANALYSIS** (4): AcceleratesAlong, RotatesAbout, ExperiencesForce, SensorMeasures

## biology — 24 types

- **ANALYSIS** (24): CatalyzedBy, UpstreamOf, DownstreamOf, SubstrateOf, ProductOf, BoundTo, Transcribes, ExpressedIn, DrivesProcess, InhibitsProcess, OccursIn, Differentiates, CommunicatesWith, LigandReceptorOf, LocatedIn, AssociatedWith, PathologyOf, RegulatesOrgan, CorrelatesWith, CausesDisease, PhenotypeOf, DrugTargetedBy, PolllinatesOrDispurses, InhabitedBy

## chemistry — 7 types

- **CROSS** (1): DescribedBy
- **ANALYSIS** (6): ReactsWith, Produces, CatalyzedBy, SimilarTo, IsomerOf, ImplementedBy

## code — 9 types

- **ANALYSIS** (9): Exports, DependsOn, References, TypeOf, RelatesTo, SimilarTo, AlternativeTo, Refactors, Tests

## control — 7 types

- **ANALYSIS** (7): Stabilizes, OutputsTrajectory, FeedforwardTo, NoisyFrom, OutputToZero, SetPointFor, GainScheduledBy

## depth — 6 types

- **ANALYSIS** (6): DistanceTo, SurfaceGeometryOf, FillsVolume, ReconstructedFrom, ScanCoverage, NormalField

## dna — 8 types

- **CROSS** (1): DescribedBy
- **ANALYSIS** (7): TranscribesTo, TranslatesTo, RegulatedBy, Regulates, HomologousTo, SimilarTo, ImplementedBy

## electromagnetic — 7 types

- **ANALYSIS** (7): ObstructedBy, ReflectsFrom, DiffractsAround, TDOALocalizes, AntennaPatternOf, TemporallyCorrelatedWith, PropagationModelOf

## geospatial — 9 types

- **CROSS** (1): GeocodedFrom
- **ANALYSIS** (8): LocatedAt, ConnectsTo, ServedBy, ChangedTo, DerivedFromTerrain, OnRoute, HasElevationProfile, NearTo

## haptic — 7 types

- **ANALYSIS** (7): CausesVibration, CharacterizesMaterial, CorrelatesWithNormal, SlidesOn, IdentifiesMaterial, DeformsUnder, ContactLocatedAt

## hyperspectral — 3 types

- **ANALYSIS** (3): SimilarSpectralCurve, TemporalChangeFrom, ClassifiedAs

## image — 5 types

- **CROSS** (1): DescribedBy
- **ANALYSIS** (4): SimilarTo, Describes, ImplementedBy, Represents

## kinematics — 5 types

- **ANALYSIS** (5): DrivesJoint, GearMatesTo, TransmittedThrough, BioKinematicToMecha, GRFAppliesAt

## math — 12 types

- **ANALYSIS** (12): Derives, Requires, Implies, References, BindsVariable, UsesVariable, Generalizes, Specializes, Contradicts, SimilarTo, ImplementedBy, RepresentedBy

## network — 11 types

- **ANALYSIS** (11): RoutedThrough, ConnectedViaSwitch, LoadBalancedBy, AdvertisesPrefix, ResolvedBy, ForwardedBy, TunneledThrough, EncapsulatedIn, MirroredBy, BlockedBy, NAT_ted_To

## proteomics — 8 types

- **ANALYSIS** (8): Catalyzes, Inhibits, ColocalizesWithProtein, InhibitedBy, ActivatedBy, SubstrateOf, CoexpressedWith, DerivedFromGene

## radar — 19 types

- **ANALYSIS** (19): DetectedAtRange, InterferesWith, DerivedFromPulse, LocatedAt, Performs, Implies, Contradicts, Elaborates, Summarizes, Supports, CausedBy, Enables, Prevents, FunctionalRole, InstanceOf, DerivedFrom, VersionOf, RefinesTo, ForkedFrom

## sonar — 12 types

- **CROSS** (2): FormsImageOf, GeoreferencedAt
- **ANALYSIS** (10): DetectedAtRange, ReconstructsTo, PenetratesTo, SpeciesSignature, MovingWithVelocity, BeamformedFrom, ShadowedBy, PropagatesThrough, ScatteredBy, RefractedBy

## sound — 8 types

- **ANALYSIS** (8): ReconstructsTo, DerivedFromRawWaveform, ExpressesState, SameIndividualAs, PropagatesVia, MaskingOf, AmplitudeModulatedBy, HarmonicOf

## thermal — 6 types

- **CROSS** (1): ThermalBridgeTo
- **ANALYSIS** (5): AffectsBiologicalProcess, CausesExpansion, CausesContraction, HeatFluxThrough, EvolutionOf

## video — 7 types

- **CROSS** (2): SynchronizedWith, DescribedBy
- **ANALYSIS** (5): AppearsIn, SimilarTo, TransitionsTo, ContinuesFrom, TranscribedAs

