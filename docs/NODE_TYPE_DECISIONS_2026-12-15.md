# NODE TYPES: the decision for every declared type that had no construction site (2026-12-15)
PURPOSE: nothing declared stays silent. For each of the 39 non-text types the catalogue (tools/calibration/node_type_catalogue.py) counted as never built, this records what was done or why a construction site is not the answer, so a later pass judges it again. Text's 146 grammar types are built at run time from the model's grammar tree (json_to_grammar_node). Supersedes nothing; read by the passes (master prompt 3b) and the register.
RULE: a node exists because a stated or computed value implies it. A time series is NOT one node per sample (the hyperspectral explosion: 3,400 nodes from one spectrum); the series is an attribute of ONE node.
| modality | type | decision |
|---|---|---|
| audio | Event | BUILT 2026-12-15: audio_events is a typed list (one Event node per detected event) |
| depth | PointCloudNode | DUPLICATE of PointClusterNode (every cluster is already a node, built from point_clusters). My typed list made each cluster appear twice: reverted 2026-12-15. Never built, ledgered |
| proteomics | OrthologNode | DUPLICATE: an ortholog is already graphed as an OrthologTo EDGE between the two protein nodes, carrying its sequence identity (proteomics/main.rs, the K17 annotations block). A node per relation would repeat the edge: reverted 2026-12-15, never built, ledgered |
| depth | NormalVectorField | DUPLICATE of NormalFieldNode, which already carries every stated cluster normal (depth/main.rs: stated_links.cluster_normals): never built, ledgered |
| IMU | BodySegmentNode | the body model (segments, joints) exists only as the FuseMultiIMU action input and is not in any graph: no data reaches a graph to build from; to build when the IMU graph holds the body model |
| biology | SignalingEventNode | BUILT 2026-12-15 (edited, to test): one node per signalling event (also an event with no ligand or receptor, which was dropped before), linked to its ligand and receptor gene nodes |
| audio | Note | notes are nested in MelodyAnalysis.notes (a melody can hold hundreds): decide per melody whether a note is a node or an attribute of the melody node; NOT yet decided |
| BCI | CSPComponentNode | DUPLICATE of CspFilterNode (built for every CSP component 2026-12-15): never built, ledgered |
| BCI | ErrorPotentialNode | superseded by ERPComponentNode + the ErrorRelated edge from the tied epoch: never built, ledgered; an ERN / Pe component is named in the component's own name |
| BCI | CrossModalCommandRef | placeholder reference node: replaced by the cross-modal link step (graph_crosslink writes the typed edge between the two graphs): ledgered |
| control | CrossModalRef | same: replaced by the link step |
| hyperspectral | CrossModalMaterialRef | same |
| kinematics | COMTrajectoryNode | a centre-of-mass trajectory is a SERIES: one node carrying the series, not one per COMPoint; construction NOT yet written |
| geospatial | TrajectoryPointNode | a trajectory fix per sample would explode a series: ONE trajectory node carries the points; per-fix nodes only for stated points of interest |
| geospatial | NetworkNodeGeo / NetworkEdgeGeo | GeoGraphNode / GeoGraphEdge are the generic geo graph, not a road network. A road network is COMPUTABLE from the stated routes (LineStrings): a node wherever two routes share a vertex or a route ends, an edge for each stretch of a route between two nodes, its length from the geodesy already in the crate. Algorithm recorded, explicit code NOT yet written (next build, with OSM ways as the real test data) |
| radar | RangeDopplerCell / SARImagePatch / BeamPattern / InterferenceSource | cells of a range-Doppler map are a grid (an attribute of the map node); SAR patch needs an image tile definition; beam pattern and interference need stated antenna / spectrum data the analysis does not hold: NOT built, data absent |
| sonar | SideScanStripe / SASImagePatch / GeographicLocation | stripes and patches need the image tiling; location needs stated navigation: NOT built, data absent unless the file states it |
| sound | TemporalContextNode / GeographicLocationNode | need a stated recording time of day / site coordinates (metadata); geographic_range_note is free text: NOT built until a stated value exists |
| thermal | GeographicLocationNode | BUILT 2026-12-15 (edited, compiling): the stated EXIF GPS (shared exif.rs now reads it) as a zero-area geo_extent; absent when the file states none |
| haptic | SensorGeometryNode | needs the stated sensor description, not contact geometry: NOT built, data absent |
| electromagnetic | FrequencyAllocationNode | a regulatory allocation lookup (a table of band owners), not measured occupancy: needs a vetted source: NOT built |
| IMU | MagneticFieldNode | needs stated magnetometer channels in the analysis: NOT built, data absent |
| CAD | JointGeometryNode | abstracted joint for kinematics: needs the CAD-to-kinematics link (cross-modal): NOT built |
| chemistry | Bond / Property | bonds are EDGES and properties are node attributes: the declared types are duplicates; decide in pass 2 (never deleted: legacy) |
| code | Module | BUILT 2026-12-15 (edited, to test): one Module node per distinct module an import names, reached from the Import node (References); is_external as the extractor states |
| code | Block | an AST block would be one node per `{}` of every function: explodes the graph without a question it answers; decide in pass 2 (the call graph and AST edges already hold control structure): NOT built |
| eeg | ERP | ERP(ERPResult) is the result of the ComputeERP ACTION over epochs around stated event codes: the EEG analysis does not carry it, so create_graph cannot see it. An ERP needs a STATED window (before / after the event) and the event codes: choices a caller states, not defaults. To build: let CreateGraph take the stated epoching and compute the average per event code (the average over epochs is a definition: mean of the aligned segments); NOT built, constraint recorded |
| 3D | Sound | BUILT 2026-12-15 (edited, to test): a Speaker node on its object (before only a generic supplied record) and a Sound node only where the file states the sound path |
| image | Quality | BUILT 2026-12-15 (edited, compiling): the measured brightness, contrast, saturation and sharpness (edge density) as a node, ONLY when pixel statistics were computed; noise level, blur amount, overall score and issues named as not computed (never 0.0) |
| math | Superscript | the structure parser represents powers as its own typed nodes; the older declared type is a duplicate to decide in pass 2 |

## Added 2026-12-15 (later): analysis parts found that never reached the graph
- sound: `tonal_contours` (the whistle contours the tracker measures) were a field of the analysis and never nodes. BUILT (edited, to test): one SoundEventNode per contour (time span, frequency range, duration, frame count) and the nominated relation HarmonicOf between contours (tonal::harmonic_pairs, 4 unit tests of the definition f_k = k f_0). MaskingOf is NOT built: psychoacoustic masking needs a stated level difference and critical-band proximity, and plain time + frequency overlap of the 2,900 events of one recording would write a huge number of trivial edges; to build with the masking definition written into the fundamentals ledger first.

- depth DistanceTo (relation) BUILT 2026-12-15 (edited, to test): from each cluster to its nearest neighbouring cluster, the Euclidean distance of the measured centroids in the cloud's own frame and units, stated on the edge; nearest-neighbour only (all pairs would be n(n-1)/2 edges that mostly say nothing).
