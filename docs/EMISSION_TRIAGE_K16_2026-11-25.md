# Emission triage K16 — declared but never emitted (first-pass by NAME; confirm at each call site in K17)

Generated from tools/relationship_audit/emission_baseline.json minus reserved_edge_types.json. Classes: DERIVE (emit in the builder), CROSS (cross-modal/link pass), ANALYSIS (needs a computed product / measurement). **This is a heuristic ordering of work, not a verdict.**

| modality | never emitted | DERIVE | CROSS | ANALYSIS |
|---|---|---|---|---|
| 3D | 19 | 1 | 4 | 14 |
| CAD | 14 | 0 | 0 | 14 |
| IMU | 4 | 0 | 0 | 4 |
| biology | 24 | 0 | 0 | 24 |
| chemistry | 10 | 3 | 1 | 6 |
| code | 9 | 0 | 0 | 9 |
| control | 9 | 0 | 1 | 8 |
| depth | 9 | 1 | 0 | 8 |
| dna | 11 | 0 | 1 | 10 |
| electromagnetic | 9 | 1 | 0 | 8 |
| geospatial | 16 | 7 | 1 | 8 |
| haptic | 8 | 0 | 0 | 8 |
| hyperspectral | 8 | 3 | 0 | 5 |
| image | 6 | 1 | 1 | 4 |
| kinematics | 13 | 1 | 1 | 11 |
| math | 12 | 0 | 0 | 12 |
| network | 15 | 1 | 0 | 14 |
| proteomics | 16 | 0 | 1 | 15 |
| radar | 21 | 0 | 1 | 20 |
| sonar | 12 | 0 | 2 | 10 |
| sound | 8 | 0 | 0 | 8 |
| thermal | 10 | 4 | 1 | 5 |
| video | 7 | 0 | 2 | 5 |
| **total** | **270** | **23** | **17** | **230** |

## 3D — 19 types

- **DERIVE** (1): VertexGroupWeights
- **CROSS** (4): TextureUses, ExportsToMJCF, SoundDescribes, MaterialFrom126
- **ANALYSIS** (14): BoundTo, ShapeKeyAffects, DrivenBy, Animates, Drives, KeyframeAt, NLABlends, ModifiesAnimation, CollidesWith, CachedAs, HasModifier, ShaderConnectsTo, UVLayerOf, SimilarTo

## CAD — 14 types

- **ANALYSIS** (14): ParametricDrivesFeature, FeatureCreatesBody, FeatureCreatesFace, FeatureConsumesBody, BoundsFace, ConnectsVertex, ConstrainsComponent, ToleranceChain, GDTAppliesTo, DatumOf, RequiresMaterial, ConstraintLimitsDeformation, ToleranceAffectsAssemblyFit, MatesWidth

## IMU — 4 types

- **ANALYSIS** (4): AcceleratesAlong, RotatesAbout, ExperiencesForce, SensorMeasures

## biology — 24 types

- **ANALYSIS** (24): CatalyzedBy, UpstreamOf, DownstreamOf, SubstrateOf, ProductOf, BoundTo, Transcribes, ExpressedIn, DrivesProcess, InhibitsProcess, OccursIn, Differentiates, CommunicatesWith, LigandReceptorOf, LocatedIn, AssociatedWith, PathologyOf, RegulatesOrgan, CorrelatesWith, CausesDisease, PhenotypeOf, DrugTargetedBy, PolllinatesOrDispurses, InhabitedBy

## chemistry — 10 types

- **DERIVE** (3): PartOf, PrecedesIn, FollowsIn
- **CROSS** (1): DescribedBy
- **ANALYSIS** (6): ReactsWith, Produces, CatalyzedBy, SimilarTo, IsomerOf, ImplementedBy

## code — 9 types

- **ANALYSIS** (9): Exports, DependsOn, References, TypeOf, RelatesTo, SimilarTo, AlternativeTo, Refactors, Tests

## control — 9 types

- **CROSS** (1): CascadeOuter
- **ANALYSIS** (8): Stabilizes, OutputsTrajectory, FeedforwardTo, MeasuredBy, NoisyFrom, OutputToZero, SetPointFor, GainScheduledBy

## depth — 9 types

- **DERIVE** (1): AdjacentCluster
- **ANALYSIS** (8): DistanceTo, SurfaceGeometryOf, FillsVolume, AbovePlane, BelowPlane, ReconstructedFrom, ScanCoverage, NormalField

## dna — 11 types

- **CROSS** (1): DescribedBy
- **ANALYSIS** (10): TranscribesTo, TranslatesTo, RegulatedBy, Regulates, UpstreamOf, DownstreamOf, SplicedTo, HomologousTo, SimilarTo, ImplementedBy

## electromagnetic — 9 types

- **DERIVE** (1): FrequencyAdjacentTo
- **ANALYSIS** (8): ObstructedBy, ReflectsFrom, DiffractsAround, TDOALocalizes, AntennaPatternOf, TemporallyCorrelatedWith, SameEmitterAs, PropagationModelOf

## geospatial — 16 types

- **DERIVE** (7): Borders, Overlaps, Intersects, Adjacent, NeighborOf, Within, Encloses
- **CROSS** (1): GeocodedFrom
- **ANALYSIS** (8): LocatedAt, ConnectsTo, ServedBy, ChangedTo, DerivedFromTerrain, OnRoute, HasElevationProfile, NearTo

## haptic — 8 types

- **ANALYSIS** (8): FeelsForce, CausesVibration, CharacterizesMaterial, CorrelatesWithNormal, SlidesOn, IdentifiesMaterial, DeformsUnder, ContactLocatedAt

## hyperspectral — 8 types

- **DERIVE** (3): Precedes, PartOf, SpatiallyAdjacentTo
- **ANALYSIS** (5): SimilarSpectralCurve, TemporalChangeFrom, ClassifiedAs, VegetationIndexOf, StressIndicatorOf

## image — 6 types

- **DERIVE** (1): ContainedBy
- **CROSS** (1): DescribedBy
- **ANALYSIS** (4): SimilarTo, Describes, ImplementedBy, Represents

## kinematics — 13 types

- **DERIVE** (1): GaitPhaseContainsEvent
- **CROSS** (1): KinematicallyLinked
- **ANALYSIS** (11): LinkConnects, ParentJoint, ChildJoint, DrivesJoint, GearMatesTo, TransmittedThrough, BioKinematicToMecha, SegmentProximal, SegmentDistal, StepEventOccursIn, GRFAppliesAt

## math — 12 types

- **ANALYSIS** (12): Derives, Requires, Implies, References, BindsVariable, UsesVariable, Generalizes, Specializes, Contradicts, SimilarTo, ImplementedBy, RepresentedBy

## network — 15 types

- **DERIVE** (1): AuthenticatedBy
- **ANALYSIS** (14): TopologicallyConnected, RoutedThrough, ConnectedViaSwitch, ConnectedViaRouter, LoadBalancedBy, InVLAN, AdvertisesPrefix, ResolvedBy, ForwardedBy, TunneledThrough, EncapsulatedIn, MirroredBy, BlockedBy, NAT_ted_To

## proteomics — 16 types

- **CROSS** (1): DisulfideBridged
- **ANALYSIS** (15): HasMotif, HasSecondaryStructure, CleavedAt, HasSignalPeptide, Catalyzes, Inhibits, ColocalizesWithProtein, BindsLigand, InhibitedBy, ActivatedBy, SubstrateOf, CoexpressedWith, OrthologTo, ParalogTo, DerivedFromGene

## radar — 21 types

- **CROSS** (1): FormsImageOf
- **ANALYSIS** (20): DetectedAtRange, InterferesWith, DerivedFromPulse, LocatedAt, AssociatedWeather, Performs, Implies, Contradicts, Elaborates, Summarizes, Supports, CausedBy, Enables, Prevents, FunctionalRole, InstanceOf, DerivedFrom, VersionOf, RefinesTo, ForkedFrom

## sonar — 12 types

- **CROSS** (2): FormsImageOf, GeoreferencedAt
- **ANALYSIS** (10): DetectedAtRange, ReconstructsTo, PenetratesTo, SpeciesSignature, MovingWithVelocity, BeamformedFrom, ShadowedBy, PropagatesThrough, ScatteredBy, RefractedBy

## sound — 8 types

- **ANALYSIS** (8): ReconstructsTo, DerivedFromRawWaveform, ExpressesState, SameIndividualAs, PropagatesVia, MaskingOf, AmplitudeModulatedBy, HarmonicOf

## thermal — 10 types

- **DERIVE** (4): AdjacentColdRegion, GradientBetween, IsothermEncloses, TemporallyPrecedes
- **CROSS** (1): ThermalBridgeTo
- **ANALYSIS** (5): AffectsBiologicalProcess, CausesExpansion, CausesContraction, HeatFluxThrough, EvolutionOf

## video — 7 types

- **CROSS** (2): SynchronizedWith, DescribedBy
- **ANALYSIS** (5): AppearsIn, SimilarTo, TransitionsTo, ContinuesFrom, TranscribedAs

