# Per-type decision table for ALL 177 per-modality relationship gaps (2026-12-01, CC; captured, nothing built)

Companion to `MODALITY_RELATIONSHIP_GAPS_ALL_2026-12-01.md`. Each row is a PROPOSAL (a decision to confirm before building): **DERIVE** = measured / extracted structure holds it (build deterministically, state the source on the edge); **JUDGE** = a static nominates, a strength-N yes/no with evidence decides (shared `judge.rs`, windows from `windows_for` / `window_batch`); **XMOD** = written by a cross-modal pass (crosslink / speech_links / pairing, exact handles); **RESERVE** = add to `reserved_edge_types.json` WITH the reason (the data is not in the analysis). No type may stay silently declared-only.

Totals: DERIVE 106, JUDGE 42, RESERVE 20, XMOD 9 = 177

| modality | type | class | reach | decision | source / approach |
|---|---|---|---|---|---|
| 3D | `BoundTo` | domain | model-string only | **DERIVE** | skin weights / vertex-group → bone from the rig the reader exposes (FBX / glTF skins); else RESERVE: needs a rig |
| 3D | `DrivenBy` | domain | model-string only | **DERIVE** | driver / constraint targets where the reader exposes them |
| 3D | `Animates` | domain | model-string only | **DERIVE** | animation clip → target object from its channel targets |
| 3D | `Drives` | domain | model-string only | **DERIVE** | the inverse of DrivenBy, written with it |
| 3D | `KeyframeAt` | domain | model-string only | **DERIVE** | keyframe time on a channel (reader data) |
| 3D | `NLABlends` | domain | model-string only | **RESERVE** | needs NLA strips; no reader exposes them |
| 3D | `ModifiesAnimation` | domain | no code path | **RESERVE** | needs F-curve modifiers; not exposed by the readers |
| 3D | `CollidesWith` | domain | model-string only | **DERIVE** | bounding-box overlap measured (spatial.rs) NOMINATES; a yes/no judges real contact vs spatial overlap |
| 3D | `CachedAs` | domain | model-string only | **DERIVE** | cache file reference on the object (reader data) |
| 3D | `ShaderConnectsTo` | domain | model-string only | **DERIVE** | material node-graph links (reader data) |
| 3D | `UVLayerOf` | domain | no code path | **DERIVE** | UV set → mesh from the reader |
| 3D | `SimilarTo` | judged | model-string only | **JUDGE** | shape-descriptor neighbours nominate; yes/no judges |
| CAD | `ParametricDrivesFeature` | domain | model-string only | **DERIVE** | parameter → feature from the feature tree (kicad / step / FCStd parametrics) |
| CAD | `ConstrainsComponent` | domain | no code path | **DERIVE** | assembly mates → component pairs (STEP assembly / FCStd constraints) |
| CAD | `ToleranceChain` | domain | model-string only | **DERIVE** | ordered tolerance stack from GD&T + mates; needs the GD&T entities |
| CAD | `GDTAppliesTo` | domain | model-string only | **DERIVE** | GD&T annotation → its face / feature (STEP AP242 PMI) |
| CAD | `DatumOf` | domain | no code path | **DERIVE** | datum feature → the feature it references |
| CAD | `RequiresMaterial` | domain | no code path | **DERIVE** | feature → material assignment where the file states it; else RESERVE |
| CAD | `ConstraintLimitsDeformation` | domain | model-string only | **JUDGE** | a constraint and a deformation nominate; judged (engineering judgement) |
| CAD | `ToleranceAffectsAssemblyFit` | domain | model-string only | **JUDGE** | tolerance chain + mate nominate; judged |
| CAD | `MatesWidth` | domain | model-string only | **DERIVE** | mate distance / width measured from the two faces |
| IMU | `ExperiencesForce` | domain | model-string only | **DERIVE** | accelerometer window magnitude above gravity → the sensor node (measured) |
| biology | `CatalyzedBy` | domain | model-string only | **DERIVE** | reaction → enzyme from the pathway database rows (KEGG / Reactome) |
| biology | `UpstreamOf` | domain | model-string only | **DERIVE** | pathway order from the reaction graph (topological) |
| biology | `DownstreamOf` | domain | model-string only | **DERIVE** | the inverse of UpstreamOf |
| biology | `SubstrateOf` | domain | model-string only | **DERIVE** | compound → reaction from the pathway rows |
| biology | `ProductOf` | domain | model-string only | **DERIVE** | compound ← reaction from the pathway rows |
| biology | `BoundTo` | domain | model-string only | **DERIVE** | ligand / receptor binding rows; else RESERVE |
| biology | `Transcribes` | domain | model-string only | **DERIVE** | gene → transcript from the annotation |
| biology | `ExpressedIn` | domain | model-string only | **DERIVE** | gene → tissue / cell type from the expression matrix (measured level above a stated threshold nominates; judged) |
| biology | `DrivesProcess` | domain | model-string only | **JUDGE** | pathway → biological process: judged |
| biology | `InhibitsProcess` | domain | model-string only | **JUDGE** | judged |
| biology | `OccursIn` | domain | model-string only | **DERIVE** | process → compartment from the annotation |
| biology | `Differentiates` | domain | model-string only | **JUDGE** | cell-type lineage: judged from the cluster markers |
| biology | `CommunicatesWith` | domain | model-string only | **DERIVE** | ligand-receptor pair expressed in two cell types (database rows + expression) nominates; judged |
| biology | `LigandReceptorOf` | domain | model-string only | **DERIVE** | ligand-receptor database rows |
| biology | `LocatedIn` | domain | model-string only | **DERIVE** | annotation compartment / organ |
| biology | `PathologyOf` | domain | model-string only | **JUDGE** | judged |
| biology | `RegulatesOrgan` | domain | model-string only | **JUDGE** | judged |
| biology | `CorrelatesWith` | domain | model-string only | **DERIVE** | expression correlation measured (r on the edge); judged for biological meaning |
| biology | `CausesDisease` | domain | model-string only | **JUDGE** | judged (causal claim) with evidence |
| biology | `PhenotypeOf` | domain | model-string only | **DERIVE** | gene → phenotype from the annotation database rows |
| chemistry | `SimilarTo` | judged | no code path | **JUDGE** | fingerprint similarity (SimilarityNeighbours) nominates; yes/no judges |
| chemistry | `ImplementedBy` | cross-modal pass | no code path | **XMOD** | text / code that implements the molecule model: crosslink pass |
| code | `DependsOn` | judged | no code path | **DERIVE** | package / module dependency from the manifest + imports (spec §26 PackageUsageAnalysis) |
| code | `References` | judged | no code path | **DERIVE** | identifier → definition across files (the structural call layer); same-file today |
| code | `RelatesTo` | judged | no code path | **JUDGE** | generic: judged only where no typed relation fits |
| code | `SimilarTo` | judged | no code path | **JUDGE** | embedding / AST-shape neighbours nominate; judged |
| code | `AlternativeTo` | judged | no code path | **JUDGE** | judged |
| code | `Refactors` | judged | no code path | **JUDGE** | diff + names nominate; judged |
| code | `Tests` | judged | no code path | **DERIVE** | test function → the function it calls (call layer + test markers) |
| control | `Stabilizes` | domain | model-string only | **DERIVE** | controller → plant where a stable closed loop is MEASURED (pole locations); else judged |
| control | `OutputsTrajectory` | domain | model-string only | **DERIVE** | block → signal it outputs |
| control | `FeedforwardTo` | domain | model-string only | **DERIVE** | feedforward block → summing junction (diagram links) |
| control | `NoisyFrom` | domain | model-string only | **DERIVE** | noise source block → signal |
| control | `OutputToZero` | domain | no code path | **RESERVE** | needs a regulation target; not in the model files |
| control | `SetPointFor` | domain | model-string only | **DERIVE** | reference input → controller (diagram links) |
| control | `GainScheduledBy` | domain | no code path | **RESERVE** | needs the scheduling variable; not exposed |
| depth | `DistanceTo` | domain | model-string only | **DERIVE** | nearest-neighbour distance between clusters (measured) |
| depth | `SurfaceGeometryOf` | domain | model-string only | **DERIVE** | plane / mesh → the cluster it was fitted to |
| depth | `FillsVolume` | domain | model-string only | **DERIVE** | voxel occupancy of a cluster (measured) |
| depth | `RegisteredTo` | domain | model-string only | **DERIVE** | ICP result between two scans (the registration transform is measured) |
| depth | `ReconstructedFrom` | domain | model-string only | **DERIVE** | mesh → its source points |
| depth | `ScanCoverage` | domain | no code path | **RESERVE** | needs sensor poses |
| depth | `NormalField` | domain | no code path | **RESERVE** | needs per-point normals stored on the graph |
| dna | `TranscribesTo` | domain | no code path | **DERIVE** | gene → RNA from the annotation (GFF) |
| dna | `RegulatedBy` | domain | no code path | **JUDGE** | motif / promoter nominates; judged |
| dna | `Regulates` | domain | no code path | **JUDGE** | inverse, with it |
| dna | `HomologousTo` | domain | no code path | **DERIVE** | alignment score measured nominates; judged against a stated identity / coverage rule |
| dna | `SimilarTo` | judged | no code path | **JUDGE** | k-mer similarity nominates; judged |
| dna | `ImplementedBy` | cross-modal pass | no code path | **XMOD** | text describing the sequence: crosslink pass |
| electromagnetic | `ObstructedBy` | domain | model-string only | **DERIVE** | line-of-sight blocked by a geometry object (measured) |
| electromagnetic | `ReflectsFrom` | domain | model-string only | **DERIVE** | specular path via a surface (measured geometry) nominates; judged |
| electromagnetic | `DiffractsAround` | domain | no code path | **RESERVE** | needs edge geometry + frequency model |
| electromagnetic | `TDOALocalizes` | domain | no code path | **RESERVE** | needs ≥ 3 synchronised receivers |
| electromagnetic | `AntennaPatternOf` | domain | model-string only | **DERIVE** | pattern file → antenna node |
| electromagnetic | `TemporallyCorrelatedWith` | domain | model-string only | **DERIVE** | cross-correlation of two signal envelopes (measured) |
| electromagnetic | `PropagationModelOf` | domain | model-string only | **DERIVE** | model parameters → link |
| geospatial | `LocatedAt` | domain | model-string only | **DERIVE** | feature → geocoded point |
| geospatial | `ServedBy` | domain | model-string only | **DERIVE** | POI inside a service area (point-in-polygon, measured) |
| geospatial | `ChangedTo` | domain | no code path | **RESERVE** | needs two dated versions of a feature |
| geospatial | `DerivedFromTerrain` | domain | no code path | **RESERVE** | needs the DEM the feature was derived from |
| geospatial | `OnRoute` | domain | model-string only | **DERIVE** | point within tolerance of a route line (measured) |
| haptic | `CausesVibration` | domain | model-string only | **DERIVE** | contact event → vibration burst in the same window (timing measured); judged for causation |
| haptic | `CharacterizesMaterial` | domain | model-string only | **DERIVE** | texture descriptor → material class (the E10 reference-material site) |
| haptic | `CorrelatesWithNormal` | domain | model-string only | **DERIVE** | force-vs-normal correlation measured |
| haptic | `SlidesOn` | domain | model-string only | **DERIVE** | tangential motion with sustained contact (measured) |
| haptic | `IdentifiesMaterial` | domain | model-string only | **DERIVE** | result of the reference-material judgement |
| haptic | `DeformsUnder` | domain | model-string only | **DERIVE** | compliance measured from force-displacement |
| haptic | `ContactLocatedAt` | domain | model-string only | **DERIVE** | contact centre of pressure → taxel position (measured) |
| hyperspectral | `SimilarSpectralCurve` | domain | model-string only | **DERIVE** | spectral angle between two signatures (measured) |
| hyperspectral | `TemporalChangeFrom` | domain | model-string only | **RESERVE** | needs two dated cubes |
| hyperspectral | `ClassifiedAs` | domain | model-string only | **DERIVE** | the material identification result (library match / judgement) |
| image | `SimilarTo` | judged | no code path | **JUDGE** | perceptual-hash neighbours nominate; judged |
| image | `Describes` | cross-modal pass | no code path | **XMOD** | caption text → image: crosslink |
| image | `ImplementedBy` | cross-modal pass | no code path | **XMOD** | code that renders it: crosslink |
| image | `Represents` | cross-modal pass | no code path | **XMOD** | image ↔ entity: crosslink / judged |
| kinematics | `DrivesJoint` | domain | model-string only | **DERIVE** | actuator → joint (URDF transmission) |
| kinematics | `GearMatesTo` | domain | model-string only | **DERIVE** | gear pair from the model |
| kinematics | `TransmittedThrough` | domain | no code path | **RESERVE** | needs the transmission chain |
| kinematics | `BioKinematicToMecha` | domain | model-string only | **DERIVE** | mapping between a biological and a mechanical chain: judged |
| kinematics | `GRFAppliesAt` | domain | no code path | **RESERVE** | needs ground-reaction-force data |
| math | `Derives` | judged | no code path | **JUDGE** | statement → statement: judged from the proof text |
| math | `Requires` | judged | no code path | **DERIVE** | cited label → earlier statement (the extractor does this for graph-tool documents; the pipeline does not) |
| math | `Implies` | judged | no code path | **JUDGE** | judged |
| math | `References` | judged | no code path | **DERIVE** | cited label |
| math | `Generalizes` | judged | no code path | **JUDGE** | judged |
| math | `Specializes` | judged | no code path | **JUDGE** | judged |
| math | `Contradicts` | judged | no code path | **JUDGE** | judged |
| math | `SimilarTo` | judged | no code path | **JUDGE** | judged |
| math | `ImplementedBy` | cross-modal pass | no code path | **XMOD** | code implementing it: crosslink |
| math | `RepresentedBy` | cross-modal pass | no code path | **XMOD** | expression ↔ rendering: crosslink |
| network | `RoutedThrough` | domain | model-string only | **DERIVE** | path through a router from the routing table / traceroute |
| network | `ConnectedViaSwitch` | domain | model-string only | **DERIVE** | host → switch from the CAM / LLDP table |
| network | `LoadBalancedBy` | domain | model-string only | **DERIVE** | VIP → backends from the config |
| network | `AdvertisesPrefix` | domain | model-string only | **DERIVE** | BGP / OSPF advertisement rows |
| network | `ResolvedBy` | domain | model-string only | **DERIVE** | DNS query → resolver |
| network | `ForwardedBy` | domain | model-string only | **DERIVE** | forwarding rows |
| network | `TunneledThrough` | domain | model-string only | **DERIVE** | tunnel interface config |
| network | `EncapsulatedIn` | domain | no code path | **RESERVE** | needs packet-level data |
| network | `MirroredBy` | domain | no code path | **RESERVE** | needs SPAN config |
| network | `BlockedBy` | domain | model-string only | **DERIVE** | firewall rule match (measured against the rule list) |
| network | `NAT_ted_To` | domain | no code path | **RESERVE** | needs NAT table |
| proteomics | `Catalyzes` | domain | model-string only | **DERIVE** | enzyme → reaction (EC number rows) |
| proteomics | `Inhibits` | domain | model-string only | **DERIVE** | inhibitor → target from interaction rows |
| proteomics | `ColocalizesWithProtein` | domain | no code path | **RESERVE** | needs localisation data |
| proteomics | `InhibitedBy` | domain | model-string only | **DERIVE** | inverse of Inhibits |
| proteomics | `ActivatedBy` | domain | no code path | **DERIVE** | activation rows; else RESERVE |
| proteomics | `SubstrateOf` | domain | no code path | **DERIVE** | substrate rows |
| proteomics | `CoexpressedWith` | domain | model-string only | **DERIVE** | expression correlation measured |
| proteomics | `DerivedFromGene` | domain | no code path | **DERIVE** | protein → gene from the annotation |
| radar | `DetectedAtRange` | domain | model-string only | **DERIVE** | detection → range bin (measured) |
| radar | `InterferesWith` | domain | model-string only | **DERIVE** | overlapping frequency / time of two detections (measured) |
| radar | `DerivedFromPulse` | domain | model-string only | **DERIVE** | detection → pulse index |
| radar | `LocatedAt` | domain | model-string only | **DERIVE** | detection → position |
| radar | `Performs` | judged | model-string only | **JUDGE** | judged |
| radar | `Implies` | judged | model-string only | **JUDGE** | judged |
| radar | `Contradicts` | judged | no code path | **JUDGE** | judged |
| radar | `Elaborates` | judged | no code path | **JUDGE** | judged |
| radar | `Summarizes` | judged | no code path | **JUDGE** | judged |
| radar | `Supports` | judged | no code path | **JUDGE** | judged |
| radar | `CausedBy` | judged | model-string only | **JUDGE** | judged |
| radar | `Enables` | judged | model-string only | **JUDGE** | judged |
| radar | `Prevents` | judged | model-string only | **JUDGE** | judged |
| radar | `FunctionalRole` | domain | model-string only | **JUDGE** | judged |
| radar | `InstanceOf` | domain | model-string only | **JUDGE** | judged |
| radar | `DerivedFrom` | domain | model-string only | **DERIVE** | provenance between derived products |
| radar | `VersionOf` | domain | model-string only | **DERIVE** | version lineage |
| radar | `RefinesTo` | domain | model-string only | **DERIVE** | refinement lineage |
| radar | `ForkedFrom` | domain | no code path | **RESERVE** | no fork concept in a radar capture |
| sonar | `DetectedAtRange` | domain | model-string only | **DERIVE** | range bin (measured) |
| sonar | `ReconstructsTo` | domain | model-string only | **DERIVE** | ping → reconstructed surface |
| sonar | `PenetratesTo` | domain | model-string only | **DERIVE** | sub-bottom layer depth (measured) |
| sonar | `SpeciesSignature` | domain | model-string only | **JUDGE** | target spectrum → species: judged |
| sonar | `MovingWithVelocity` | domain | model-string only | **DERIVE** | Doppler / track velocity (measured) |
| sonar | `BeamformedFrom` | domain | model-string only | **DERIVE** | beam → element set |
| sonar | `ShadowedBy` | domain | model-string only | **DERIVE** | acoustic shadow behind an object (geometry measured) |
| sonar | `PropagatesThrough` | domain | model-string only | **DERIVE** | sound-speed profile segment |
| sonar | `ScatteredBy` | domain | model-string only | **DERIVE** | scatterer → returns |
| sonar | `RefractedBy` | domain | model-string only | **DERIVE** | sound-speed gradient crossing |
| sound | `ReconstructsTo` | domain | model-string only | **DERIVE** | spectral frame → waveform reconstruction |
| sound | `DerivedFromRawWaveform` | domain | model-string only | **DERIVE** | feature → source samples |
| sound | `ExpressesState` | domain | model-string only | **JUDGE** | call → behavioural state: judged |
| sound | `SameIndividualAs` | domain | model-string only | **JUDGE** | the sound-grouping site (E9) — emit its joined groups as edges |
| sound | `PropagatesVia` | domain | model-string only | **DERIVE** | propagation path / environment |
| sound | `MaskingOf` | domain | model-string only | **DERIVE** | spectral masking measured (overlap in time-frequency) |
| sound | `AmplitudeModulatedBy` | domain | no code path | **RESERVE** | needs the modulation analysis |
| sound | `HarmonicOf` | domain | model-string only | **DERIVE** | frequency ratio near an integer (measured) |
| thermal | `AffectsBiologicalProcess` | domain | model-string only | **JUDGE** | judged |
| thermal | `CausesExpansion` | domain | model-string only | **JUDGE** | judged |
| thermal | `CausesContraction` | domain | no code path | **JUDGE** | judged |
| thermal | `ThermalBridgeTo` | domain | model-string only | **DERIVE** | adjacent hot zone across a cold boundary (measured geometry) |
| thermal | `HeatFluxThrough` | domain | model-string only | **DERIVE** | gradient × area from the field (measured) |
| thermal | `EvolutionOf` | domain | model-string only | **RESERVE** | needs a time series of fields |
| video | `AppearsIn` | cross-modal pass | no code path | **XMOD** | entity (image / text) → video shot: crosslink |
| video | `SimilarTo` | judged | no code path | **JUDGE** | frame-descriptor neighbours nominate; judged |
| video | `TranscribedAs` | cross-modal pass | no code path | **XMOD** | speech transcript graph: crosslink / speech_links |

**Every row that says DERIVE also needs:** the edge to carry its source (`derived_from`, the measured value where there is one), an entry in `graph_fanout::classify`, a UI renderer entry (per-modality `graphRenderers`), a test row. **JUDGE** rows additionally: a `judgment_samples.jsonl` kind (automatic via `verdict_record`) and a ZERO_SHOT registry row.
## RESULT OF THE COMPLETION PASS (2026-12-01, EDITED, not compiled)
| Decision class | Count | State |
|---|---|---|
| RESERVE (20) + XMOD (9) + JUDGE (42) | 71 | every one now has an explicit entry with its reason in `assets/pipelines/modalities/reserved_edge_types.json` (`reserved`): discourse types template-inherited by radar; judgement pass-written types (relationship_judgement / graph_link) for modalities without an in-crate model site; zero-shot-path-only types for modalities with sites; cross-modal pass types; missing-data types |
| DERIVE (106) — **derived by RULE** | 7 | `src/graph_derive.rs` + `assets/graph_derivation_rules.json` + `POST /graph/derive`: haptic `CausesVibration` (nominated) / `ContactLocatedAt`, IMU `ExperiencesForce`, sound `HarmonicOf` / `MaskingOf` (nominated), depth `DistanceTo` (nearest), control `SetPointFor` (unambiguous only); 2 unit tests |
| DERIVE — **built in the code builder** | 2 (+ metrics) | code `DependsOn` (external import → package, nominated) and `Tests` (test-named function → what it calls, nominated), plus `fan_in` / `fan_out` / `is_recursive` on function nodes (spec §8 call-graph metrics) |
| DERIVE — **to_emit_next with the exact data needed** | 97 | `reserved_edge_types.json` `to_emit_next` + `to_emit_next_reasons` (per type: "NOT YET BUILT — derivation: …"); the graph builder / reader does not yet carry or expose the data |
Also this pass: sentiment analysis reads the WHOLE text (length-weighted mean of span measurements, no invented defaults); paragraph-to-paragraph `Follows` / `Precedes`; PNG tEXt chunks and EXIF strings no longer cut (20 chunks / 80-200-120 chars); unused chemistry caps removed.


## CORRECTED COUNTS (consistency check, 2026-12-01) — these replace the RESULT table's numbers where they differ
`tools/relationship_audit` over the cleaned `reserved_edge_types.json`: **670 declared = 445 emitted + 121 reserved with a reason + 7 derived by rule + 97 `to_emit_next`**, each never-emitted type in exactly one bucket (0 silent; 102 duplicates and 88 entries the builders now emit were removed from the older `to_emit_next`). Of the 177 gaps of this document: 69 reserved by this pass (2 of the 71 became EMITTED by the code builder: `DependsOn`, `Tests`), 7 derived by rule, 97 in `to_emit_next`, 2 DERIVE rows that older reserve entries already covered, and the rest of the 121 reserved are pre-existing entries (audio / EEG / BCI / geospatial …).
