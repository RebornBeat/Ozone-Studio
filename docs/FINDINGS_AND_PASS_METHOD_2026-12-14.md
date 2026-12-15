# Findings for presentation, and how each modality pass runs (2026-12-14, living document)

## The direction (operator, verbatim)
"we weill go through all modalities again do calibration again cross modaity all on graph and recalibrate seeing the full potential of all while we do this we update findins for presentation as well remeber we arent limiting ourselves to files we are to surpass all with graph and all capabilites downloadd anything missing for testing we are going to be redjuding all laels what we juded prior expanding etc and w are doing this 2-3x for new findings insights all taking all into account all [prior findings how all works span our fan out grasph search all we revieweed to bring back and was all ewdits captured edge links all etc judgments semantic capture expanding all capabilities statics vs call sites registrations all no omission"

## One modality pass = these checks, in order (run 2-3 times; a later pass re-judges what an earlier one judged)
1. Every value the source STATES is read (empty_fields.py, checked against the file).
2. Every value that FOLLOWS from the data is computed.
3. Every value that needs JUDGEMENT has a call site (static rule nominates, strength-N judges). A missing setting (window size, k) is a judgement, not a blank.
4. Every part of the analysis reaches the GRAPH (graph_coverage.py), with typed nodes and relations.
5. Beyond the file: what the graph can derive that the format never held (links, traversal, span-out, fan-out, AMT re-expansion, search, cross-modal edges).
6. Calibrate against an independent reference or labels; recalibrate; record the number.
7. Cross-modal: one owner per capability; the links this modality gives and takes.
8. Re-judge prior labels and judgements; expand.
9. Call-site and static registries, superseded ledger, removed-code asks re-checked.
10. Download what testing still lacks (whole-file samples, size stated first).

## Findings, pass 1 (measured today)
The common fault was not wrong maths. Information was silently lost between the file, the analysis and the graph, while every step reported success.

| modality | found | now |
|---|---|---|
| CAD | STEP header (system, date, author) empty; all 22 edge lengths empty; every edge typed "Other"; partial cylinders had no curvature | read / computed; 14 circles + 8 lines |
| kinematics | 16/16 link materials dropped; end pose, manipulability, link length, mimic, gear ratio never filled; manipulability function returned a trace as a stand-in (unused) | filled from the file and the chain solvers |
| CAD, kinematics | graph could not be built from the pipeline's own analysis (null not readable) | builds: 55 and 39 nodes |
| proteomics | organism, taxon, gene in the FASTA header dropped | read |
| geospatial | population for all 177 countries dropped | read, on the largest part |
| network | MAC addresses and application protocol dropped | read; a MAC shared by several IPs is tagged as a next hop |
| chemistry | stated partial charges dropped; molecules over 20,000 atoms refused | read; refusal removed |
| thermal | camera and capture time dropped; graph was 1 node, records failed to attach and the error only printed; regions never drawn | 42 nodes (regions + records); failure is a save error |
| sonar | 583 echo returns not in the graph | in the graph |
| radar, audio, dna, code, IMU, network, proteomics, 3D, depth, eeg | parts of the analysis never reached the graph | all reach it |
| IMU, haptic | overall vibration, dominant frequency, rise / fall time left empty beside the data | computed |
| image (detector) | visual-mcp ran a Python without YOLO, weights by start folder, 120 s kill | runs; 68 % of reported correct, 53 % of labelled found (50 COCO images) |

## Earlier measured results (2026-12-13/14) and open findings
See OZONE_STATE_CAPTURE_2026-12-14.md. Open: radar rocking pulse error 35.7/min and movement gate 0/7; whistle tracker 0-66 % coverage with too many contours; EK80 level offset 29.3 / 37.5 dB; KML / OSM / GeoPackage counts differ from OGR.

## Still empty after pass 1 (each needs the check in steps 1-3; not yet classified as truly absent)
audio (speaker, genre, melody, transcription, quality scores); chemistry (TPSA, logP, refractivity, InChI, names: computable or from a source); electromagnetic (duration, AM / FM measures, symbol rate, cyclostationary: computable; DOA / emitter need an array); sonar (depth, bearing, target strength, type); sound (recording metadata from file tags, biotic judgement, direction); eeg (channel positions, psd naming); image; IMU (calibration, trajectory, stride); network (hostname / ASN / org need lookups); geospatial altitude (not in source); dna (GC windows, k-mers: judged settings); radar (range-Doppler map); 3D (volume); biology, hyperspectral (not audited: different reply shapes).

## Call sites named today (to register, then judge)
link length when several child joints / mesh / box; DNA GC window and k; DNS / gateway host identity; which population part; region typing for thermal components.

## Pass 1, later measurements (2026-12-15)
| check | result |
|---|---|
| math Evaluate vs GSM8K worked calculations (tools/calibration/sweep_math_gsm.py) | 4,282 of 4,282 equal the stated result |
| Android view hierarchy (real uiautomator dump) | 12 of 12 elements (7 element + 5 text nodes) |
| GeoPackage (4 files, layer counts vs the database itself) | every layer matches: 7 monuments; 250 names, 506 countries, 7,895 lines = 7,528 states + 356 borders + 11 others. A file with an undefined coordinate system is refused (candidate: read coordinates as undeclared, never transformed) |
| peak files (NEW reader ReadPeaks, plain or gzip) | ChIP 13,217 peaks / 8,005 overlapping pairs; ATAC 55,575 / 32,624: both equal an independent count |
| metabolite table (NEW reader ReadMetabolites) | 220 of 220 rows; names empty where the file states none (NMR bins) |
| MATLAB hyperspectral cube | now reaches a graph (17 class signatures + class map); before it ended at band statistics |
| test data fetched | GSM8K, miniF2F, ENCODE ChIP + ATAC peaks, MetaboLights MTBLS1, uiautomator dump, 4 GeoPackages, FSDKaggle2018 82 labelled clips (2 per label, by name order) |

Still without a measurement against a label: FSD clips (the sound pipeline names species and events by its own rules; a judged event class is the call site), miniF2F proofs (AnalyzeProof not yet run on them).

## Sonar level calibration CLOSED (2026-12-15)
The open finding (EK80 level offset 29.3 dB and 37.5 dB against echopype) was the missing calibration. The reader now computes Sv and TS from the file's own gain, equivalent beam angle (frequency-scaled for FM), transmit power, wavelength, effective pulse length (from the transmit autocorrelation), and Francois-Garrison absorption from the stated temperature, salinity, depth and acidity, with the EK80 quarter-pulse range correction and the beam-pattern term.
Against echopype's complex-sample Sv (tools/calibration/sweep_sonar.py, refenv python, no -I): CAL 200 kHz channel 195 echoes offset 0.000 dB spread 0.000; ES120 channel 50 echoes 0.000 / 0.000; ES200 channel in the mixed-sector file 50 echoes 1.249 dB constant = 10 log10(4/3): echopype counts sectors from the padded dimension of the whole file (4) where this 3-sector transducer has 3. Ours uses the channel's own count; the single-channel file with the same transducer agrees at 0.000.
Left: CW (power / complex-CW) channels follow the formula but are not measured (no CW file held); TS is the point-target form of the same relation; the 500 x 500 clamp on the electromagnetic coverage grid is a cap to replace by chunking (to register).

## Radar rocking and whistle tracker (2026-12-15)
**Radar rocking.** The movement gate was a fixed 25 mm excursion on the strongest bin; a rocking subject had 17 moving echoes over 3.6 m, was read as 0/7 moved and gave a pulse of 131/min (error 35.7). Measured on all 10 held recordings: every seated one has 1-3 echoes within 0.5 m; detrended excursion alone does not separate (worst seated window 16.0 mm = best rocking window 16.0 mm). A subject whose moving echoes spread over more than 1 m is now movement in every window (reason printed): rocking 7/7 moved, no vitals reported; every other recording unchanged (config B: pulse error 0.5/min, 30/30 and 30/30 windows within 5, 26/30; config A short recordings: 2.5-4.5 median; 90 degrees: 33; second subjects 6-15). Call site 166 registered (judge confirms "one body?"). Walking: no walking recording is held (R29 was cut for space): re-fetch one to measure the three-subjects-from-one finding.
**Whistles** (SCW1807 whole minute, 57 annotated whistles; tools/calibration/sweep_whistle_thresholds.py). Thresholds cannot be tuned out of the problem: raising SNR or minimum duration loses whistles faster than it removes contours (SNR 24 / 0.25 s keeps 11/57 and 277 contours). What separates is frequency: annotated contours have median 12 kHz, the unannotated ones 131 kHz (click-train region of a 512 kHz recording; AUC of median frequency 0.01). A band setting (tonal_band_hz, 0-30 kHz for a bottlenose whistle) keeps 53/57 whistles followed for at least half their length and cuts contours 15,722 -> 1,147 (share on an annotated whistle 1.5 % -> 20.5 %). 926 contours remain unannotated in the band: not necessarily wrong (annotation is human and partial); the judge ("is this contour a whistle?", row 158) decides. The band belongs to the species baseline, not to the tracker.

## KML / OSM / GeoPackage against OGR (2026-12-15)
KML: a GroundOverlay's LatLonBox (or LatLonQuad) is a stated rectangle; the reader skipped it ("not a vector geometry"). Now a polygon with image and rotation kept as properties. Geometry parts against OGR (pyogrio, samples.kml): points 4/4, lines 6/6, polygons 10/10 (9 before); the one geometry-less placemark is reported by both. GeoPackage: layer counts equal the database for four files; the file with a "reference system 0" is refused (candidate: read it as undeclared, never transformed), and js-example.gpkg has no readable geometry in OGR either (22 features = our 22). OSM (test.osm, built to exercise OGR's policy on broken data): we differ BY STATED POLICY (no partial geometry from a way with a missing node; a relation with a missing member keeps what is present; untagged inner ways are not features) — one real defect fixed: a one-node way was emitted as a one-point route; it is now a feature with geometry absent and the reason.

## Chemistry, EEG and the structure catalogue (2026-12-15)
**TPSA** (Ertl, N and O): environment table read off the published contributions, no environment ambiguous; checked on RDKit's 5,000 NCI structures with published values (tools/calibration/sweep_tpsa.py): 4,993 of 4,999 equal; 3 absent with the atom named (environment not in the table); 3 differ (a thionine-type cation, a charge-separated ring, a boron ester): contested aromaticity, the judge's. Found on the way: only 35 of 118 elements were in the table (25 structures failed to parse, now 0); S / P past their lowest valence were treated as aromatic donors (10 differences, fixed); an XYZ 20,000-atom refusal removed (never refuse by size). Crippen logP / molar refractivity need a SMARTS engine: not native yet (registered).
**Graph structure, chemistry**: Ring, RingSystem, ConjugatedSystem, Scaffold nodes; FusedWith / SpiroWith / BridgedWith / SubstituentOn edges; atoms joined to their groups, rings and scaffold; aromaticity nominated by the rule and judged where contested. Checked on six molecules whose structure is known (caffeine scaffold 9 of 14 atoms = the purine core).
**EEG**: Band nodes with each channel's measured absolute and relative power on the edge; the graph alone answers "which channels carry most alpha": O1, Oz, Iz (occipital).
**Catalogue** (docs/GRAPH_NATIVE_STRUCTURE_CATALOGUE_2026-12-15.md, tools/calibration/node_type_catalogue.py): 244 of 603 declared node types have no construction site; each is a structure the graph should hold. Geospatial already writes Borders / Adjacent with a measured shared length, so its missing Boundary / Topology nodes are a smaller gap than the count suggests.
**Operator note**: the host was started from target/release, so it uses target/release/zsei_data (the second store), not ./zsei_data; run it from the repo root.

## Math structure parser (2026-12-15)
The math pipeline read only plain arithmetic into a tree; calculus, sums, limits, matrices, sets and logic fell into a keyword heuristic with no tree, so 20 of its 28 declared node types were never built. A structural parser (math/structure.rs) now reads fractions, roots, powers, sub / superscripts, integrals (bounds, integrand, variable), sums, products, limits (incl. limsup / liminf), derivatives (`\frac{d}{dx}`, prime), matrices, determinants, piecewise, quantifiers, connectives, relations (incl. `f : A \to B`), sets and set-builder, absolute values, norms, intervals, tuples, lists, inner products, `\operatorname`. **It never refuses**: an unknown command becomes a node with its arguments, a missing closer is noted and the parse goes on, an unreadable character becomes an Undefined node; every gap is listed and, when `judge` is set, put to the yes/no strength-N judge over the readings its shape nominates (call site 167). Measured on ProofNet (371 textbook statements, 1,427 formulas; tools/calibration/sweep_math_structure.py): first version 1,211 read with no gap (85 %), after learning the corpus's notation 1,347 (94.4 %); Undefined nodes 230 -> 21; every `\frac`, `\sqrt`, `\int`, `\sum`, `\prod`, `\lim`, `\cup`, `\cap` in the source is a matching structure in the tree. The 80 formulas with gaps are kept for review.

## Math expression graph and hyperspectral bands (2026-12-15)
Math: the parsed tree is now in the graph (a quantifier binds its variable by an edge; an integral links its variable; a sum's bound is its own relation); checked on three formulas. Hyperspectral: 200 band-statistics nodes and the full class-mean spectrum on each of the 17 signature nodes (a first attempt put each spectrum value in its own record, 3,400 nodes: wrong, replaced). Doctrine reminder captured: parsers keep what they cannot read and send it to a judge; they do not refuse.

## Flat to graph (2026-12-15)
tools/calibration/flat_records.py lists, per modality, the analysis items that reached the graph only as loose records. Fixed this stretch: sonar 583 echoes (nodes in channel tracks, ordered), audio 181 beats (nodes, sections, order), haptic 60 force/torque samples (ordered chain), geospatial topology (groups), electromagnetic duplicate records, thermal / audio curves (a list of numbers or number pairs is ONE record, not one per number: a first version of the hyperspectral change had made 3,400 nodes of single numbers). Remaining flat is scalar facts (author, creation date, taxon, carrier frequency ...) that belong as properties of their parent node.

## Relationship emission audit (2026-12-15, tools/relationship_audit/audit_relationship_emission.py)
679 `*EdgeType` variants are declared across the modality pipelines; 615 have an emitting call site, 64 do not (radar 14, biology 6, audio 5, image 5, video 5, sound 4, 3D 3, chemistry 3, thermal 3, BCI 2, DNA 2, haptic 2, math 2, sonar 2, and one each in IMU, control, depth, EEG, geospatial, network). Recorded graphs with zero edges: text 4, video 1, crosslink 1. These 64 are Pass 2 work (build the construction site with its judge, or record why it is not that modality's relation). Judge-site inventory for the passes: host JUDGE_SITES 13; ZERO_SHOT_CALL_REGISTRY 168 rows; STATIC_LOGIC_REGISTRY 31 rows; CALL_SITE_EXPANSION_REVIEW rows 140-174.

### What the 64 never-emitted relation types are (read 2026-12-15; the plan for Pass 2)
They are not one kind of gap. (1) CROSS-MODAL types a pipeline cannot emit alone because they join two graphs: DescribedBy, SynchronizedWith, TranscribedAs/TranscribedTo, FormsImageOf, Describes, AppearsIn, Represents, ImplementedBy; the TYPED rules of tools/graph-mcp/crosslink.mjs already write several (DescribedBy, SynchronizedWith, FormsImageOf, GeocodedFrom), now with the judge (call site 174); the rest need a typed rule or are removed with a verdict. (2) TEMPLATE-INHERITED discourse types copied from the text enum into physics modalities (radar: PartOf, Performs, Implies, Contradicts, Elaborates, Summarizes, Supports, CausedBy, Enables, Prevents and others): not that modality's relations; they belong in the reserved_edge_types.json ledger with the reason, or are deleted from the enum after the read-and-wire review, never left declared and silent. (3) JUDGED relations that no rule can derive (SimilarTo, SameIndividualAs): nominator + the generic relationship_judgement site. (4) COMPUTABLE relations that are simply unbuilt: e.g. sound HarmonicOf (frequency ratios of partials) and MaskingOf (overlap in time and spectrum), where the data to derive them is already measured: build them as nominator + judge. Pass 2 classifies each of the 64 into one of these four with the evidence, and the ledger records it.
**Seven of the 64 are in neither the emission list nor the reserved ledger (2026-12-15): IMU ExperiencesForce, control SetPointFor, depth DistanceTo, haptic CausesVibration and ContactLocatedAt, sound MaskingOf and HarmonicOf.** The other 57 are already named in `reserved_edge_types.json` with a reason. These seven are physics relations whose data is measured (force from acceleration, set point from the controller record, distance between depth regions, contact location from the sensor geometry, partial frequency ratios, spectral overlap); two of them sit next to unbuilt node types (control SetPointNode, haptic SensorGeometryNode). They are the first Pass 2 construction sites, each as nominator + judge.
