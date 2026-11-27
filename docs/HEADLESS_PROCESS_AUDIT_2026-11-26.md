# HeadlessProcess audit: every operation, every modality crate (2026-11-26)

**Found while making StreamToUI real.** `HeadlessProcess { graph_id, operations }` applies a list of operations to a stored graph and reported `success: true` for all of them. The inventory below (mechanical, per op) classifies each body:
- **EMPTY:** `{ /* … */ }`, did nothing.
- **NOTE-ONLY:** pushes a version note claiming the work ("Stability re-analyzed headless") and changes nothing else.
- **FABRICATED-SELF-LOOP:** a "cross-link to another modality" that wrote an edge from each node to ITSELF, i.e. a false relationship saved into the graph.
- **SOMETHING:** does real-looking work; still to be read op by op.

## Fixed 2026-11-26 (EDITED)
EMPTY and FABRICATED-SELF-LOOP ops in biology, hyperspectral, proteomics, radar, sonar and thermal:
- each now pushes a named reason to `not_done`;
- the call returns `success: false` with `error` listing every op that did nothing;
- ops that do work still apply;
- the self-loop writes are REMOVED.

**Real cross-linking** needs a matching key between the graphs (gene / protein / compound / location identifiers). That is the relationship-emission work (K17, the CROSS class of the K16 triage), not a per-crate stub.

**Stored data check:** 172 graph files were scanned. None has edges from these ops; they never ran.

**Two self-loop edges DO exist**, from other producers, and are recorded for review:
- `bci_graph_1790732863163279061`: `ExtendedFromEEGGraph` (1);
- `cad_graph_1790724944603334182`: `ParametricGeneratesMesh` (1).

## Also fixed 2026-11-26 (EDITED): the 13 NOTE-ONLY ops
IMU RerunAHRS / ReclassifyMotion; biology ClusterCellTypes / InferSignalingPaths; control ReanalyzeStability / RetunePID / ResimulateStep; hyperspectral ComputeAllIndices / UpdateMaterialMap; network RefreshHostInventory / DetectSegmentation / ExportTopologyFile; thermal UpdateEmissivity.

The stored graphs hold RESULTS, not the source data or model these need. Checked for control: nodes carry is_stable / margins / kp-ki-kd, not plant coefficients, while the real `routh_hurwitz` / `simulate_lti` / TunePID take the system. So each op is now an honest `not_done` naming the real action to run with the source; the version note that claimed the work is gone.

## Still to review op by op (the salvage rule: read each, make real where data allows, otherwise honest)
- **NOTE-ONLY ops:**
  - IMU: RerunAHRS, ReclassifyMotion;
  - biology: ClusterCellTypes, InferSignalingPaths;
  - control: ReanalyzeStability, RetunePID, ResimulateStep;
  - hyperspectral: ComputeAllIndices, UpdateMaterialMap;
  - network: RefreshHostInventory, DetectSegmentation, ExportTopologyFile;
  - thermal: UpdateEmissivity.
  - Many have a REAL analysis action elsewhere in the same crate; the fix is to call it.
- **SOMETHING ops:** read each.
- **Crates whose arm syntax the scan did not parse** (3D, BCI, CAD, depth, geospatial, kinematics, sound): read by hand.

## Inventory (generated)
```
== 3D (0 ops, 62 lines)
== BCI (0 ops, 98 lines)
== CAD (0 ops, 30 lines)
== IMU (5 ops, 67 lines)
  RerunAHRS                          NOTE-ONLY
  RecomputeTrajectory                SOMETHING (read)
  ReclassifyMotion                   NOTE-ONLY
  CrossLinkToGeo                     SOMETHING (read)
  CrossLinkToKinematics              SOMETHING (read)
== biology (8 ops, 67 lines)
  RunPathwayEnrichment               SOMETHING (read)
  ClusterCellTypes                   NOTE-ONLY
  InferSignalingPaths                NOTE-ONLY
  CrossLinkToGenomics                FABRICATED-SELF-LOOP
  CrossLinkToProteomics              FABRICATED-SELF-LOOP
  CrossLinkToChemistry               FABRICATED-SELF-LOOP
  ComputeBiodiversity                SOMETHING (read)
  ExportNetworkFile                  SOMETHING (read)
== control (6 ops, 48 lines)
  ReanalyzeStability                 NOTE-ONLY
  RetunePID                          NOTE-ONLY
  ResimulateStep                     NOTE-ONLY
  CrossLinkToKinematics              SOMETHING (read)
  CrossLinkToIMU                     SOMETHING (read)
  ExportToMatlab                     SOMETHING (read)
== depth (0 ops, 40 lines)
== electromagnetic (5 ops, 209 lines)
  ReClassifySignals                  SOMETHING (read)
  ReLocalizeEmitters                 SOMETHING (read)
  ComputeInterference                SOMETHING (read)
  UpdateCoverage                     SOMETHING (read)
  CrossLinkToGeo                     SOMETHING (read)
== geospatial (0 ops, 83 lines)
== haptic (5 ops, 33 lines)
  ReClassifyTexture                  SOMETHING (read)
  ReComputeCompliance                SOMETHING (read)
  CrossLinkTo3D                      SOMETHING (read)
  CrossLinkToControl                 SOMETHING (read)
  DetectAllSlipEvents                SOMETHING (read)
== hyperspectral (6 ops, 57 lines)
  ComputeAllIndices                  NOTE-ONLY
  UpdateMaterialMap                  NOTE-ONLY
  CrossValidateWithChemistry         FABRICATED-SELF-LOOP
  CrossValidateWithRadar             FABRICATED-SELF-LOOP
  ExportMaterialReport               SOMETHING (read)
  RefineAnomalyDetection             SOMETHING (read)
== kinematics (0 ops, 60 lines)
== network (8 ops, 127 lines)
  RefreshHostInventory               NOTE-ONLY
  RecomputePaths                     SOMETHING (read)
  CrossLinkToGeo                     SOMETHING (read)
  CrossLinkToEM                      SOMETHING (read)
  CrossLinkTo3D                      SOMETHING (read)
  DetectSegmentation                 NOTE-ONLY
  ComputeResilienceMetrics           SOMETHING (read)
  ExportTopologyFile                 NOTE-ONLY
== proteomics (6 ops, 28 lines)
  RebuildPPINetwork                  EMPTY
  RecomputeDifferentialExpression    EMPTY
  EnrichPathways                     EMPTY
  CrossLinkToDNA                     FABRICATED-SELF-LOOP
  CrossLinkToChemistry               FABRICATED-SELF-LOOP
  ExportInteractions                 EMPTY
== radar (5 ops, 48 lines)
  ExportTargets                      EMPTY
  UpdateTrack                        EMPTY
  ReprocessPulse                     EMPTY
  RefineWeatherCells                 EMPTY
  CrossMatchWith3D                   SOMETHING (read)
== sonar (5 ops, 19 lines)
  ExportBathymetry                   EMPTY
  BuildMosaic                        EMPTY
  RefineTargetClassification         EMPTY
  CrossMatchWithBiology              FABRICATED-SELF-LOOP
  UpdatePropagationModel             EMPTY
== sound (0 ops, 33 lines)
== thermal (6 ops, 43 lines)
  RecomputeAnomalies                 SOMETHING (read)
  UpdateEmissivity                   NOTE-ONLY
  CrossLinkWithVisible               SOMETHING (read)
  ExportHotspotReport                EMPTY
  ComputeHeatBalance                 SOMETHING (read)
  CrossValidateWithHSI               FABRICATED-SELF-LOOP
```

## Second pass 2026-11-26 (EDITED): every crate, one transformer (`headless_fix.py`, kept in this doc's history)
A full parse of every HeadlessProcess arm. My first scan had marked many ops "SOMETHING"; they were self-loops or empty. Rules:
- **SELF-LOOP** (an edge from a node to itself): `not_done`.
  - These wrote a "cross-modal" or derived relationship on every node of a type WITHOUT checking anything in the other graph.
  - Some carried the target graph id in the edge properties. That is still an unverified claim (e.g. "every protein's coding sequence is in DNA graph X"), so it is treated the same, and the 9 converted in the first pass follow the same rule.
  - The real version is evidence-based matching: K17 emission, the CROSS class of the K16 triage.
- **EMPTY / comment-only:** `not_done`.
- **NOTE-ONLY** (a version note claiming the work): `not_done`. The stored graph holds results, not the source data.
- **`_ => {}`** (silently ignored ops): `other => not_done("{other:?}: not implemented")`.
- **Anything else:** untouched, to be read op by op. Remaining "real-looking" ops: biology RunPathwayEnrichment / ComputeBiodiversity; electromagnetic ReClassifySignals / ReLocalizeEmitters / ComputeInterference / UpdateCoverage; haptic (none left); IMU / network / control exports; network ComputeResilienceMetrics; thermal CrossLinkWithVisible; …

**Producer of a stored self-loop found:** CAD `TessellateAll` wrote `ParametricGeneratesMesh` self-edges. That is the edge in `cad_graph_1790724944603334182`. It is now made honest. The stored edge stays (no data is deleted without review); it is recorded here.

Applied:
```
('3D', [('CrossFuseRadar', 'SELF-LOOP'), ('ExportToFormat', 'EMPTY'), ('SolveIK', 'EMPTY'), ('_', 'CATCH-ALL')])
('BCI', [('CrossLinkToControlSystem', 'SELF-LOOP'), ('CrossLinkToKinematics', 'SELF-LOOP'), ('ExportCommandsToROS', 'EMPTY'), ('ReDecodeAllEpochs', 'NOTE-ONLY'), ('RecomputeCognitiveStates', 'NOTE-ONLY'), ('UpdateDecoderFromNewTrials', 'NOTE-ONLY')])
('CAD', [('CrossLinkTo3D', 'SELF-LOOP'), ('GenerateBOM', 'EMPTY'), ('RebuildAllFeatures', 'NOTE-ONLY'), ('TessellateAll', 'SELF-LOOP'), ('_', 'CATCH-ALL')])
('IMU', [('CrossLinkToGeo', 'SELF-LOOP'), ('CrossLinkToKinematics', 'SELF-LOOP'), ('RecomputeTrajectory', 'NOTE-ONLY')])
('biology', [('ExportNetworkFile', 'EMPTY')])
('control', [('CrossLinkToIMU', 'SELF-LOOP'), ('CrossLinkToKinematics', 'SELF-LOOP')])
('depth', [('ComputeNormals', 'NOTE-ONLY'), ('CrossRegisterWith3D', 'SELF-LOOP'), ('ExportMesh', 'EMPTY'), ('ExtractPlanes', 'NOTE-ONLY'), ('FuseWithDepth', 'SELF-LOOP'), ('ReconstructMesh', 'NOTE-ONLY'), ('SegmentClusters', 'NOTE-ONLY')])
('electromagnetic', [('CrossLinkToGeo', 'SELF-LOOP')])
('geospatial', [('AnnotateFromText', 'SELF-LOOP'), ('BuildRoutingGraph', 'NOTE-ONLY'), ('ComputeAllElevationProfiles', 'NOTE-ONLY'), ('ExportLayer', 'NOTE-ONLY'), ('RebuildSpatialIndex', 'NOTE-ONLY')])
('haptic', [('CrossLinkTo3D', 'SELF-LOOP'), ('CrossLinkToControl', 'SELF-LOOP'), ('DetectAllSlipEvents', 'EMPTY'), ('ReClassifyTexture', 'EMPTY'), ('ReComputeCompliance', 'EMPTY')])
('hyperspectral', [('ExportMaterialReport', 'EMPTY'), ('RefineAnomalyDetection', 'EMPTY')])
('kinematics', [('ComputeAllFK', 'NOTE-ONLY'), ('ComputeWorkspaceAll', 'NOTE-ONLY'), ('DetectAllSingularities', 'NOTE-ONLY'), ('ExportMJCF', 'EMPTY'), ('ExportURDF', 'EMPTY'), ('SyncWith3D', 'SELF-LOOP'), ('SyncWithControl', 'SELF-LOOP')])
('network', [('CrossLinkTo3D', 'SELF-LOOP'), ('CrossLinkToEM', 'SELF-LOOP'), ('CrossLinkToGeo', 'SELF-LOOP'), ('RecomputePaths', 'NOTE-ONLY')])
('proteomics', 'no change')
('radar', [('CrossMatchWith3D', 'SELF-LOOP')])
('sonar', 'no change')
('sound', [('CrossLinkToBiology', 'SELF-LOOP'), ('CrossLinkToGeo', 'SELF-LOOP'), ('ExtractAllSignatures', 'NOTE-ONLY'), ('ReRunSpeciesID', 'NOTE-ONLY'), ('_', 'CATCH-ALL')])
('thermal', [('ComputeHeatBalance', 'NOTE-ONLY'), ('RecomputeAnomalies', 'NOTE-ONLY')])
```

## Fake-success sweep, round 2 (2026-11-27; EDITED)
**Export arms.** These 13 reported `success: true` with a `/tmp/...` export path and NEVER wrote the file. They are now honest refusals. **OPEN:** real writers per format, as 3D / sound / network / control have.
- kinematics `ExportControl`;
- depth, haptic, geospatial, thermal, biology, sonar, IMU, BCI, hyperspectral, proteomics `ExportProduct`;
- CAD `ExportPart` and `ExportDrawing`.

Radar and EM were already honest.

**Other fake successes found and refused:**
- **CAD `TessellateToMesh`:** a face count of 100 or 50 was invented, the vertex / triangle counts were derived from it, and the mesh path was never written. General tessellation is C5b.
- **hyperspectral `ClassifyLandCover`:** a 1×1 `[[0]]` class map, with 5 classes invented when there were no training samples.
- **kinematics `From3D` / `FromCAD`:** the `_ =>` catch-all returned empty joints and links as success.
- **Query catch-alls in 7 crates** (dna, image, audio, video, math, chemistry, eeg): `_ => (vec![], vec![])` returned ZERO matches as a success for an unimplemented query type. Now an error. The default query `limit` of 100 is removed (no default cap).

**Default caps removed:**
- audio / sound `Describe` measured 5 windows by default and at most 200, even when every window was asked for. Now every window by default.
- task_manager `GetLogs` and host `get_logs` returned the last 100 logs with no total.
- **Recorded:** the host API paging defaults (`/chat` 500, 100, tasks 50, activity 100) are paging WITH totals or offsets, so they stay; CONSCIOUSNESS default limits (10 / 20 / 50) are left for the consciousness pass (last).
- **geospatial (same sweep):**
  - **TerrainAnalysis:** invented a 100×100 raster, min 0 / max 90 / mean 15. Now REFUSED.
  - **Overlay:** created an EMPTY graph for every operation. Now REFUSED.
  - **CoverageAnalysis:**
    - by time it drew a circle from assumed speeds; with no limit it used an invented 5000 m. Both are REFUSED.
    - a STATED distance gives a straight-line buffer, labelled as such (no network).
- **Graph LOADERS (`get_graph`), same sweep:**
  - **chemistry and EEG:** returned an EMPTY graph with invented fields for ANY id (EEG: a 300 s / 256 Hz / 19-channel recording). Every action that loads a graph worked on nothing. They now load the persisted sidecar.
  - **audio and video:** invented the source (hash `hash_<id>`, 10 s / 44 100 Hz / WAV, 60 s / 1920×1080 / 30 fps / MP4), project 1 and "now" timestamps. They also silently replaced nodes / edges that failed to parse with an empty list.
  - **image:** invented the name, project and timestamps.
  - **Now:** each persist stores name / project / source (or recording_info) / metadata / timestamps; each loader reads them and errors on a node / edge parse failure. An older sidecar gives STATED unknowns, never invented values.
- **Model replies, same sweep (confetti doctrine):**
  - **Was:** `extract_json_array` / `extract_json_object` in 18 modality crates (plus control's `_static`) returned "[]" / "{}" when a reply had no JSON. The 58 callers then `unwrap_or_default()`-ed, so an unreadable reply was an EMPTY result with no trace.
  - **Now:** they go through `shared/llm_review.rs`. Every reply with no bracket pair, or with invalid bracketed JSON, is appended WHOLE to `zsei_data/llm_unparsed_review.jsonl` (crate, expected kind, reason). Callers keep their shape.
  - Call failures were already captured (`capture::capture_zero_shot_call`); `max_tokens` is already a hint, not a cap (prompt pipeline).
  - **OPEN:** the review / refinement loop must READ `llm_unparsed_review.jsonl` (wire a reader); a retry-on-unreadable policy (the strength-N loop) per call site.
- **geospatial ExportProduct: REAL (2026-11-27).**
  - **Formats:** GeoJSON, CSV points, GPX (tracks with times, waypoints), KML (point / line / polygon with holes), written to `<data>/exports/`. Nodes with no exportable geometry for the format are listed in `error` (the file is still written). Other formats are refused.
  - **Root fix found on the way:** region polygons (with holes), route lines and trajectory tracks (with timestamps) were STRIPPED when the graph was built (only bbox + centroid were kept). Now stored on the node as `attributes.geometry` / `timestamps`.
