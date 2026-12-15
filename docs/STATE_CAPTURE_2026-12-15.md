# State capture 2026-12-15: everything done, how it progressed, everything left

Reads with: FINDINGS_AND_PASS_METHOD_2026-12-14.md (living findings), GRAPH_NATIVE_STRUCTURE_CATALOGUE_2026-12-15.md (never-built node types), CALL_SITE_EXPANSION_REVIEW_2026-11-17.md (rows 140-168), OZONE_STATE_CAPTURE_2026-12-14.md (the earlier capture), REMAINING_EDITS_BY_MODALITY_2026-12-14.md, DESIGN_STATUS_REVIEW_2026-12-14.md. Everything below is committed locally; nothing is pushed (operator pushes).

## 0. The direction (operator)
Go through ALL modalities again, 2-3 passes: calibrate, cross-modal, graph-native, re-judge labels, update findings for presentation, download whatever testing lacks without asking, no omission, no shortcuts. Goal: surpass the files, not mirror them: **Flat -> Tree -> Graph node**, everything moving on a graph where applicable. Doctrine that governs it: rules NOMINATE and yes/no strength-N judges decide; no confidence numbers; absent rather than invented; **nothing is refused or dropped: a parser keeps what it cannot read, lists the gap and sends it to a judge at that pause**; never kill for time; never cap; an empty value is a gap to close (read it, compute it, or judge it), never just tolerated.

## 1. How it progressed (this stretch, in order)
1. YOLO correction: the object detector existed (tools/visual-mcp); it ran the wrong Python, read weights by start folder, killed inference at 120 s. Fixed; measured 192/283 reported correct (68 %), 192/362 labelled found (53 %) on 50 COCO images.
2. Per-modality pass method written (10 checks) and three audit tools built: pass_graph.py (analysis -> graph on a held sample for each modality), empty_fields.py, graph_coverage.py; later flat_records.py and node_type_catalogue.py.
3. Found the common fault: values lost silently between file, analysis and graph while every step said success. Fixed in 25+ places (section 3).
4. Fetched test data (math, Android, ChIP/ATAC, metabolomics, GeoPackage, ProofNet, labelled sound).
5. Closed measured findings: sonar level, radar rocking, whistle tracker, KML/OSM/GeoPackage, chemistry TPSA.
6. Operator corrections that changed the work: "do not just tolerate null" (fix the cause); "aromatic rings are one case among many"; "we aren't refusing, we review: a judge at the pause". Each is a saved memory.
7. Built graph structure: chemistry rings/systems/conjugation/scaffold, EEG bands, math expression trees, hyperspectral bands, sonar echo tracks, audio beats, haptic sample chains, geospatial topology groups.
8. Catalogue: 244 -> 227 of 603 declared node types had no construction site.

## 2. Doctrine memories written this stretch
empty-values-find-the-cause; parsers-never-refuse-keep-and-review; modality-pass-state-2026-12-15 (index entries in MEMORY.md).

## 3. Done, by modality (measured numbers are real runs on held data)
| modality | built / fixed | measured |
|---|---|---|
| 3D | SuppliedRecord type; analysis reaches graph | tests pass |
| audio | Beat nodes (downbeat, sections, order); number lists one record | tests pass |
| BCI | graph step audited | tests pass |
| biology | NEW readers ReadPeaks (BED/narrowPeak, gz) and ReadMetabolites (MetaboLights MAF) | ChIP 13,217 peaks / 8,005 overlapping pairs; ATAC 55,575 / 32,624: both equal an independent count; 220/220 metabolite rows |
| CAD | STEP header (system, date, author), all 22 edge lengths (line, circle, ellipse, B-spline), curve type through SURFACE_CURVE wrappers, plane/cylinder curvature | 14 circles + 8 lines; 2*pi*10.75 = 67.54 mm |
| chemistry | TPSA (Ertl); all 118 elements; hypervalent S/P not aromatic donors; SDF partial charges; ring / ring-system / conjugated-system / scaffold nodes; fused / spiro / bridged / substituent edges; aromaticity nominated by rule and judged where contested; size refusals removed | TPSA 4,993 of 4,999 NCI structures equal the published value (3 absent with the atom named, 3 differ = contested aromaticity); six known molecules' structure checked |
| code | comments / metrics in graph | 6 languages match tree-sitter (earlier) |
| depth | analysis reaches graph | stereo ground truth not yet measured |
| dna | metadata / sequence reach graph | GenBank, FASTQ, Newick, ORF starts (earlier) |
| eeg | Band nodes with per-channel power on the edge | graph answers "most alpha": O1, Oz, Iz |
| electromagnetic | per-signal duration / flatness / AM index / FM deviation (one block transform, cost follows the band); unmeasured features absent not zero | synthetic AM 0.5, FM 500 Hz, half-length burst recovered; 4,335 signals in 0.9 s |
| geospatial | KML ground overlays; population (largest part); topology groups; one-node OSM way | KML points 4/4, lines 6/6, polygons 10/10 vs OGR; GeoPackage layer counts equal the DB; 150 + 3 pairs + 21 singletons = 25 components |
| haptic | rise/fall time; force/torque sample chain | 35-36 tests |
| hyperspectral | MATLAB cube -> analysis -> graph (class signatures with whole spectra, class map, 200 band nodes) | Indian Pines 235 nodes |
| image | detector fixed | 68 % / 53 % (50 COCO) |
| IMU | overall grms, dominant frequency | tests pass |
| kinematics | link materials, link length, end pose, manipulability, mimic, gear ratio, orientation quaternion | R2D2 URDF; limits absent where file states none |
| math | structural parser (calculus, sums, limits, derivatives, matrices, determinants, piecewise, quantifiers, connectives, relations, sets, abs, norm, intervals, tuples, lists); never refuses; fragments judged (call site 167); tree is graph nodes | GSM8K 4,282/4,282 calculations equal; ProofNet 1,347/1,427 (94.4 %) read with no gap, every source structure matched |
| network | MAC (single-IP only), application protocol from payload | tests pass |
| proteomics | FASTA header (organism, taxon, gene) | 47 tests; mzIdentML reader written, NOT yet wired |
| radar | movement nominator (moving echoes spread > 1 m) | rocking 7/7 moved, no wrong pulse; long recordings 0.5 /min pulse error |
| sonar | calibrated Sv and TS from the file's own terms; echoes as SonarEcho nodes in SonarTrack per channel | 0.000 dB vs echopype on 2 channels (245 echoes); third differs by 4/3 = echopype's padded sector count |
| sound | whistle tracker thresholds + frequency band are settings | 53/57 whistles followed, contours 15,722 -> 1,147 in 0-30 kHz |
| thermal | EXIF sensor and time; regions as typed nodes; failed attach is reported | 42 nodes (was 1) |
| uidocument | real Android dump | 12/12 elements |
| geo / text / control / video | audited; no change this stretch | |
Shared code changed: nan_null.rs (unknown numbers read back), exif.rs (moved out of image), supplied_records.rs (draw fix for empty graphs, draw_regions, number lists are one record), build tooling (flat_records, catalogue, sweep scripts).

## 4. Open measured findings
- Radar: config A short recordings (7 windows) weaker; 90 degrees side-on pulse error 33/min; second subjects 6-15; WALKING (one person as three subjects) not re-measured: R29 was cut for space, re-fetch one walking recording.
- Whistles: 926 unannotated contours remain inside the whistle band (partial human annotation; judge "is this contour a whistle", row 158).
- GeoPackage with srs 0 ("undefined geographic") refused: candidate to read as undeclared, never transformed.
- OSM differs from OGR by stated policy on broken data (no partial geometry); decide if partial geometry should be kept with a flag.
- TPSA: 3 contested aromatic cases for the judge; 3 environments not in the table.
- Voice pronunciation needs the host (lexicon). Hyperspectral unmixing: mixtures not linear (finding).
- Math: `\to` and `|` readings are fixed rules, should be nominate + judge (rows 168). The math judge has not run (needs host).

## 5. Left to build (work list; the catalogue file has the per-modality type lists)
A. **227 declared graph node types have no construction site** (check each first: some may be built by another path): text 146 of 158 grammar structures; math remainder; 3D Curve / SpatialRelationship / Sound / IDProperty / CompositorNodeTree; BCI CSP / ERP / Electrode / BrainRegion / CrossModalCommandRef; CAD SketchConstraint / DrawingAnnotation / JointGeometry; IMU BodySegment / MagneticField; audio Chord / Note / Event; biology SignalingEvent; chemistry Bond / Property; code Module / Export / Block; control SetPoint / Zero / IdentifiedModel / CrossModalRef; depth PointCloud / NormalVectorField / RegistrationResult; dna Motif / Domain; eeg Epoch / ERP / Connectivity; electromagnetic Unclassified / Multipath / FrequencyAllocation; geospatial Boundary / TrajectoryPoint / RasterLayer / NetworkNodeGeo / NetworkEdgeGeo; haptic SensorGeometry; hyperspectral ChemicalMap / GeographicRegion / CrossModalMaterialRef; image Quality; kinematics JointMoment / COMTrajectory / MechanismJoint; proteomics Isoform / Glycosylation / Ubiquitination / Alignment / Ortholog / Peptide; radar RangeDopplerCell / SARImagePatch / Polarimetric / BeamPattern / InterferenceSource; sonar SideScanStripe / SASImagePatch / SubsurfaceFeature / GeographicLocation; sound BackgroundEvent / TemporalContext / GeographicLocation; thermal EmissivityZone / GeographicLocation.
B. **In progress**: mzIdentML reader (mzid.rs written with tests; wiring script ready: MassSpecFormat::MzIdentML, mzid_analysis, PeptideNode with PartOf protein and modifications). Wire after the full-crate test run completes, then verify against pyteomics counts on the held 1.0-1.3 example files.
C. Still-flat scalars that should be properties of their parent node (author, creation date, taxon, carrier frequency, PRF ...).
D. Empty fields not yet classified (stated / computable / judged / absent): audio speaker, genre, melody, transcription (host), quality scores; chemistry logP (needs a SMARTS engine), molar refractivity, complexity, InChI (algorithm), names; eeg channel positions (10-20 table); sound recording metadata from tags, biotic judgement, source direction; dna judged windows / k (row 162); depth surface area / volume; 3D mesh volume (closed meshes); IMU calibration, stride, trajectory; network hostname / ASN / org (lookups); radar range-Doppler map.
E. Readers for held, unread data: KMALL, XTF, SEG-Y, PD0 / ad2cp (sonar); E57, PCD compressed (depth); C3D (kinematics); NetCDF / GeoTIFF / DEM (geospatial, GDAL files held); scRNA pbmc3k, expression matrices (biology); BrainVision Analyzer; WNUT17 (text nominators); pepXML.
F. Calibrations not done this stretch: BCI left/right and fists/feet on subjects 1-10 (held); stereo depth (Middlebury cones/teddy held); FSD clips against the sound pipeline (judged event class); miniF2F proofs against AnalyzeProof; video tracking on MOT17 (held); control readers; text B3 nominators.
G. Call sites to build or run on the host: 161 link length, 162 DNA window / k, 163 gateway identity, 164 population part, 165 thermal region type, 166 radar one-body, 167 math fragments (built, not run), 168 arrow / bar readings; plus the rule-to-judge conversions the catalogue implies (every rule-decided structure).
H. Pass 2 and 3: re-judge prior labels, expand, one owner per shared capability, full-pass of the other ~210 design documents. **Cross-modal edge links (the whole of section 3 of CROSS_MODAL_EDGE_LINKS_AND_AUTO_RUN_2026-12-15.md)**: 67 declared cross-modal edge types link only to placeholder ref nodes inside one graph (22 self-loops, 11 never built); the host link hook has no caller and judges without content; nominators from stated evidence per modality pair -> yes/no judge -> typed edge in both containers' relationships -> CrossModalIndex; affinity rows for 13 missing modalities; executable chains.
K. Deployment: the /opt tarball is the production deployment, the AppImage only the UI client (no host, pipelines, assets or tools inside); stale 5-file tarball; tools/ unpackaged; compiled-in CARGO_MANIFEST_DIR path; relative data_dir. See DEPLOYMENT_WHICH_IS_TRUE_2026-12-15.md.
I. Chemistry beyond rings: stereocentres, donors / acceptors per atom, resonance / tautomer candidates (judged), reaction centres, pharmacophore, similarity edges (judged), conformer and spectra cross-modal links.
J. Hygiene: nanfix covered only the first float of a line with several fields; `ParsedMol.notes` capped at 50; the 500 x 500 coverage grid cap (chunk it); the second data store (below).

## 6. Decisions I made on the operator's "you decide" (veto welcome)
- **YOLO** is a tool for a modality: it nominates objects into the image graph to help the modality's decisions; its per-box score is kept as the detector's measured output under the name `detector_score`, never read as confidence, and a box that matters is confirmed by the yes/no judge. Not changed in code yet.
- **Auto-run of modality tools**: CORRECTED. The auto-run IS built (tools/affinity-runner: table rows run through the host's metered /mcp/call; off by default, every row autostart none). Decision: the table stays the registry, the runner stays the executor and goes only through tool routing / `/mcp/call`; what is missing is rows for 13 modalities, switching them on, executable chains, and the cross-modal LINK step. Full plan: CROSS_MODAL_EDGE_LINKS_AND_AUTO_RUN_2026-12-15.md.
- Whole-file samples only for downloads; sizes stated first.

## 7. Operator-only / environment
- The host was started from `target/release`, so it uses `target/release/zsei_data` (the second store), not `./zsei_data`. Restart from the repo root, or confirm the second store is the live one (then merge the 147 test graph files the measuring scripts once wrote into ./zsei_data are left as is).
- `ozone-studio doctor` passes (73 pipeline binaries). Pipelines build with tools/build_guarded.sh -j1 under a 2.5 GB cap; a memory-hungry model process (BitNet llama-cli) shares the machine.
- Nothing is pushed. EU sync only on the operator's go.

## Addendum — rebuild stretch and the tools doctrine (2026-12-15, later)
- **Operator allowed the pipelines to be rebuilt while the fork worked the UI/host edits.** `tools/calibration/rebuild_modalities.sh` (guarded, -j1, edited crates first, one line per crate in /tmp/ozone-rebuild.txt, compiler errors in /tmp/ozone-rebuild.txt.<crate>.err). First results: eeg 23, BCI 33, math 35, 3D 64, CAD 46, audio 44 tests pass and build; proteomics failed to compile once (peptide score f32 vs f64, fixed, c.f. commit 5e39a3b) and chemistry's two new Crippen tests failed (bare `a`/`A` wildcard in SMARTS, fixed); both are re-tested after the loop.
- **Doctrine (operator):** tools do not define a modality (pipeline + graph + extensions do); MCP/research tools are extended capabilities and are NOT trusted from the start (vet, autostart none, output nominates, judges decide, disagreement recorded). In the affinity table doctrine, the master prompt (section 5) and memory `feedback_tools_are_guests_not_the_modality`.
- **Affinity table:** 29 rows (13 added: eeg, BCI, radar, sonar, thermal, IMU, haptic, hyperspectral, electromagnetic, depth, control, biology, sound). Only tools that exist; 21 runnable, 11 listed-not-run (value from the nominator step, or not an image); `candidate_tools_not_built` per row.
- **Cross-modal step B built (edited):** `graph_crosslink` judge (call site 174).
- **New edits, uncompiled:** pepXML reader (real OpenMS file downloaded through the gate), BCI component nodes, 3D typed lists, code/depth/proteomics/thermal typed lists. Node-type catalogue: 605 declared / 188 never built (146 are text's model-built grammar types).
- **Fork finished its second pass** (cbbe209): run_state completed/failed, span_out from every caller, AMT built/branch_added with ids, host-side construction events for every modality, pipeline_location forwarded, per-engine choreography for code/CAD/3D, living AMT tree, gate arch, scoped feed. Edited, UI type-checks, Rust uncompiled.
- **Next in order:** finish the pipeline loop and fix what it reports; re-test proteomics and chemistry; then the HOST build (`tools/build_guarded.sh . build --release --offline`, then its tests incl. the wire-contract test in src/graph_events.rs); then the UI (`npm ci && npm run typecheck`); the operator restarts the host from the repo root; then run the call sites that need a host (judges 161-174) and pass 2.

## Addendum 2 — full state at the end of the rebuild stretch (2026-12-15, afternoon)
- **Pipelines:** every modality crate builds and passes its tests on the rebuilt binaries (eeg 23, BCI 33, math 35, 3D 64, CAD 46, audio 44, control 53, dna 38, electromagnetic 40, geospatial 57, hyperspectral 65, kinematics 36, radar 34, sonar 27, sound 42, biology 48, code 51, depth 53, haptic 37, image 33, IMU 42, network 46, text 77, thermal 35, uidocument 70, video 17, chemistry 45, proteomics 55). The chemistry table fix (two Crippen H2 rows) was made AFTER that run, so chemistry needs a re-test and the sweep again.
- **Host:** the host build was started at 12:51 (guarded, -j1) behind the proteomics re-test; git status is clean, all edits (mine and the fork's) are committed; result in /tmp/ozone-host-build.txt. Not restarted: the operator's host (pid 5853, started from target/release) still runs its old binary and a second data store; restart from the REPO ROOT is the operator's.
- **Recalibration (findings doc):** GSM8K 4,282 / 4,282 (harness fault fixed), sonar Sv offsets 0.000 / 0.000 / 1.249 dB, radar, EEG vs scipy 8e-8, geospatial 314 / 314 neighbours, haptic 0 / 51 differ, hold. Open: thermal consistent +0.07..+0.26 K, whistle tracker 0 % on SCW6070, South Africa perimeter 0.111 relative.
- **Crippen:** 4,837 / 4,999 equal on the first sweep; cause found (RDKit's data file vs its compiled table; aromatic N-H hydrogen typed as alcohol H); corrected rows reproduce RDKit's compiled logP on 4,991 / 4,991 in an independent emulation; NOT verified against the paper (open, pass 2).
- **Models:** the host is healthy (uptime 4h10m, 0 active tasks, no held calls). BitNet runs as designed (CPU, 4,096 context, correct model path) but a ~3.5k-token duplicate-code judge call had used 21 CPU-minutes after 11 minutes; its judge accuracy is UNMEASURED. An openrouter/free call was in flight; the live log goes to the operator's terminal (pts/1), the host.log file in target/release is from 2026-11-09, so OpenRouter quota state is unknown to me (the old log shows free-model per-day 429s).
- **Doctrine added this stretch:** tools are guests (nominate, judges decide); be wary (2b); the goal is to be right, not to match; judges measured on known-answer sets; three-pass protocol (3b); recalibration lessons (3c); docs now / compaction later, done by the orchestrator / meta loop with the RE MCP as a source of insight (7b); how to update the master prompt (9).
- **Next, in order:** host build result -> host tests (wire-contract) -> UI typecheck -> chemistry re-test + Crippen sweep -> operator restarts host from the repo root -> Pass 2 starts with the known-answer measurement of every judge site (BitNet included), then the call sites 161-174, the 64 relations, the cross-modal links.
