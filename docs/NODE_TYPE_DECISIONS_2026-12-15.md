# NODE TYPES: the decision for every declared type that had no construction site (2026-12-15)
PURPOSE: nothing declared stays silent. For each of the 39 non-text types the catalogue (tools/calibration/node_type_catalogue.py) counted as never built, this records what was done or why a construction site is not the answer, so a later pass judges it again. Text's 146 grammar types are built at run time from the model's grammar tree (json_to_grammar_node). Supersedes nothing; read by the passes (master prompt 3b) and the register.
RULE: a node exists because a stated or computed value implies it. A time series is NOT one node per sample (the hyperspectral explosion: 3,400 nodes from one spectrum); the series is an attribute of ONE node.
| modality | type | decision |
|---|---|---|
| audio | Event | BUILT 2026-12-15: audio_events is a typed list (one Event node per detected event) |
| depth | PointCloudNode | DUPLICATE of PointClusterNode (every cluster is already a node). My typed list made each cluster appear twice: reverted 2026-12-15 AFTER moving the fields only the duplicate carried onto PointClusterNode (see below). Never built, ledgered |
| proteomics | OrthologNode | BUILT for the one case the edge cannot cover (an ortholog whose two proteins are not both graph nodes); otherwise the relation is the OrthologTo edge. Earlier note: DUPLICATE: an ortholog is already graphed as an OrthologTo EDGE between the two protein nodes, carrying its sequence identity (proteomics/main.rs, the K17 annotations block). A node per relation would repeat the edge: reverted 2026-12-15, never built, ledgered |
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
| geospatial | NetworkNodeGeo / NetworkEdgeGeo | GeoGraphNode / GeoGraphEdge are the generic geo graph, not a road network. A road network is COMPUTABLE from the stated routes (LineStrings): a node wherever two routes share a vertex or a route ends, an edge for each stretch of a route between two nodes, its length from the geodesy already in the crate. Algorithm recorded, BUILT 2026-12-15 (edited, to test): geospatial/roadnet.rs (5 definition tests: a T-junction splits the road, a crossing without a shared vertex is not joined, a closed loop is one junction and one stretch, the stretches of a route add up to its whole length, an isolated route has its two ends) wired into create_graph; real-data check still to do with an OSM XML extract |
| radar | RangeDopplerCell / SARImagePatch / BeamPattern / InterferenceSource | cells of a range-Doppler map are a grid (an attribute of the map node); SAR patch needs an image tile definition; beam pattern and interference need stated antenna / spectrum data the analysis does not hold: NOT built, data absent |
| sonar | SideScanStripe / SASImagePatch / GeographicLocation | stripes and patches need the image tiling; location needs stated navigation: NOT built, data absent unless the file states it |
| sound | TemporalContextNode / GeographicLocationNode | need a stated recording time of day / site coordinates (metadata); geographic_range_note is free text: NOT built until a stated value exists |
| thermal | GeographicLocationNode | BUILT 2026-12-15 (edited, compiling): the stated EXIF GPS (shared exif.rs now reads it) as a zero-area geo_extent; absent when the file states none |
| haptic | SensorGeometryNode | needs the stated sensor description, not contact geometry: NOT built, data absent |
| electromagnetic | FrequencyAllocationNode | a regulatory allocation lookup (a table of band owners), not measured occupancy: needs a vetted source: NOT built |
| IMU | MagneticFieldNode | BUILT 2026-12-15 (edited, to test): the mean magnetic field vector (`mag_mean`, the magnetometer observation, absent when the file has no magnetometer) as a typed record; the per-stream means inside stream_analyses are generic records |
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

## Reverts are not drops (operator, 2026-12-15: "don't just revert; ensure nothing is dropped")
Two typed-list edits were reverted as duplicates (depth PointCloudNode, proteomics OrthologNode). Reverting alone would have LOST information, because the existing path did not carry everything the duplicate carried. Checked field by field and fixed on the existing path:
- depth: PointClusterNode kept point_count, centroid, bounding box, class label, area and volume, but NOT mean_intensity, dominant_color, the analysis's own label, the label note, or the five class flags (is_ground, is_vegetation, is_building, is_vehicle, is_person). DepthGraphNode gained an additive `properties` map (serde default, omitted when empty) and the cluster node now carries them (flags as the list of those stated true). EDITED, to test.
- proteomics: the OrthologTo edge kept sequence_identity and orthology_type (and the transfer candidates) but NOT ortholog_id, organism_a, organism_b, oma_group; and an ortholog whose two proteins were not both nodes VANISHED (no else branch). The edge now carries the four fields, and an ortholog that cannot be placed between two protein nodes is kept as an OrthologNode (stated ids, organisms, type, identity, group). EDITED, to test. (OrthologNode is therefore BUILT for that case, not a pure duplicate.)
RULE for every future revert: diff the fields of the structure against what the surviving path carries BEFORE removing the duplicate; a field the surviving path lacks is moved onto it, not discarded.

## CORRECTION (2026-12-15, later): the catalogue overstated "built"
tools/calibration/node_type_catalogue.py counted any `Type::Variant` mention as a construction site, so a type only MATCHED ON (a match arm, `==`, `matches!`) was reported built. It is now construction-aware and reports those types in their own column. Result: 605 declared, **184 never built** (it read 177), the 8 added: audio Word, code Method, electromagnetic InterferenceSourceNode, haptic TorqueProfileNode, hyperspectral SpectralLibraryEntry, video ObjectAppearance, AudioTrack, AudioSegment.
- video AudioTrack + AudioSegment: BUILT 2026-12-15 (edited, to test) together with the finding behind it: the video's whole AudioAnalysis (codec, sample rate, channels, loudness, speech / music / silence segments) reached the graph only as a boolean; now an AudioTrack node with everything stated and an AudioSegment node per segment on its stated time span; a file stating no audio gets `has_audio: false` on the video node and no invented track.
- video ObjectAppearance: needs stated per-object tracks across frames (MOT calibration not done): NOT built.
- audio Word: needs a transcription (model-made, host): NOT built; electromagnetic InterferenceSourceNode, haptic TorqueProfileNode (the unread `peak_torque_nm` is its data: to build from the torque channel), hyperspectral SpectralLibraryEntry (library match of the identified materials), code Method (a method may be a Function node with an `is_method` flag: check for duplication before building): to decide in pass 2.
- audio music facts (tempo, key, mode, time signature and the two measured statistics) -> properties of the audio root node (edited); chemistry ReactionAnalysis (all stated fields incl. is_balanced, balanced_equation, atom_mapping) -> the Reaction node's properties (edited): they were in the analysis and never in the graph.
- Still open from the nested-structure list: control StabilityAnalysis (gain / phase crossover, delay margin, disk margin, Lyapunov function, Routh array, notes: the node has no property map: add one, as done for depth), math ProofAnalysis axioms_used / theorems_used / definitions_used (the node types Axiom / Theorem / Definition are built by the structure builder, not from these lists).
- control StabilityAnalysis: the node now carries every stated field in an additive `properties` map (crossover frequencies, delay and disk margins, Lyapunov function, Routh array, notes; the poles stay their own PoleNodes). EDITED, to test.

## ANSWER 2026-12-16 to "did we capture all node types?"
No. 605 declared, 184 never built by the construction-aware catalogue (146 text grammar types built at run time + 38 non-text). Each non-text one has a decision above; the ones with NO build yet: audio Word, code Method, electromagnetic InterferenceSourceNode / FrequencyAllocationNode, haptic TorqueProfileNode / SensorGeometryNode, hyperspectral SpectralLibraryEntry / GeographicRegionNode, video ObjectAppearance, radar RangeDopplerCell / SARImagePatch / BeamPattern / InterferenceSource, sonar SideScanStripe / SASImagePatch / GeographicLocation, BCI CSPComponentNode / ErrorPotentialNode, CAD JointGeometryNode, IMU BodySegmentNode, kinematics COMTrajectoryNode, geospatial TrajectoryPointNode, eeg ERP, depth NormalVectorField, math Superscript, chemistry Bond / Property. And node types that DO NOT EXIST in any enum but section 4 requires (chemistry stereocentre, tautomer, pharmacophore, salt / mixture component) are a second gap the catalogue cannot see (it reads only declared types): see call sites 181-185.

## FINAL DECISIONS 2026-12-16 for every non-text declared type with no construction site (no build run; labels say how sure each is)
Labels: DUPLICATE (another built node / edge / attribute already carries it), PLACEHOLDER (a declared cross-modal reference node: resolved by a judged crosslink Link, call site 174 / 199; not a pipeline node), SERIES-ONE (a series / grid is ONE node carrying the array, never one node per element), DATA-ABSENT (the formats we read do not state what the node needs; it is built when a source states it), NEEDS-READER (the data is in a format not yet decoded), OPEN-BUILD (data is stated, builder not written yet). "unverified" = decided from the crate's structure and the operator's doctrines, not yet checked against a held file.
| modality | type | decision |
|---|---|---|
| BCI | CSPComponentNode | DUPLICATE: every CSP component is already a CspFilterNode (built 2026-12-15) |
| BCI | CrossModalCommandRef | PLACEHOLDER: resolved by the BCI command <-> controller input Link (call site 199) |
| BCI | ErrorPotentialNode | DATA-ABSENT: needs a STATED epoching window and a feedback event, like ERP |
| CAD | JointGeometryNode | DATA-ABSENT (unverified): needs a stated assembly mate / constraint with geometry |
| IMU | BodySegmentNode | DATA-ABSENT: the body model is in no file we read |
| audio | Word | NEEDS-READER: words come from a transcript (a model / tool output); linked by TranscribedTo, not made by the audio pipeline |
| audio | Note | OPEN-BUILD (unverified): melody notes, as a typed list once the melody structure's note list is confirmed |
| chemistry | Bond | DUPLICATE: a bond is a BondedTo edge carrying its type and order |
| chemistry | Property | DUPLICATE: properties are attributes of the Molecule node |
| code | Method | OPEN-BUILD (unverified): a method may already be a Function node with a class parent; check before building |
| code | Block | DATA-ABSENT (unverified): scopes are carried by the call graph / AST edges |
| control | CrossModalRef | PLACEHOLDER |
| depth | PointCloudNode | DUPLICATE (reverted 2026-12-15: every cluster is a PointClusterNode) |
| depth | NormalVectorField | SERIES-ONE, OPEN-BUILD: per-point normals as one array node when has_normals |
| eeg | ERP | DATA-ABSENT: needs a STATED epoching window |
| electromagnetic | FrequencyAllocationNode | DATA-ABSENT: an allocation table is external regulatory data (a tool's output nominates, a judge decides) |
| geospatial | TrajectoryPointNode | SERIES-ONE: the route node carries its points; per-point nodes would be one node per sample |
| haptic | SensorGeometryNode | DATA-ABSENT: needs stated sensor positions |
| hyperspectral | SpectralLibraryEntry | NEEDS-READER / link: a library match comes from a stated library file or tool; nominates, judged |
| hyperspectral | GeographicRegionNode | PLACEHOLDER (a geo link, GeoreferencedAt style) |
| hyperspectral | CrossModalMaterialRef | PLACEHOLDER (MaterialFrom126) |
| math | Superscript | DUPLICATE: an exponent is a Power node in the parsed tree (structure.rs) |
| radar | RangeDopplerCell | SERIES-ONE: the range-Doppler map is one array |
| radar | SARImagePatch | DATA-ABSENT: needs stated SAR image data |
| radar | BeamPattern | DATA-ABSENT: needs a stated antenna pattern |
| radar | InterferenceSource | OPEN-BUILD (unverified): as electromagnetic InterferenceSourceNode, if the radar analysis lists sources |
| sonar | SideScanStripe | NEEDS-READER: XTF / JSF packets are counted, not decoded (sonar/xtf.rs) |
| sonar | SASImagePatch | NEEDS-READER / DATA-ABSENT |
| sonar | GeographicLocation | PLACEHOLDER: GeoreferencedAt Link |
| sound | TemporalContextNode | DATA-ABSENT: needs a stated absolute time of day |
| sound | GeographicLocationNode | DATA-ABSENT: needs a stated position (a recording's EXIF-like fields) |
So: of 31, 8 DUPLICATE, 6 PLACEHOLDER, 4 SERIES-ONE, 9 DATA-ABSENT-or-NEEDS-READER (various), 5 OPEN-BUILD (audio Note, code Method, depth NormalVectorField, radar InterferenceSource, hyperspectral library). "All node types built" is STILL NOT claimed: the OPEN-BUILD ones are the honest build list; the others are decisions that the node is not a node (or not yet available), recorded so a later pass can judge them again.

## UPDATE 2026-12-16 (later) of the five OPEN-BUILD types, after reading each crate (edits only, not compiled)
- audio Note: BUILT. Every melody note event is a Note node on the root (own time span, MIDI number, velocity); the melody's contour and pitch range are root properties; `melody` left the whole-record supplied list in the same edit (field by field, no duplicate). The melody only exists when a pitch tracker supplied it (this pipeline states none: absent then).
- code Method: BUILT. A class's `methods` were in the analysis and never in the graph; each becomes a Method node on its class unless the same name and start line is already a Function node; the class's `fields` ride on the class node. (A method that is also in `functions` stays a Function: not built twice.)
- depth NormalVectorField: DATA-ABSENT after all: the analysis carries only a cluster's MEAN normal, not per-point normals; nothing to build until a source carries them.
- radar InterferenceSource: DATA-ABSENT after all: it is a declared type with no analysis field behind it.
- hyperspectral SpectralLibraryEntry: NOT built: the reference library is an INPUT (a supplied source / Endmember list); the analysis does not record which entry matched which signature, so there is nothing to make a node from yet. The decision is to record the matched entry on the signature node when the matcher states it (a matcher change, not a graph change).
So of the 31: 10 duplicate (math Superscript, chemistry Bond / Property, depth PointCloudNode, BCI CSPComponentNode ...), 6 placeholder, 4 series-as-one, 2 built now (Note, Method), the rest data-absent or needs-reader. "All node types built" is still NOT claimed: it is not a goal where the data is not in the analysis.


## FINAL COUNT 2026-12-16 (later; edits only, not compiled): 613 declared, 159 never built = 146 text grammar types + 13 non-text
The 146 text types are built at run time: `json_to_grammar_node` (text/main.rs, on the live path at the `grammar_tree` read) deserialises the model's `node_type` string into any declared variant.
BUILT in this stretch where the data is already in the analysis or can be supplied (each through the typed supplied-record mechanism, so a list becomes nodes of its declared type): electromagnetic FrequencyAllocationNode (band.allocation, the data the earlier label called absent), radar SARImagePatch (one per detected SAR feature), radar BeamPattern and InterferenceSource and sonar SideScanStripe (new optional input lists; no reader fills them yet, so they appear only when a source states them), sonar SASImagePatch (new `sas_images` list, carried from the SAS action) and GeographicLocation (the platform position as stated, units not asserted), audio Word (the transcript's words), hyperspectral GeographicRegionNode (geo_extent), eeg ERP (an `erp` list in the analysis metadata, the result of ComputeERP), IMU BodySegmentNode (the stated body model), haptic SensorGeometryNode (the stated sensor model), CAD JointGeometryNode (a stated gear / rack / screw mate), sound TemporalContextNode and GeographicLocationNode (new stated `recorded_at` and `recording_position`; no reader fills them yet).
THE 13 THAT STAY UNBUILT, and why: DUPLICATE (another built node or edge carries it): BCI CSPComponentNode (CspFilterNode), BCI ErrorPotentialNode (ERPComponentNode + ErrorRelated), chemistry Bond (BondedTo edge) and Property (attributes of the Molecule), depth PointCloudNode (PointClusterNode) and NormalVectorField (NormalFieldNode), math Superscript (the Power node). PLACEHOLDER (resolved by a judged crosslink Link, not a pipeline node): BCI CrossModalCommandRef, control CrossModalRef, hyperspectral CrossModalMaterialRef. SERIES-AS-ONE: geospatial TrajectoryPointNode (the trajectory node carries its points), radar RangeDopplerCell (the map node carries the grid). DESIGN: code Block (one node per `{}` explodes the graph with no question it answers; scopes are in the call graph and AST edges).
