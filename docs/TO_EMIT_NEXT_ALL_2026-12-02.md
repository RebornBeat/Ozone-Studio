# The 72 `to_emit_next` relationship types (all now have an emitter: see §F): every one, with its verdict (2026-12-02 / 03)

**State:** 35 built, 37 left. Everything built is EDITED: not compiled, not tested, not run.

**Read this about "built".** Most of these edges come from lists in the analysis structures (`routing_entries`, `shader_nodes`, `parametric_relations` …). The graph builder now turns them
into edges, but an edge only appears when a reader, a caller or a model fills that list. Which lists a native reader fills today was **not** checked per list.

Ledger: `assets/pipelines/modalities/reserved_edge_types.json` (671 declared = 506 emitted + 121 reserved + 7 derived + 37 to emit (671: `FlowsTo` added 2026-12-03)).

## A. Built from stated data (29)

| modality | type | from what |
|---|---|---|
| biology | ExpressedIn | cell type `marker_genes` |
| biology | OccursIn | organelle `associated_processes` |
| biology | CommunicatesWith | signalling event sender and receiver cell types |
| biology | LigandReceptorOf | signalling event ligand and receptor |
| biology | LocatedIn | tissue compartment `cell_types` |
| biology | PhenotypeOf | phenotype `associated_genes` |
| biology | Transcribes | transcription factor `target_genes` |
| CAD | ConstrainsComponent | assembly constraint component ids |
| CAD | GDTAppliesTo | GD&T frame `applies_to_face_ids` |
| CAD | ParametricDrivesFeature | parametric relation `lhs_feature_id` |
| 3D | DrivenBy / Drives | shape key `driver_id` (the only driven object the analysis names) |
| 3D | ShaderConnectsTo | shader node `links_from` / `links_to` |
| 3D | CachedAs | fluid and smoke domain `cache_path` |
| control | FeedforwardTo | loop declared `Feedforward` |
| control | Stabilizes | stability analysis with the loop's exact name, found stable |
| control | NoisyFrom | loop `noise_channels` |
| electromagnetic | ReflectsFrom | multipath component `reflection_surface` |
| geospatial | ServedBy | point of interest inside a coverage polygon (measured) |
| haptic | IdentifiesMaterial | reference-material judgement that said yes |
| haptic | CharacterizesMaterial | the same, only when there is exactly one texture descriptor |
| hyperspectral | ClassifiedAs | signature `classification_label` |
| kinematics | GearMatesTo | joint of type Gear |
| math | References | citation of a statement labelled later in the text |
| network | AdvertisesPrefix | dynamic-protocol routing entry with an origin router |
| network | ForwardedBy | flow path `hops` |
| network | LoadBalancedBy | service whose host holds a balancer virtual IP |
| radar | DerivedFromPulse | range profile `pulse_index` |
| sonar | PenetratesTo | sub-bottom layers |

## B. Built 2026-12-03: judged call sites (6)

A measurement only nominates; an edge is written only on a strength-N yes, with the verdict record on it. They run when `CreateGraph` carries `judge: true` (the host sets it;
`OZONE_JUDGE_INJECT=0` stops that).

| modality | type | what nominates |
|---|---|---|
| 3D | CollidesWith | the axis-aligned boxes of two rigid-body objects overlap (rotation ignored) |
| geospatial | OnRoute | each point of interest's nearest route (no distance cut-off) |
| geospatial | LocatedAt | a location's name equals a geocoded query |
| hyperspectral | SimilarSpectralCurve | each signature's nearest other signature by spectral angle, same wavelengths |
| proteomics | CoexpressedWith | each protein's strongest positive Pearson correlate over at least 3 shared samples |
| radar | InterferesWith | a target lies inside a clutter region's range and azimuth (clutter regions are now graphed) |

Open on these: nominating only the nearest or strongest partner means other true pairs are never asked about; no run against a real model yet.

## C. Left: the analysis does not state the link (37)

An extractor or reader has to carry the missing field first. Nothing is guessed meanwhile.

| modality | type | what is missing |
|---|---|---|
| 3D | KeyframeAt | f-curves list keyframe ids; the analysis has no keyframes with times |
| 3D | UVLayerOf | meshes carry only a UV layer count, no UV sets |
| CAD | ToleranceChain | no stack order |
| CAD | DatumOf | datum references are letters; no face is named as the datum |
| CAD | RequiresMaterial | material is assigned to parts (`MadeOf`); no feature-level requirement |
| CAD | MatesWidth | no width-mate constraint type |
| biology | CorrelatesWith | physiological states carry no paired series to correlate |
| control | OutputsTrajectory | simulation results name no plant or block |
| depth | SurfaceGeometryOf | surface patches name no object |
| depth | FillsVolume | no volume entity for a cluster to fill |
| depth | ReconstructedFrom | meshes name no source cluster or points |
| depth | RegisteredTo | no pairwise registration result between two scans |
| dna | HomologousTo | the DNA analysis carries no alignments |
| electromagnetic | ObstructedBy | paths have only a yes/no obstruction flag; no obstacle |
| electromagnetic | AntennaPatternOf | patterns name no emitter or antenna |
| electromagnetic | TemporallyCorrelatedWith | detected signals carry no envelope series |
| electromagnetic | PropagationModelOf | models name no path or link |
| haptic | CorrelatesWithNormal | shear vectors carry the numbers, but no node states what the correlation is between |
| haptic | SlidesOn | slip events name no surface or contact |
| haptic | DeformsUnder | deformation maps name no contact |
| kinematics | BioKinematicToMecha | no stated mapping between a biological and a mechanical chain |
| radar | DetectedAtRange | no range-bin entity |
| radar | DerivedFrom, VersionOf, RefinesTo (3) | no lineage field between products |
| sonar | DetectedAtRange | no range-bin entity |
| sonar | ReconstructsTo | no reconstructed surface naming its pings |
| sonar | MovingWithVelocity | the velocity is a number on the target; no second endpoint is defined |
| sonar | BeamformedFrom | no beam or element data |
| sonar | ShadowedBy | no shadow geometry |
| sonar | PropagatesThrough | the sound-speed profile has no segment tied to a path |
| sonar | ScatteredBy | clutter echoes name no scatterer |
| sonar | RefractedBy | no layer is named as refracting |
| sound | ReconstructsTo | no waveform node |
| sound | DerivedFromRawWaveform | no waveform node |
| thermal | ThermalBridgeTo | zones carry one representative pixel; adjacency is not stated or measurable from it |
| thermal | HeatFluxThrough | the flux map has no boundary entity |

## D. Open work that follows from this
1. Run section B against a real model; decide whether nominating one partner per subject is enough.
2. Check, list by list, which of section A's inputs a native reader fills today; where none does, the reader is the next piece of work.
3. Section C: each row is an extractor or reader change.
4. UI: the math renderer knows `References`; other modalities use the generic renderer.

## E. Which built types can appear today (checked 2026-12-03 by text search, not by running)
For most of the lists behind sections A and B, **no code inside the modality pipeline constructs the list**. The edge appears only when whoever calls `CreateGraph` supplies it.

| modality | lists with no native producer found | lists a pipeline does construct |
|---|---|---|
| biology | cell_signaling_events, organelles, tissue_compartments, organism_phenotypes' genes, transcription_factors, organelle processes | cell type marker_genes (one site) |
| CAD | assembly_constraints, gdt_frames | parametric_relations (built 2026-12-03: FreeCAD `.FCStd` expression engine) |
| 3D | drivers, shape_keys, shader_nodes, fluid_domains, smoke_domains, rigid_body_id | |
| control | feedback_loops (and their noise_channels) | stability analyses |
| electromagnetic | propagation_paths (reflection_surface) | |
| geospatial | | pois, routes, locations, coverage areas, geocoded places |
| haptic | texture_descriptors | texture judgements |
| hyperspectral | spectral_signatures from image cubes | named signatures from ENVI spectral libraries (built 2026-12-03) |
| kinematics | | joints (URDF, BVH); whether any reader sets a Gear joint was not checked |
| math | | proof steps |
| network | routing_entries, flow_paths, load_balancers (in `CreateGraph`) | `LoadBalancedBy` also from `haproxy.cfg` through `ReadNetworkConfig` (built 2026-12-03) |
| proteomics | expression_data (in `CreateGraph`) | expression_data from MaxQuant `proteinGroups.txt` (built 2026-12-03) |
| radar | targets, clutter_regions, pulse_compressed_profiles | |
| sonar | sub_bottom_layers | |

**So the next piece of work for these is readers:** a native reader (or an existing tool) per list, one at a time, before any of these edges shows up from a linked file.
The search looks for pushes, assignments and struct literals; a producer built some other way would be missed.

## F. Second pass 2026-12-03: the 37 of section C are built (section C is kept as the record of what each one was missing)

Ledger now: 671 declared = **543 emitted** + 121 reserved + 7 derived + **0 to emit**. EDITED only.

**Read "built" narrowly.** Each type has a field that states the link and a builder that emits the edge from it. Where the last column says "caller only", no edge appears until a
caller of `CreateGraph` fills the field.

| modality | type | field | who fills it |
|---|---|---|---|
| sonar | ReconstructsTo | `BathymetryData.source_ping_ids` | native (`BuildBathymetry`); the caller still puts that bathymetry in the analysis |
| sonar | DetectedAtRange, MovingWithVelocity, BeamformedFrom, ShadowedBy, ScatteredBy | `stated_links.*` | caller only |
| sonar | PropagatesThrough, RefractedBy | `stated_links.ray_paths` | caller only (needs a ray model) |
| radar | DetectedAtRange, DerivedFrom, VersionOf, RefinesTo | `stated_links.detections` / `lineage` | caller only |
| depth | SurfaceGeometryOf, FillsVolume, ReconstructedFrom, RegisteredTo | `stated_links.*` | caller only |
| electromagnetic | ObstructedBy, AntennaPatternOf, PropagationModelOf | `stated_links.*` | caller only |
| electromagnetic | TemporallyCorrelatedWith (judged) | `stated_links.envelopes` | caller supplies envelopes |
| haptic | SlidesOn, DeformsUnder | `stated_links.*` | caller only |
| haptic | CorrelatesWithNormal (judged) | force profiles on equal timestamps | whatever fills `force_profiles` (not checked) |
| sound | DerivedFromRawWaveform | `analysis.recording` | native file analysis |
| sound | ReconstructsTo | `recording` + vocalizations | recording native; no native vocalization detector |
| thermal | ThermalBridgeTo, HeatFluxThrough | `stated_links.*` | caller only |
| 3D | KeyframeAt | glTF sampler key times | **native** |
| 3D | UVLayerOf | glTF `TEXCOORD_n` | **native** |
| CAD | DatumOf | STEP datum features (`step::pmi`; also fills `gdt_frames`) | **native** (test file hand-written: check against a real AP242 export) |
| CAD | ToleranceChain, RequiresMaterial, MatesWidth | new stated fields | caller only |
| dna | HomologousTo | OrthoXML groups (`ReadOrthoXml`) | **native** |
| control | OutputsTrajectory | `SimulationResult.plant_id` | partly (set when the simulated plant came from a stored plant node) |
| biology | CorrelatesWith | `stated_correlations` | caller only |
| kinematics | BioKinematicToMecha | `bio_mech_mappings` | caller only |

Producers that were also added: 3D `shape_keys` from glTF morph targets; CAD `gdt_frames` from STEP PMI.

Still no producer behind earlier-built types: 3D drivers, shader nodes, rigid bodies, fluid and smoke domains; CAD assembly constraints; biology signalling events, organelles,
compartments, transcription factors, phenotype genes; control feedback loops; whether any reader sets a Gear joint (not checked).

### F.1 Producers added 2026-12-03 (fork C), and why the rest of its crates have none
- depth `FillsVolume`: `Segment` (Euclidean clustering of a PCD / LAS file) counts each cluster's occupied voxels (edge = the caller's distance threshold) and returns an analysis.
- biology `Transcribes`: `ReadRegulatoryNetwork` returns an analysis of each source gene with its targets.
- In both, the edge appears once that analysis is passed to `CreateGraph`; whether a route does that automatically was not checked.
- No honest native source found for: sonar (no echo / target detector), electromagnetic (no co-temporal envelopes), haptic (`Analyze` not implemented), sound (no vocalization detector),
  thermal (a "bridge" between adjacent zones would be a judged claim), control (`Analyze` not implemented, no model reader), CAD mates (no part list), 3D drivers / shader nodes /
  rigid bodies / fluids (no supported format states them), depth surface / mesh / registration links. Judged from the action lists and a partial read, not a full audit.
- Open producer: radar CFAR output → targets and range profiles. Blocked by the struct: `RadarTarget` requires azimuth, elevation and RCS, which the single-channel detector
  does not measure; they would have to become optional first (so would every reader of them). Range profiles alone are possible.

### F.2 2026-12-03 (fork E)
- The radar blocker in F.1 is resolved: unmeasured `RadarTarget` fields are optional and `RangeDopplerCfar` returns an analysis (targets for detections with a range; one range profile per chirp when rate, slope and PRI are given).
- New native producers: `DerivedFromPulse` (those range profiles); `CorrelatesWithNormal` (haptic force/torque CSV profiles). Both need the returned analysis passed to `CreateGraph`.
- Still none: radar `DetectedAtRange` (a detection integrates all chirps), sonar, thermal, sound sources (no readable format or no stated unit / layout).

## G. 2026-12-03 reserved pass
57 formerly reserved types now emit; ledger 671 = 600 emitted + 64 reserved + 7 derived + 0 to emit. The reserved list with reasons: `docs/handoff/06_RESERVED_RELATIONSHIPS.md`.

