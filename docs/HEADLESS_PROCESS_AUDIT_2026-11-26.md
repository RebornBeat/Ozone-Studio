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
