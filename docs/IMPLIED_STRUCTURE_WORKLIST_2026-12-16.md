PURPOSE (2026-12-16): the IMPLIED-STRUCTURE PASS for every modality except chemistry (done: call sites 181-185). For each modality: what structure its own DEFINITIONS imply that the graph may not hold yet, the stated evidence a builder may read, and whether the crate source already mentions it (grep count, a heuristic: a hit is not proof it reaches the graph; 0 hits is proof the word is absent, not that nothing equivalent exists under another name). Nothing here is built: the operator ordered no builds / tests, and blind code across twenty crates without a compiler is a worse risk than a recorded, definition-first worklist. Each ABSENT row is built as a pure function with a definition test in its own file, then wired, nominator + judge where meaning is a guess (register in CALL_SITE_EXPANSION_REVIEW as rows 196+).

| modality | structure the definitions imply | evidence it needs | keyword hits in the crate (0 = absent) | status |
|---|---|---|---|---|
| math | free vs bound variables: a quantifier / sum / integral BINDS its variable over a scope; a variable not bound is free | scope of the binder in the parsed tree (structure.rs) | free_var:0, bound_var:0, binds:3, Binds:5, BoundBy:0 | PRESENT in code: check it reaches the graph |
| math | dimensional consistency: both sides of an equation carry the same units | units stated in the expression | dimension:0, unit_check:0 | ABSENT: to build |
| eeg | artifact segments: stated flat-line / amplitude-over-threshold intervals (the threshold is a stated setting) | amplitude vs the stated threshold | artifact:37, Artifact:12 | PRESENT in code: check it reaches the graph |
| eeg | inter-hemispheric asymmetry per homologous pair (band power left minus right) | HomologousTo edge + band power per channel | asymmetry:0, Asymmetry:0 | ABSENT: to build |
| BCI | decoded command -> controller input of the same session (time-aligned) | stated session clock | session_clock:0, same_session:0 | ABSENT: to build |
| sonar | water-column echo -> bottom echo ordering per ping (range order is a stated measurement) | range of echoes per ping | bottom_echo:0, BottomEcho:0 | ABSENT: to build |
| geospatial | containment: a location inside a region (point in polygon), region inside region | the stated geometries; ring test | point_in_polygon:18, ContainedIn:0, Within:27, within_region:0 | PRESENT in code: check it reaches the graph |
| proteomics | sequence coverage of a protein by its identified peptides (covered residues / length) | stated peptide start-end on the stated sequence | coverage:10, Coverage:0 | PRESENT in code: check it reaches the graph |
| proteomics | shared peptides: a peptide that maps to more than one protein (protein-inference ambiguity) | peptide->protein evidence list | shared_peptide:0, SharedPeptide:0, razor:0 | ABSENT: to build |
| dna | reverse-complement pairs and ORFs (start .. stop codon in frame) | the sequence | reverse_complement:5, ORF:41, orf:71 | PRESENT in code: check it reaches the graph |
| biology | pathway membership closure (a gene in a pathway of a pathway) | stated pathway hierarchy | pathway_closure:0, ancestor:0 | ABSENT: to build |
| audio | beat -> bar -> section nesting (beats inside a bar inside a section by stated times) | stated beat / section times | beat:29, Beat:6 | PRESENT in code: check it reaches the graph |
| image | region containment and adjacency from the stated boxes | stated boxes | ContainedIn:0, Overlaps:3, overlap:0 | PRESENT in code: check it reaches the graph |
| image | symmetry (the SymmetryAnalysis the analysis states) | stated analysis | symmetry:12, Symmetry:3 | PRESENT in code: check it reaches the graph |
| thermal | hotspot adjacency / connected components above a stated threshold | stated threshold on the temperature grid | hotspot:64, Hotspot:24, connected_components:0 | PRESENT in code: check it reaches the graph |
| control | closed-loop vs open-loop: a feedback path from output to input (cycle in the signal graph) | stated signal connections | feedback_loop:6, FeedbackLoop:10, cycle:0 | PRESENT in code: check it reaches the graph |
| network | subnet membership: an address inside a stated prefix (CIDR) | stated address and prefix | cidr:33, CIDR:3, subnet:72, Subnet:38 | PRESENT in code: check it reaches the graph |
| code | call-graph cycles (strongly connected components = recursion) | stated calls | strongly:0, scc:0, recursion:0, Recursion:0 | ABSENT: to build |
| radar | a track through range-Doppler cells in time order | stated detections with stated times | RangeDopplerCell:1, track_cells:0 | PRESENT in code: check it reaches the graph |
| hyperspectral | spectral indices (NDVI = (NIR - Red) / (NIR + Red)) from the stated bands | stated band centres and values | ndvi:4, NDVI:9, spectral_index:6 | PRESENT in code: check it reaches the graph |
| electromagnetic | harmonics of a carrier (f_k = k f_0) as in sound HarmonicOf | stated carrier frequencies | harmonic:0, Harmonic:1 | PRESENT in code: check it reaches the graph |
| kinematics | closed kinematic loops (a chain whose end returns to its base): Grubler count of loops | stated joints and links | loop_closure:0, closed_chain:0, Grubler:0, grubler:0 | ABSENT: to build |
| CAD | parallel / perpendicular / concentric relations between stated faces and axes | stated geometry | parallel:0, perpendicular:1, concentric:0 | PRESENT in code: check it reaches the graph |
| depth | plane-plane relations (parallel, perpendicular) between fitted planes | fitted plane normals | parallel:2, perpendicular:5 | PRESENT in code: check it reaches the graph |
| 3D | bounding-box containment / adjacency between objects | stated transforms and boxes | ContainedIn:3, adjacent:0, Adjacent:2 | PRESENT in code: check it reaches the graph |
| video | shot -> scene grouping and track-in-scene (AppearsIn BUILT 2026-12-16) | stated times | AppearsIn:4 | PRESENT in code: check it reaches the graph |
| IMU | gravity direction and orientation from the stated accelerometer at rest | stated samples | gravity:59, Gravity:1 | PRESENT in code: check it reaches the graph |
| haptic | contact -> slip transitions (stated force ratio) | stated forces | slip:85, Slip:34 | PRESENT in code: check it reaches the graph |

## STATUS AFTER THE PASS (2026-12-16, edits only, NOT compiled, NOT run). The table above is the state BEFORE the pass; this section is the state after.

BUILT from the absent rows (7 of 8):
- math dimensional consistency: `math/units.rs`, units read only from stated `[v] = m/s` lines, result on each ExprStudy equation row.
- eeg asymmetry: `eeg/asymmetry.rs`, ln(right) - ln(left) per band on the HomologousTo edge.
- sonar echo ordering: `sonar/bottom.rs`, NearerThan edges within a ping; the strongest echo is recorded as strongest, nothing is labelled "bottom".
- proteomics shared peptides: `proteomics/shared_peptides.rs`, on the peptide node, with a conflict note when the source says unique.
- biology pathway closure: `biology/pathway_closure.rs`. Found while reading: the parent edge was built only if the parent came earlier in the list. Fixed.
- code recursion: `code/recursion.rs`, SCCs of same-file non-method calls, on the Function nodes.
- kinematics closed loops: `kinematics/loops.rs`, cycle rank and one fundamental loop per closing joint.

NOT BUILT from the absent rows (1): BCI session alignment. No source states a session identity or a latency window; what a session is, is the operator's decision.

BUILT from the "present in code" rows, where the check found the structure did NOT reach the graph:
- proteomics coverage from placed peptides (`proteomics/coverage.rs`); network subnet by longest prefix when no subnet id is stated (`network/cidr.rs`);
- electromagnetic harmonics (`electromagnetic/harmonics.rs`, NOMINATED candidates only); depth plane-plane angles (`depth/plane_angles.rs`, measured, no tolerance);
- 3D box containment (`3D/box_containment.rs`); radar per-track time order (radar/main.rs); audio beat -> bar from stated downbeats (`audio/bars.rs`);
- image focal point / balance / mirror symmetry as a Framing node (measured by art_study, previously dropped).

CHECKED, already reaches the graph: math binders, geospatial containment, dna ORFs, audio beat -> section, image box containment and zone adjacency, control feedback loops, hyperspectral NDVI, video shot -> scene and track-in-scene, haptic slip events, IMU gravity (as a SuppliedRecord), eeg artifact handling as before.

CHECKED, not buildable from what is held:
- thermal hotspot adjacency: a hotspot record has a pixel location and an area, no mask. Adjacency needs the component masks.
- CAD parallel / perpendicular / concentric DERIVED from geometry: stated constraints reach the graph as constraint nodes; deriving them needs face normals and axes read from the B-rep, which the reader does not extract yet.

UPDATE, later on 2026-12-16 (edits only, not compiled): the two "not buildable from what is held" entries are closed.
- CAD: STEP surfaces state their axes; `CAD/face_axes.rs` groups faces into DirectionNode / AxisNode (AlignedWith, PerpendicularTo, OnAxis). FreeCAD / IGES faces carry no axis yet.
- Thermal: the entry was WRONG. The masks existed (run-length pixels per region) and 4-neighbour contact was already computed; `draw_regions` drew the nodes and never read the relations. `thermal/region_links.rs` draws them.
