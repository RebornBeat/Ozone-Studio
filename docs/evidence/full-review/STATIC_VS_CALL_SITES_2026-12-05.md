# Static vs call sites — review, and the live fake-success register (2026-12-05, ZCode)

**Why this document exists.** Before continuing the "make it real" work, the operator asked for a full review of what is *defined* against what is actually *called*, and of how Claude Code (CC) added call sites, so that new ones follow the same pattern. This is that review, plus the register of action arms that still report success without doing the named work.

**Nothing in this document was compiled or run.** Every count is a text scan of the tracked sources at commit `44702d8` (plus the edits of this session, uncommitted when noted). Every verdict in the register comes from reading the arm and is backed by a quoted line. Limits of the method are stated in §0.

---

## 0. How it was measured

| # | Question | Method | What it cannot see |
|---|---|---|---|
| 1 | Which pipeline actions have a caller? | For each of the 27 modality pipelines, the enum the production dispatcher matches (`match input {` / `match input.action {` inside `execute`); every variant searched as a bare word across all tracked source (`src/`, `ui/`, `assets/`, `shared/`, `tools/`, `tests/`, `scripts/`, `proto/`; docs, build outputs and data dirs excluded). A site is **call-shaped** when the quoted name sits in a payload, a routing table or an action position. | A name built at run time from parts. |
| 2 | Which functions are never called? | Every `fn` defined outside `#[cfg(test)]` blocks and `#[test]` functions, searched by name in its own unit (a pipeline crate, or the host's `src/` + `tests/`) and in every unit that pulls the file in through `#[path]` / `include!`. Comment lines are not references; a name that occurs inside a string or attribute (for example a serde default) counts as referenced. | Trait methods reached only through a renamed trait object; macro-generated callers. |
| 3 | Which host routes have a client? | Every `.route("path", method(handler))` in `src/`, the path searched in `ui/`, `tools/`, the pipeline crates and `scripts/`. | External callers (curl, another machine, a walk's model). |
| 4 | Which arms say they did work they did not do? | Three text flags over every dispatcher arm: success with at most 4 code lines; a status word stated for the work; a `let name = …` the rest of the arm never names. Plus a stand-in scan (comments admitting a default / simplification, fixed labels placed in results, placeholder strings). **Every flagged arm was then read** (by me for the crates marked "read by ZCode", by a reading agent with a mandatory quoted line for the others; a 6-line sample of the agents' quotes was re-read and matched 6/6). | A stand-in that no comment, literal or dropped binding reveals. |

The scan scripts are not in the repository; they live in `/tmp/zc_scripts/` of this session. The method above is enough to rebuild them.

---

## 1. Pipeline actions vs call sites

**499 actions in 27 pipelines. 191 have a real caller. 308 do not** (155 are named nowhere outside their own pipeline; 83 only in comments or type names; 59 only as free-text labels inside blueprint files; 11 only in some other quoted structure).

| pipeline | actions | real caller (host / tools / file_link crate) | named only in blueprint labels or other structures | comment or type name only | named nowhere outside the pipeline |
|---|---|---|---|---|---|
| 3D | 26 | 8 | 2 | 6 | 10 |
| audio | 17 | 11 | 4 | 1 | 1 |
| BCI | 18 | 6 | 5 | 3 | 4 |
| biology | 20 | 9 | 3 | 3 | 5 |
| CAD | 24 | 6 | 2 | 2 | 14 |
| chemistry | 13 | 7 | 2 | 1 | 3 |
| code | 22 | 8 | 4 | 1 | 9 |
| control | 21 | 5 | 2 | 4 | 10 |
| depth | 19 | 5 | 3 | 5 | 6 |
| dna | 21 | 14 | 2 | 2 | 3 |
| eeg | 16 | 8 | 3 | 0 | 5 |
| electromagnetic | 17 | 5 | 2 | 4 | 6 |
| geospatial | 23 | 6 | 2 | 9 | 6 |
| haptic | 16 | 5 | 3 | 3 | 5 |
| hyperspectral | 20 | 7 | 2 | 4 | 7 |
| image | 11 | 7 | 2 | 1 | 1 |
| IMU | 19 | 6 | 3 | 4 | 6 |
| kinematics | 21 | 5 | 2 | 2 | 12 |
| math | 16 | 8 | 4 | 0 | 4 |
| network | 19 | 9 | 2 | 4 | 4 |
| proteomics | 22 | 9 | 4 | 4 | 5 |
| radar | 16 | 6 | 2 | 4 | 4 |
| sonar | 16 | 5 | 2 | 5 | 4 |
| sound | 18 | 6 | 2 | 3 | 7 |
| text | 19 | 7 | 2 | 2 | 8 |
| thermal | 15 | 5 | 2 | 4 | 4 |
| video | 14 | 8 | 2 | 2 | 2 |
| **all 27** | **499** | **191** | **70** | **83** | **155** |

**Three families have no caller in any pipeline** (verified by whole-word search of `src/`, `ui/`, `tools/` and the pipeline crates): `ExportProduct` (15 pipelines), `StreamToUI` (18), `HeadlessProcess` (18). `QueryGraph` and `GetGraph` have none either — the names that appear in `assets/blueprints/*.json` are free-text step labels on pipeline-9 steps, not calls.

**The 155 actions named nowhere** (179 distinct names across the 308 without a real caller; the most recurrent first): HeadlessProcess, StreamToUI, ExportProduct, DetectAnomalies, DetectEvents, BeamformArray, BuildSpatialIndex, ModelPropagation, PredictStructure, then one each — AnalyzeAnimation, AnalyzeAntennaPattern, AnalyzeAssembly, AnalyzeBiomechanics, AnalyzeCommunity, AnalyzeDrawing, AnalyzeForceTorque, AnalyzeGait, AnalyzeMassSpec, AnalyzeMaterials, AnalyzeMechanism, AnalyzePart, AnalyzePhysics, AnalyzeReaction, AnalyzeRepertoire, AnalyzeRig, AnalyzeSigMF, AnalyzeSpatialTranscriptomics, AnalyzeStability, AnalyzeTemporalTrend, AnalyzeToleranceChain, AnalyzeVibration, Annotate, ApplyModifier, AtmosphericCorrection, BakePhysics, BooleanOperation, BuildBathymetry, BuildRegulatoryNetwork, Calibrate, CalibrateDecoder, CheckInterference, CheckSingularities, ClassifyCellTypes, ClassifyClusters, ClassifyEcholocation, ClassifyLandCover, ClassifyMotion, ClassifySignature, ClassifyTexture, ClosedLoopUpdate, Compare, CompareMolecules, ComputeConnectivity, ComputeContactGeometry, ComputeCoverage, ComputeERP, ComputeEmissivity, ComputeHeatFlux, ComputeJacobian, ComputeLOD, ComputeMassProps, ComputeNormals, ComputeOccupancy, ComputePPINetwork, ComputeResilience, ComputeReverseDependencies, ComputeRoute, ComputeSpatialRelationships, ComputeSpectralIndex, ComputeVibration, ComputeWorkspace, CoverageAnalysis, DecodeMotorImagery, DecomposeCall, DesignController, DesignLQR, DesignMPC, DetectChanges, DetectInterference, DetectScenes, DetectSignals, DetectSlip, DetectSoundEvents, Diarize, DiscoverNetwork, DockLigand, EstimateCognitiveState, EstimateDoA, EstimateJointAngle, EstimateTrajectory, EvaluateFeature, ExportAssembly, ExportDrawing, ExportForKinematics, ExportPart, ExportScene, ExportToControl, ExtractBands, ExtractClip, ExtractEpochs, ExtractFrame, ExtractPlaceReferences, ExtractPlanes, ExtractRegion, ExtractSSVEP, ExtractSegment, ExtractSignatures, FinalizeProvisional, FindMotifs, FindSubstructure, FindVariants, FormSARImage, FormSASImage, ForwardKinematics, FrequencyResponse, FuseFrames, FuseMultiIMU, FusePointCloud, FuseWithVisible, GenerateBOM, GenerateCommand, Geocode, GeocodeReferences, GetDependencyGraph, GetGraphWithProvisional, IdentifyMaterial, IdentifySpecies, IdentifySystem, ImportFrom3D, ImportFromCAD, InverseKinematics, JudgeRelations, MapChemistry, MapPathways, ModelCompliance, NominateAndJudge, Overlay, ParseBuildLog, ParsePython, PathAnalysis, PathwayEnrichment, PlanTrajectory, PredictProperties, ProcessPing, ProcessPulse, ProcessWeather, ReadMatCube, ReconstructMesh, ReconstructScene, Register, ResolveCrossFileCalls, ReverseGeocode, RollbackProvisional, RunAHRS, RunSimulation, Segment, SegmentNetwork, SimulateResponse, SolveConstraints, SortSpikes, SpatialQuery, StageSleep, StateSpaceToTransferFunction, StepSimulation, StructuralAlignment, SuggestMethodologies, TemporalChange, TerrainAnalysis, TessellateToMesh, TrackObjects, TrackTargets, Transcribe, TransferFunctionToStateSpace, TransformCoordinates, TranslateFrame, TunePID, UnmixPixel, Verify.

---

## 2. Who actually calls the pipelines

### 2.1 The host (verified by direct search; about 30 distinct action names)

| Trigger | Where the call is made | Actions sent | Switch (default) |
|---|---|---|---|
| File link, file change, boot sweep, `POST /graph/file` | `src/orchestrator/graph_on_link.rs:651` (analysis) and `:668` (graph) | the file reader for the pipeline (`Analyze` for image / audio / video / eeg / dna / depth / geospatial / proteomics / thermal / control; `AnalyzeScene`, `AnalyzeFile`, `AnalyzeChain`, `AnalyzeEnvi`, `AnalyzeMolecule`, `AnalyzeSequence`, `ParseExpression`), then `CreateGraph` | `OZONE_GRAPH_ON_LINK` (ON) |
| Same triggers, plus a walk's attached file | `src/orchestrator/specialist_readers.rs:28` (reader), `:50` (cross-reference), `:136` (graph) | the specialist table's readers (`ReadVcf`, `ReadGff`, `ReadSbml`, `ReadKgml`, `ReadGmt`, `ReadBioPax`, `ReadOrthoXml`, `ReadInteractions`, `ReadUniProt`, `ReadProteinGroups`, `ReadNetworkConfig`, `AnalyzeCapture`, `AnalyzeRoutingTopology`, `ReadRegulatoryNetwork`), `LinkToModality`, `CreateGraph` | none |
| A walk's attached file | `src/orchestrator/graphs.rs:774`, `:816`, `:894`, `:907`, `:923`, `:861` | the file reader, `CreateGraph`, specialists | none |
| Walk stage 4b, pass 1 | `src/orchestrator/graphs.rs:238`, `:280`, `:306` | `ParseExpression`, `Analyze`, `CreateGraph` | none |
| Walk stage 4b, pass 2 | `src/orchestrator/graphs.rs:350` (text) and `:378` (every other graph) | `TriggerSemanticHook` (`OnInferRelationships`) | none |
| Walk stage 4b, pass 3 | `src/orchestrator/graphs.rs:469`, `:491`, `:521` | `LinkToModality`, only for pairs in `MODALITIES_WITH_LINK_HANDLER` (`graphs.rs:71`) and only when `link_action_for` names a typed link | none |
| Every walk, prompt normalization | `src/orchestrator/mod.rs:2422`, `:2512` | text `Analyze`, `ReconstructFromChunks` | none |
| After every walk response | `src/orchestrator/chat_store.rs:321`, `:339` | text `Analyze`, `CreateGraph` | none |
| Voice Box self-hearing | `src/consciousness/voice_loop.rs:628` | audio `Identify` | none |
| After a code graph is created | `src/orchestrator/code_relations.rs:35`, `:99` | code `JudgeProjectRelations`, `JudgeRefactors` | `OZONE_CODE_RELATIONS_AUTO`, `OZONE_CODE_REFACTORS_AUTO` (ON) |
| A blueprint step (model-authored) | `src/orchestrator/stages.rs:3776` | any structured `args.action` except the graph-editing four | `OZONE_MODALITY_STEPS` (**OFF**); gates at `stages.rs:2273` and `:4402` |
| `POST /pipeline/execute` | `src/grpc/mod.rs:1631` → `src/lib.rs:1811` | whatever the caller sends; opt-in graphing of a returned analysis at `:1636` | session, jurisdiction gate, link guard |
| `POST /capture/ingest_image`, `/capture/ingest_uidocument`, `/ears/identify` | `src/grpc/mod.rs:3812` / `:3866`, `:4115`, `:7375` | image `Analyze` + `CreateGraph`; uidocument `Analyze`; audio `Identify` | operator session |
| After any modality call returns a graph | `src/pipeline/executor.rs:596` (added 2026-12-05) | graph derivation — no pipeline call | `OZONE_GRAPH_DERIVE` (ON) |

Payload flags added at the one seam every orchestrator call crosses (`src/orchestrator/adapters.rs:67–76`): `judge: true` for the judged reader actions and for `CreateGraph` of the judged pipelines (`OZONE_JUDGE_INJECT`, ON).

### 2.2 Tools (33 distinct action names, mostly by running the pipeline binary directly)

`tools/graph-mcp/autotool.py` and `tools/graph-mcp/extractors/*.py` run `target/pipelines/release/<crate>` with a JSON action on stdin: `MeasureFile`, `StudyMesh`, `GeoStudy`, `SequenceProperties`, `VisionStudy`, `Cinema`, `ReadNewick`, `AnalyzeStructureFile`, `ReadMesh`, `ArtStudy`, `StructureDocument`, `ReadEdgeList`, `ExprStudy`, `ParseRust`, `AnalyzeChain`, `AnalyzeMolecule`, `AnalyzeSequence`, `ReadRegulatoryNetwork`, `SignalWindows`, `ComputeTileZones`, `ReadKicadPcb`. `tools/shared/native_mat.py`: `ReadMat`. The registered modality servers add `Describe`, `AnalyzeMusic`, `Recognize`, `Measure`, `Align`, `IdentityKeys`, `SimilarityNeighbours`, `GenBankInfo`, `FindGene`, `Translate`, `Analyze` + `CreateGraph` (`tools/ears-mcp`, `visual-mcp`, `chemistry-mcp`, `code-mcp`, `dna-mcp`, `cad-mcp`). `tools/e2e/*.mjs` use `POST /pipeline/execute` instead.

**This path bypasses the host.** A direct binary call gets no judge injection, no kept supplied analysis, no derivation, no jurisdiction gate and no call span. The host knows these tools by port only (`src/mcp_supervisor.rs:102–168`). `tools/voicebox-presentation/*` scripts are registered nowhere.

`tools/graph-mcp/crosslink.mjs` (the cross-link rule that would write the reserved types `DescribedBy`, `SynchronizedWith`, `GeocodedFrom`, `FormsImageOf`, `GeoreferencedAt`, `SoundDescribes`, `MaterialFrom126`, `ExportsToMJCF`) is reachable only as the graph-mcp tool `graph_crosslink`; its own header says "NOT yet run", and nothing in `src/` calls it.

### 2.3 The second file→reader table (the `file_link` crate, pipeline 30)

`assets/pipelines/general/file_link/main.rs` has its own dispatch: `analyze_file` (`:991`) → `analyze_file_routed` (`:1013`) → `analyze_action_payload` → `invoke_modality_pipeline` (`:1029`), called from three places in that file (`:1205`, `:1286`, `:1572`). It sends `Analyze` (text, code, image, audio, video), `AnalyzeSequence`, `AnalyzeMolecule`, `AnalyzeMesh`, `AnalyzeFile`, `AnalyzeChain`, `AnalyzeEnvi`, `AnalyzeProof`, `Recognize` — an older overlap of the host's `file_reader::prepare` shapes, which cover more pipelines (proteomics, thermal, depth, geospatial, control, eeg). It also holds the only caller of `modality_ext::structure_needs_judgement` (`:996`). The host's orchestrator does not execute pipeline 30 (`"LinkFile"` appears in `src/` only in an allowlist, `src/grpc/mod.rs:3173`); it is reached through `POST /pipeline/execute`. **Not checked here, to verify live:** whether a file linked through the UI gets one graph (the host's worker) or two (worker + this crate's dispatch).

### 2.4 Blueprints and the UI

- **No shipped blueprint contains an executable modality step.** Across the 19 files in `assets/blueprints/`, every live step has `pipeline_id` 9 (86 steps) or 0 (2 provider steps) and `args: null`. The modality action names occur only in prose and in the `legacy_step_fields` provenance blocks.
- **The UI never sends a modality action.** All engine views under `ui/src/views/engines/` load the stored graph read-only through `POST /zsei/query` (`ui/src/graphViewData.ts`). There is no export, download or stream control for a graph anywhere in the UI. The one generic seam is `hostPost('/pipeline/execute', …)` in `ui/src/pipeline-ui.tsx:459`. `/graph/derive`, `/graph/file`, `/graph/index`, `/graph/hit`, `/pipeline/progress` and `/pipeline/cancel` are not called from the UI.

---

## 3. Functions defined, never called (text scan; the named ones were read)

**83 in the modality pipelines, 73 in the host, 2 in shared modules** have no non-test reference in any unit that can see them.

| Kind | Examples (verified by reading) |
|---|---|
| Legacy shims | `infer_semantic_relationships` in 18 crates — a wrapper that returns only the legacy pairs of `infer_semantic_relationships_validated`, which is the method the hook arm calls. Harmless. |
| Helpers of uncalled functions | `extract_json_object` in 13 crates. |
| **Model-judgment functions, real and windowed, with no caller** | biology `infer_pathway_interactions_llm` (`main.rs:1214`), `infer_disease_pathway_associations_llm` (`:1287`); network `identify_security_zones_llm` (`:1111`); radar `infer_target_classifications` (`:1153`), `infer_material_identities` (`:1307`); sonar `infer_target_classifications` (`:1048`), `identify_species_from_signatures` (`:1080`), `classify_sub_bottom_layers` (`:1194`); sound `infer_individual_identities` (`:1268`); hyperspectral `infer_chemical_components_from_analysis` (`:1237`); proteomics `predict_interaction_type` (`:1506`); haptic `identify_material_llm` (`:1100`); CAD `infer_feature_relationships` (`:1112`); 3D `infer_spatial_relationships` (`:1688`); geospatial `infer_geographic_relationships` (`:1208`). BCI `estimate_cognitive_states_llm` (`:1309`) is marked "do not wire" on purpose. |
| **Real algorithms with no caller** | CAD `compute_tolerance_stack` (`:1273` — the action re-implements it inline); depth `euclidean_cluster` (`:1299`); thermal `detect_anomalies_adaptive` (`:1176`); hyperspectral `compute_spectral_index_value` (`:1278`); math `extract_variable_introduction`, `extract_assumption_introduction`, `extract_discharge_step_refs`, `resolve_implicit_step_references`; text `reconstruct_context_at_token_limit` (`:9150`, public), `extract_strings_until_stable`; haptic `compute_totals`. |
| **The geospatial rule layer** | `geometry.rs`: `region_relations`, `point_region_relations`, `line_region_relations`, `line_line_relations`, `near_relations`, plus `transform_points`, `parse_geojson`, `geom_polyline`, `geom_bbox`, `bearing_deg`, `cell_count`. Only tests call them. The graph builder has its own exact code (K17 / F7, point-in-polygon, nearest) and emits the same relation kinds. Since 2026-12-05 the builder and the rule layer share the one contact rule (`contact_relation`). |
| Shared | `llm_review::record_call_failure` — included by 18 crates, called by none, although its module doc says call failures are "recorded the same way through `record_call_failure`". They are in fact recorded by `capture::capture_zero_shot_call` in `pipeline_zero_shot_calls.jsonl`; the doc overstates. `zsei_client::{hotness, embedding}`; `semantic_relations::zsei_relation_json` (tests only). |
| Host (73, not individually read) | `src/zsei/hooks.rs` (1,006 lines) is **not declared as a module anywhere** — never compiled; its role moved to the pipelines' `TriggerSemanticHook`. Others: the task-queue API (11 functions in `src/task/mod.rs`), registry helpers (10), consciousness-store getters (8), `erasure_plan` / `erasure_apply`, `link_walk_content`, `tool_context_for_step`, `persist_from_output`, `types/modality.rs` (`file_extensions`, `from_extension`, `from_pipeline_id`, `detect_modality`). |

---

## 4. Host routes vs clients

**147 routes registered; 97 named by the UI; 130 by the UI, tools, pipeline crates or scripts; 14 named by nothing in the repository:** `/vault/init`, `/vault/set`, `/vault/list`, `/vault/lease`, `/vault/redeem`, `/vault/reveal` (operator endpoints by design), `/pipeline/progress`, `/task/retry`, `/cross-modal-pairs`, `/devices/current`, `/devices/keys/profile`, `/ears/identify`, `/lexicon/languages`, `/network/revoke-peer`. `/ears/identify` does execute a pipeline (audio `Identify`) but has no client in the repository.

---

## 5. CC's call-site work, assessed

What CC added (Nov 26 → Dec 4), each at a seam that already existed:

| Seam | Call sites | Test | Switch |
|---|---|---|---|
| Specialist readers: `modality_ext::specialist_readers` table + `specialist_readers::run` | `graphs.rs:861` (walk's attached file), `graph_on_link.rs:563` (a file with no ordinary extractor), `:718` (after the ordinary graph) | `specialist_readers_are_additive_and_signature_based` (`file_reader.rs:415`); unit tests `specialist_readers.rs:151–160` | none |
| A returned analysis becomes a graph: `graph_returned_analysis` | `stages.rs:3780` (modality step), `grpc/mod.rs:1636` (`/pipeline/execute` with `data.create_graph`) | unit tests | opt-in on the route |
| Model-authored modality steps: `modality_step_allowed` | `stages.rs:2273` (validation), `:4402` (dispatch) | unit tests | `OZONE_MODALITY_STEPS` (OFF) |
| Judge flag: `adapters.rs` `JUDGED_ACTIONS` | one seam, every orchestrator call | — | `OZONE_JUDGE_INJECT` (ON) |

**What is good about it, and worth copying:** every call site sits at an existing seam rather than a new private path; each is additive and says so in an assertion (the ordinary route is kept); one table, read by one function; ambiguous extensions are decided by the file's own signature, with a binary guard; a failed reader is recorded on the ledger row and retried at the next trigger, never in a loop; automatic work defaults ON and is named by a switch, model-authored work defaults OFF; each routing change came with its assertion.

**Where it falls short:**
1. **Only file-driven and walk-driven seams exist.** There is no seam for work on an existing graph that a person or a model asks for later — export, stream, query, get, and every analysis. For those the only door is a hand-written `POST /pipeline/execute` or a blueprint step behind a switch that is off, with no shipped blueprint using it.
2. **The table is hand-maintained.** A reader can exist and be unreachable for days: `ReadRegulatoryNetwork` was real from 2026-12-03 and no file could reach it until 2026-12-05.
3. **Tools bypass the host** (§2.2), so the seam's guarantees do not hold for them.
4. **Two file→reader tables** overlap (§2.3).
5. **Nothing after `de7b906` (Dec 1) is compiled**, so none of these call sites has run.

---

## 6. The pattern to follow when a call site is needed

| The capability is… | The seam to use | Bring the test |
|---|---|---|
| a reader for a file format | `modality_ext.rs::specialist_readers` (extension when distinctive, else the file's signature; binary guard) and, if the payload is not `{path, project_id}`, a row in `specialist_readers::reader_action`; make sure the extension is accepted (`modality_for_extension`) or that the specialist is its extractor on the no-extractor route | assertions in `specialist_readers_are_additive_and_signature_based` and `every_accepted_extension_has_a_reader` (`file_reader.rs:382`, `:415`) |
| work that must follow a successful call every time | a post-execute hook in `src/pipeline/executor.rs` (the derivation hook of 2026-12-05, `:596`) or a payload flag at `adapters.rs:67` | unit test on the hook's own function (`graph_derive.rs`: `derive_graph_id_touches_only_that_graph_each_under_its_own_modality`) |
| something a model should call in a walk | a structured blueprint step (needs `OZONE_MODALITY_STEPS=1`) or an MCP tool; prefer routing the tool through the host so the seam applies | the step gate's unit tests |
| something a person should call | a host route beside the graph routes in `src/grpc/mod.rs:6263+` and a control in the graph inspector (`ui/src/graphkit/GraphNativeWorkspace.tsx:226–247`), or the existing generic `hostPost('/pipeline/execute')` at `ui/src/pipeline-ui.tsx:459` | route handler unit test; a row in `TEST_ROWS_PER_EDIT.md` |
| a named function that should be used | the arm that needs it — add the call, do not re-implement beside it | the function's own unit test |

Rules that hold at every seam: additive (nothing an existing route did is replaced); automatic work defaults ON behind a named switch, model-authored work defaults OFF; no invented values — an input the caller did not state is `None` with the reason, never a default; one labelled commit per batch, recorded before any build.

---

## 7. Live fake-success register

The November audit (CC, `docs/SALVAGE_LEDGER_2026-11-26.md`) removed unreachable fabricated bodies and made refusals honest. It did not target arms that **report success** on invented inputs, canned labels, dropped results or echoes. Those are below. Labels: **INVENTED** = computes on values not in the inputs or graph; **CANNED** = a fixed label as a result; **DROPPED** = computes a value the output never carries; **ECHO** = returns inputs or a count with a claim of work.

### 7.1 Salvage ledger, re-measured today

`docs/SALVAGE_LEDGER_2026-11-26.md` has 51 rows. Read row by row against today's code: **28 have a real path (8 of them from today's exporter batch, so 20 before), 23 still refuse honestly.** Nothing was lost: the deletion commit `a175220` was reverted 62 seconds later (`0c29a8b`).

Still refusing (23): 3D `RunSimulation`, `BakePhysics`; the generic `Analyze` of BCI, IMU, biology, electromagnetic, hyperspectral, network, radar, sonar, thermal; biology `BuildRegulatoryNetwork`; depth `ReconstructMesh`, `FuseFrames`, `ComputeNormals`; EEG `analyze_eeg`, `DetectEvents`, `ExtractBands`, `ComputeConnectivity`, `StageSleep`, `ComputeERP`; network `DiscoverNetwork`; proteomics `StructuralAlignment`. The six EEG refusals were listed in no document before today (the handoff generator now lists named refusal constants).

### 7.2 Register by crate

Every arm below was read line by line. Line numbers were measured at `44702d8` in `assets/pipelines/modalities/<crate>/main.rs` (in text and code they have moved since the real hooks landed). The last column names the build that closes the row (§9): **2** = the value is already computed, or no new input is needed — return it, apply it, or stop claiming it; **3** = real computation or model judgment on the supplied data or the stored graph; **4** = a call site or a wired function. Rows closed since the reading are marked REAL; the commit is in §7.3.

**Two families recur, measured by text search over all 27 pipelines (2026-12-05).**

- **The hook arm.** 18 pipelines dispatch `TriggerSemanticHook { graph_id, hook }`: 3D, BCI, biology, CAD, control, depth, electromagnetic, geospatial, haptic, hyperspectral, IMU, kinematics, network, proteomics, radar, sonar, sound, thermal. In **all 18**, `OnGraphCreated` does nothing but set the graph state to `SemanticEnriched` (1–3 code lines), while `OnInferRelationships` in the same arm already calls that crate's real, windowed model inference. In **17 of 18** `OnCrossModalityLink` writes a version note and no edge (hyperspectral's carries a failure path inside its 30 lines; re-read when edited). `OnEdgeCompletion` drops dangling edges (real). Two were read directly and differ from the pattern: **control's** `OnInferRelationships` (`:3164`) calls the legacy `infer_semantic_relationships` — pairs only, no validator, no kept rejections — where the other 17 call the validated one; **network's** whole hook arm is shaped differently (re-read when edited). The other 9 pipelines dispatch the hook differently: text and code are real since `0405552`; the hook refuses by name in audio, chemistry, dna, eeg, image, math, video (re-read before changing).
- **`QueryGraph::AGIActivity`** answers a fixed `{"is_active": false}` in all 18 pipelines that have the query — the same 18.

#### Engineering

| pipeline | action | label | line | what the arm does | build |
|---|---|---|---|---|---|
| kinematics | `AnalyzeGait` | INVENTED | 2386, 2391 | `cadence_steps_per_min: 60.0`; a fixed phase list; symmetry 1.0 (synthetic sources only, by design) | 3 |
| kinematics | `AnalyzeBiomechanics` | INVENTED | 2468, 2469, 2477–2483 | radius of gyration × 0.3; identity inertia tensor; canned muscle tables | 3 |
| kinematics | `ForwardKinematics` | INVENTED | 2527, 2542 | `a_mm: 100.0 // default link length`; every joint Revolute; manipulability computed and dropped | 3 |
| kinematics | `InverseKinematics` | INVENTED | 2569–2570 | the same invented chain | 3 |
| kinematics | `ComputeJacobian` | INVENTED | 2659 | `joint_{i}`, a = 100, every joint Revolute | 3 |
| kinematics | `PlanTrajectory` | INVENTED | 2696 | `p / 100.0 // simplified` (millimetres used as radians); velocity and effort zero; the graph it loads is unused | 3 |
| kinematics | `CheckSingularities` | INVENTED | 2726 | a = 100, α = π/2; graph unused | 3 |
| kinematics | `ComputeWorkspace` | INVENTED | 2778, 2820, 2821, 2825 | a = 150; `reachable_fraction: 0.8`; `dexterous_volume_mm3: vol * 0.3`; `min_reach_mm: max_reach * 0.1`; sweeps joint 0 only | 3 |
| kinematics | `UpdateGraph` | REAL (was ECHO) | 2868, 2938 | `UpdateEndEffectorPose`: the pose is never stored; `_ => { update_count += 1; }` — and more than the row said: SetJointVelocity was never handled (the catch-all counted it with nothing done), RemoveJoint counted a joint that was not there, and AppendToChain hung its nodes on a chain node it never looked for — closed in BUILD 2b (§7.3; edited, not compiled, not tested) | — |
| kinematics | hook `OnGraphCreated` | CANNED | 3105 | state set, no enrichment | 2 |
| CAD | `UpdateGraph` | REAL (was ECHO) | 2136, 2181 | `ModifyFeatureParameter`: no parameter modified; the catch-all counts — and more than the row said: AddConstraint and RemoveConstraint were never handled (the catch-all counted them), and a feature's parameters were only words in the node's text, so there was nothing to modify — closed in BUILD 2b (§7.3; edited, not compiled, not tested) | — |
| CAD | `EvaluateFeature` | REAL (was ECHO) | 2194 | `"status": "evaluated"` — and more than the row said: the node came back with the word evaluated and nothing was evaluated — closed in BUILD 2c part 1 — statically reviewed 2026-12-12 (§7.3; edited, not compiled, not tested) | — |
| CAD | `SolveConstraints` | REAL (was ECHO) | 2200 | `"solved"` — and more than the row said: every ConstrainedBy edge of the graph, in any assembly, was counted as solved — closed in BUILD 2c part 1 — statically reviewed 2026-12-12 (§7.3; edited, not compiled, not tested) | — |
| CAD | `ComputeMassProps` | INVENTED | 2208, 2213 | density `.unwrap_or(1000.0)`; `surface_area_mm2: 0.0`, centre of gravity at the origin; volume = the bounding box | 3 |
| CAD | `AnalyzeToleranceChain` | REAL (was DROPPED) | 2257 | `dimension_ids` never read; every tolerance node summed; a missing deviation is `unwrap_or(0.0)`; `compute_tolerance_stack` (`:1273`) exists and is not called — closed in BUILD 2a (§7.3; edited, not compiled, not tested) | — |
| CAD | `GenerateBOM` | INVENTED | 2285, 2288 | `PART-{n}`, revision "A", `quantity: 1`, `is_make: true`, `level: 0` | 3 |
| CAD | hook `OnGraphCreated` | CANNED | 2459 | state set, no enrichment | 2 |
| 3D | `AnalyzeMaterials` | REAL (was ECHO (disclosed)) | 2729 | returns the material list with a note that no analysis ran — and more than the row said: only the glTF parameters were copied; a graph material and a texture set were refused — closed in BUILD 2c part 1 — statically reviewed 2026-12-12 (§7.3; edited, not compiled, not tested) | — |
| 3D | `UpdateGraph` | REAL (was ECHO) | 2789, 2796 | `SetBonePose`: the transform is never applied; the catch-all counts — and more than the row said: UpdateMaterial, UpdatePhysicsState, SetShapeKey and AddConstraint were never handled (the catch-all counted them), and MoveObject left the location and the world box where they were — closed in BUILD 2b (§7.3; edited, not compiled, not tested) | — |
| 3D | `FusePointCloud` | REAL (was ECHO) | 3121, 3130 | the points are replaced by a content string holding their count; a canned edge type — and more than the row said: and a source with no edge type of its own was given the depth edge — closed in BUILD 2c part 1 — statically reviewed 2026-12-12 (§7.3; edited, not compiled, not tested) | — |
| 3D | hook `OnGraphCreated` | CANNED | 3142 | state set, no enrichment | 2 |
| control | `AnalyzeStability` | INVENTED | 2786, 2812, 2829 | with no transfer function and no state space in the input it answers `is_stable: false`, type `Unknown`, `success: true` | 2 |
| control | hook `OnGraphCreated` | CANNED | 3162 | state set, no enrichment | 2 |
| control | hook `OnInferRelationships` | DROPPED | 3164 | the legacy `infer_semantic_relationships`: no validator, no kept rejections | 2 |

Refusing by name (honest): kinematics `HeadlessProcess`; CAD `TessellateToMesh`, `ExportPart`, `ExportAssembly`, `ExportDrawing`; control `DesignMPC`.

#### Sensing

| pipeline | action | label | line | what the arm does | build |
|---|---|---|---|---|---|
| sonar | `ProcessPing` | INVENTED | 2044 | `bearing: 0.0`, `timestamp: 0.0` | 3 |
| sonar | `ClassifySignature` | CANNED + INVENTED | 2134, 2146 | a fixed class; `bandwidth_hz: freq_hz * 0.1` | 3 |
| sonar | `ModelPropagation` | INVENTED | 2155–2158 | 1500 m/s assumed; absorption `0.003·f/1000`; the inputs are not used | 3 |
| radar | `ProcessWeather` | INVENTED + CANNED | 2743–2753 | width 2.0, ZDR 0.5, ρhv 0.95 | 3 |
| radar | `QueryGraph` `WeatherCellsAbove` / `SARFeaturesInRegion` | REAL (was DROPPED) | 2828–2834, 2872–2876 | the reflectivity threshold and the bounds are never read — closed in BUILD 2a (§7.3; edited, not compiled, not tested) | — |
| electromagnetic | `EstimateDoA` | INVENTED | 2004, 2012 | "MUSIC (simplified)" is a phase ratio; element spacing 0.5 λ assumed; uncertainty 5.0 | 3 |
| electromagnetic | `ModelPropagation` | INVENTED | 2046, 2057, 2072–2073 | `hr = 1.5` assumed; P.528 replaced by a line; COST231 applied outside its range | 3 |
| electromagnetic | `AnalyzeAntennaPattern` | REAL (was DROPPED) | 2115 | `n_exp` unused (the synthesis itself is disclosed) — and more than the row said: the synthesis claimed the declared beamwidth and used the gain alone (every synthesised pattern was a 90° plain cosine), and the 3 dB measure spanned the whole circle for a main lobe at 0° — closed in BUILD 2a (§7.3; edited, not compiled, not tested) | — |
| electromagnetic | `DetectInterference` | INVENTED | 2174–2180 | an arbitrary target node; −100 dBm | 3 |
| electromagnetic | `ComputeCoverage` | INVENTED | 2288, 2296, 2320 | every named model silently reduces to free space | 3 |
| haptic | `ClassifyTexture` | INVENTED | 2397 | scan velocity 10 mm/s assumed | 3 |
| haptic | `ComputeContactGeometry` | REAL (was DROPPED) | 2466 | `object_compliance` never read — closed in BUILD 2a (§7.3; edited, not compiled, not tested) | — |
| haptic | `AnalyzeVibration` | REAL (was DROPPED) | 2508–2516 | the spectrum was returned; the RMS / peak / sample-rate block was computed and not — closed this session (§7.3) | — |
| haptic | `AnalyzeForceTorque` | INVENTED | 2534 | `duration: 0.0`, sample rate 1000 Hz | 3 |
| haptic | `DetectSlip` | INVENTED + CANNED | 1495, 1524–1526 | μ = 0.5 assumed; velocity × 50; a fixed slip type | 3 |
| thermal | `ComputeEmissivity` | INVENTED + DROPPED | 1947, 1953–1954 | ε = 0.95 assumed; an invented formula; `bb_power` unused | 3 |
| thermal | `DetectAnomalies` | INVENTED | 1972 | background 293.15 K assumed; `detect_anomalies_adaptive` (`:1176`) exists and is not called | 3 |
| thermal | `FuseWithVisible` | REAL (was ECHO) | 2045–2055 | no fusion — and more than the row said: the visible image was never read — closed in BUILD 2c part 1 — statically reviewed 2026-12-12 (§7.3; edited, not compiled, not tested) | — |
| thermal | `ComputeHeatFlux` | INVENTED | 2062–2063 | 300 K and 0.9 assumed | 3 |
| thermal | `HeadlessProcess` (`CrossLinkWithVisible`) | REAL (was ECHO) | 2225–2236 | a path is built, nothing is fused — and more than the row said: the visible image was never read — closed in BUILD 2c part 1 — statically reviewed 2026-12-12 (§7.3; edited, not compiled, not tested) | — |
| IMU | `RunAHRS` | INVENTED | 2239, 2245–2246, 2193–2194 | EKF and UKF are the Madgwick filter relabelled; constants | 3 |
| IMU | `ClassifyMotion` | INVENTED | 1180–1182 | a stride-length formula presented as a measurement | 3 |
| IMU | `DetectEvents` | INVENTED | 2403, 1211, 1216 | a fixed 0.25 s duration; a simplified strong-motion scale | 3 |
| IMU | `Calibrate` | INVENTED | 2614–2618, 2633, 2638 | scale factors 1.0 presented as a calibration; 25 °C | 3 |
| IMU | `EstimateJointAngle` | REAL (was INVENTED) | 2746 | `joint_0` whatever the input names — and more than the row said: it named the joint joint_0 whatever the input named and took the roll of a relative quaternion for the angle — closed in BUILD 2c part 2 — reviewed by ONE read-through of the coordinating agent, 2026-12-12 (§7.3; edited, not compiled, not tested) | — |

The hook rows of the sensing pipelines are the recurring family above: `OnGraphCreated` sets the state in all six (radar `:2905`, electromagnetic `:2411`, haptic, thermal, IMU, sonar), and `OnCrossModalityLink` writes a note only (radar `:2948`, electromagnetic `:2459`, haptic `:2651`, thermal `:2150`, IMU `:2860`, sonar `:2248`).

Refusing by name (honest): sonar `Analyze`, `HeadlessProcess`; radar `ProcessPulse`, `FormSARImage`, `HeadlessProcess`; the generic `Analyze` of electromagnetic, IMU, radar, thermal.

#### Science

| pipeline | action | label | line | what the arm does | build |
|---|---|---|---|---|---|
| biology | `AnalyzeSpatialTranscriptomics` | ECHO | 2693 | a graph is built from the description; the measurement is not read | 2 |
| biology | `AnalyzeCommunity` | REAL (was DROPPED) | 2738 | the `network_analysis` flag is ignored — closed in BUILD 2a (§7.3; edited, not compiled, not tested) | — |
| biology | `PathwayEnrichment` | REAL (was DROPPED) | 2679–2682 | the threshold is ignored — closed in BUILD 2a (§7.3; edited, not compiled, not tested) | — |
| biology | `QueryGraph` `CellTypesByTissue` / `SpeciesByHabitat` | REAL (was DROPPED) | 2798–2803 | the filter is ignored — closed in BUILD 2a (§7.3; edited, not compiled, not tested) | — |
| proteomics | `UpdateGraph` | REAL (was ECHO) | 2625, 2629 | nothing applied — and more than the row said: two of the six kinds of update added a bare node under the root and four did nothing, under a note that said N changes — closed in BUILD 2b (§7.3; edited, not compiled, not tested) | — |
| network | `PathAnalysis` | REAL (was ECHO) | 2672–2679 | one shortest path returned as both redundant and critical — and more than the row said: Dijkstra, Yen with the candidate set kept across rounds in a heap, the redundancy of each alternative and the criticality of each best-path link computed, and AllPaths with no count enumerating every loopless path; three defects of the first version corrected at review — closed in BUILD 2c part 2 — reviewed by ONE read-through of the coordinating agent, 2026-12-12 (§7.3; edited, not compiled, not tested) | — |
| network | `SegmentNetwork` | INVENTED | 2772–2773, 2787, 2798, 2843 | counts 0, type `Unknown`; a default segment for anything unmatched | 3 |
| depth | `ClassifyClusters` | REAL (was DROPPED) | 2199 | the model classification is computed and not returned — closed in BUILD 2a (§7.3; edited, not compiled, not tested) | — |
| depth | `DetectChanges` | REAL (was DROPPED) | 2224 | `changes` computed and not returned — closed in BUILD 2a (§7.3; edited, not compiled, not tested) | — |
| depth | `ExtractPlanes` | REAL (was INVENTED) | 2155 | centroid proxies used without a source path, with no basis note — and more than the row said: cluster centroids were fitted as planes — closed in BUILD 2c part 2 — reviewed by ONE read-through of the coordinating agent, 2026-12-12 (§7.3; edited, not compiled, not tested) | — |
| hyperspectral | `MapChemistry` | INVENTED | 2443–2447, 2451 | all-zero 1×1 maps; the graph is unused | 3 |
| hyperspectral | `DetectAnomalies` | ECHO | 2458, 2462, 2465 | echoes | 2 |
| hyperspectral | `AtmosphericCorrection` | ECHO | 2477 | `success: true` over "requested — NOT applied" | 2 |
| hyperspectral | `UnmixPixel` | INVENTED | 2349 | a spectral-angle proxy labelled FCLS; the method is unused | 2 |
| BCI | `DecodeMotorImagery` | INVENTED | 2293, 2372 | proxy formulas; `decoder_type` echoed | 3 |
| BCI | `ExtractP300` | REAL (was DROPPED) | 2462 | only the last response is returned — closed in BUILD 2a (§7.3; edited, not compiled, not tested) | — |
| BCI | `ExtractSSVEP` | INVENTED | 2504, 2524–2528 | channel selection never runs; fixed weights | 3 |
| BCI | `GenerateCommand` | INVENTED | 2795 | latency 20.0 ms, "typical" | 3 |
| eeg | `ExtractEpochs` | REAL (was ECHO) | 1633–1634, 1651 | the recording is never touched; empty epoch shells — and more than the row said: the recordings are read for every format the pipeline opens, each epoch cut from the recording own samples, with the baseline, the channel selection and the threshold as optional inputs — closed in BUILD 2c part 2 — reviewed by ONE read-through of the coordinating agent, 2026-12-12 (§7.3; edited, not compiled, not tested) | — |
| dna | `FindMotifs` | ECHO | 1467, 1506–1510 | `motif_db` never consulted; success with 0 matches | 2 |
| dna | `AnalyzeSequence` | INVENTED | 1331 | molecular weight 330 per nucleotide, approximate | 2 |

The hook rows of the science pipelines are the recurring family: `OnGraphCreated` sets the state and `OnCrossModalityLink` writes a note only (biology `:2877`, `:2899`; proteomics `:2858`, `:2879`; network `:2983`, `:3023`; depth `:2288`, `:2310`; hyperspectral `:2584`, `:2614`; BCI `:2882`, `:2926`).

Refusing by name (honest): the generic `Analyze` of BCI, biology, hyperspectral, network; biology `BuildRegulatoryNetwork`; depth `ReconstructMesh`, `FuseFrames`, `ComputeNormals`; hyperspectral `ComputeSpectralIndex`, `ClassifyLandCover`; eeg `analyze_eeg`, `DetectEvents`, `ExtractBands`, `ComputeConnectivity`, `StageSleep`, `ComputeERP`; network `DiscoverNetwork`; proteomics `PredictStructure`, `DockLigand`, `ComputePPINetwork`, `AnalyzeMassSpec` (formats other than the one read), `MapPathways`, `StructuralAlignment`. chemistry: no row.

#### Text and media

| pipeline | action | label | line | what the arm does | build |
|---|---|---|---|---|---|
| text | `CreateChunkGraph` | CANNED | 4783 | every sentence `SentenceType::Declarative` | 3 |
| text | `ExtractKeywords` | INVENTED | 4753 | `frequency: 1`; relevance taken from list position | 2 |
| text | `ExtractEntities` | INVENTED | 4834–4835 | offsets `unwrap_or(0)` | 2 |
| text | `TriggerSemanticHook` | REAL (was ECHO) | — | closed `0405552` | — |
| code | `SuggestMethodologies` | INVENTED | 3904 | relevance constants 0.95 / 0.9 / 0.8; pushes without a condition | 3 |
| code | `CheckConflicts` | REAL (was DROPPED) | — | looks for conflicts inside one proposal only — closed in BUILD 2a (§7.3; edited, not compiled, not tested) | — |
| code | `TriggerSemanticHook` | REAL (was ECHO) | — | closed `0405552` | — |
| math | `VerifyStep` | CANNED | 2823 | `ValidationStatus::Valid` for every assumption | 3 |
| math | `BuildScopeTree` | REAL (was DROPPED) | — | `_track_quantifiers` ignored; one global scope — closed in BUILD 2a (§7.3; edited, not compiled, not tested) | — |
| sound | `DetectSoundEvents` | CANNED | 2370, 2373, 2389 | `biotic = false` for every event | 3 |
| sound | `ReconstructScene` | INVENTED | 2489 | indices 0.73 / 0.61 / 0.45 hard-coded | 3 |
| sound | `ExtractSignatures` | INVENTED | 2515 | 200 ms, 20 kHz and one unit assumed | 3 |
| sound | `ClassifyEcholocation` | INVENTED | 2550–2551 | harmonics invented; amplitude 0.0 | 3 |
| sound | `AnalyzeRepertoire` | INVENTED | 2578 | stand-in values | 3 |
| geospatial | `UpdateGraph` | REAL (was ECHO) | 2445, 2451 | properties and trajectory points are not written; the notes say they were — and more than the row said: AddFeature kept a point and dropped a line, a polygon and every property of the feature, and MoveLocation left the geometry attribute and the text where they were — closed in BUILD 2b (§7.3; edited, not compiled, not tested) | — |
| geospatial | `ComputeRoute` | INVENTED | 2564, 2593 | speeds 1.4 / 4.0 / 13.9 assumed; length = the straight-line sum | 3 |

The hook rows of sound and geospatial are the recurring family (sound `:2657`, `:2678`; geospatial `:2816`, `:2837`).

Refusing by name (honest): math `AnalyzeProof`; geospatial `Overlay`; audio `Transcribe`, `Diarize`; video `TrackObjects`; the hook in audio, chemistry, dna, eeg, image, math, video. No row: audio, image, video, uidocument.

**Totals, counted from the tables above by script (2026-12-05; recounted by script 2026-12-12 after the eeg and network arms of BUILD 2c part 2, `scripts/register_close.py`):** 86 rows. By each row's first label: 43 INVENTED, 4 ECHO, 1 DROPPED (control hook `OnInferRelationships` (DROPPED)), 8 CANNED, 30 REAL (closed in the code and compiled and tested: none — the two hooks of `0405552`, haptic `AnalyzeVibration`, the twelve rows of BUILD 2a, the five `UpdateGraph` rows of BUILD 2b, the six rows of BUILD 2c part 1, reviewed 2026-12-12 after they were committed without one, and four rows of BUILD 2c part 2 reviewed by ONE read-through: IMU `EstimateJointAngle`, depth `ExtractPlanes`, eeg `ExtractEpochs`, network `PathAnalysis`). By the build that closes those still open: none in step 1 (BUILD 2), 14 in step 2 (BUILD 3), 42 in step 3. The two recurring families are stated once above, not repeated as rows: 18 `OnGraphCreated` arms (8 of which also have a row in the engineering tables), 17 `OnCrossModalityLink` arms and 18 `AGIActivity` answers, all step 1. 23 of the 27 pipelines have rows; audio, image, video and uidocument have none, and chemistry's only note is a hook that refuses by name. The scripts behind every count in this document are kept in `docs/evidence/full-review/scripts/` (its README lists each one; until 2026-12-06 they lived only in a session's `/tmp`).

### 7.3 Progress ledger — updated after every commit

Every row is EDITED, not compiled, not tested.

| batch | commit | rows closed |
|---|---|---|
| geospatial `Adjacent` emitted; derivation after every modality `CreateGraph`; UI edge data regenerated | `75d1c5e` | (not a register row: a relation that was named and never emitted) |
| `.grn` reaches `ReadRegulatoryNetwork` | `ec6a566` | (not a register row: a real reader that no file could reach) |
| plain views written by 8 pipelines' `ExportProduct` | `1a1f838` | — |
| one contact rule for geospatial | `44702d8` | — |
| BUILD 1 — the text and code `TriggerSemanticHook` | `0405552` | text hook, code hook |
| the capture commit | `cdcb5aa` | haptic `AnalyzeVibration`; the register, the build order, the supersede map, the finalized state, the four programs, the budgets against the uncapped ruling |
| BUILD W1 — a model call's reply is derived from the reading window (step 0, first half) | `cb345f2` | not register rows — §12.3: all 21 relation windows and the text hook send `semantic_relations::reply_budget_tokens()` (the window's reserve less the call's overhead: 2,180 tokens at an 8k window where 600–800 were sent; 7,872 at 32k; 32,448 at 131k), and the window packer keeps that reserve out of the input (`call_reserve_tokens`: a quarter of the window, never under the old 2,500 — the windows are unchanged at 8k). `window_batch` gained the reply-aware packer for the batch sites, which migrate next |
| BUILD W2 — every batch fits the reading window including its replies (step 0, second half) | `349c22e` | not register rows — §12.3: all 23 `window_batch` sites. 17 recursive sites pack with `first_batch_len_with_reply` (each item charged its prompt size and one answer of the shape its prompt requests — the answer measured on a representative row by the shared estimator, plus half as much again — and the real scaffold charged); 3 loop sites (IMU motion, hyperspectral absorption, BCI's unwired legacy estimator) pack with `batches_with_reply`; the geospatial text-span extraction and the two all-pairs plans (CAD, geospatial) keep the derived relation reserve free and charge the real scaffold. Every call sends the budget of its own batch. At the 20 per-item sites a reply that does not parse, or names nothing, for more than one item is split and asked again down to one item (the attempt is captured under the site's name); at the two relation plans an unusable reply is asked once more and, if still unusable, is said and kept as a rejected record — never "no relations" |
| BUILD W3 — the sites the packers never covered (step 0, third part) | `7bb2dbb` | not register rows — measured after W2 (`scan_unsized_sites.py`): 71 model calls in the modality pipelines carry a literal reply budget; 40 are yes/no or ≤ 20 tokens; 19 sent a list of items with no window sizing at all. Fixed here where they run today: depth `infer_plane_types_llm` (every plane in one prompt, a 300-token reply) and biology `classify_cell_types_llm` (every cluster in one prompt, 400 tokens, and only the first 5 marker genes of each cluster shown — all are shown now) both pack like the W2 sites; the text pipeline's cross-sentence site (its reach grew to a quarter of the window on Dec 1 while the reply stayed at 900) sends the derived budget and fits its source sentence to what the window leaves after the reply and the listed sentences; six single-answer sites send the derived budget instead of 50–300 tokens (control ×3, haptic texture, hyperspectral material name, sound species — a cut reply there became "Unknown" with success); the 3D scene classification sent only the first 5 object names — every name is sent now, in window-sized batches, with one merge call when there is more than one batch; a CAD feature node carried only its first 3 parameters — all are written. Left, by design, and named: the 9 uncalled model-judgment functions that send a list unsized (biology `infer_disease_pathway_associations_llm` with `.take(10)`, haptic `identify_material_llm`, hyperspectral `infer_chemical_components_from_analysis`, network `identify_security_zones_llm`, radar ×2, sonar ×3) — they get reply-fitting batches in the batch that gives each its caller; the BCI arms' `.take(2/3/6)` — they are BUILD 3 rows, rewritten there; and the text pipeline's 11 chunk-extraction sites with a fixed reply budget (W4, §12.3) |
| BUILD W4 — the text pipeline (step 0, fourth part) | `7691354` | not register rows — §12.3: the host asks the text pipeline for chunks of a quarter of the model's context (`src/orchestrator/mod.rs:2428`), so on a large-context model one chunk is tens of thousands of tokens while its extraction was asked in 100–2,000. All 12 literal reply budgets above 20 tokens in `text/main.rs` are now `semantic_relations::reply_budget_tokens()`; the 6 sites that fit their own chunk fit it behind `call_reserve_tokens()` instead of the same literal (the 4 yes/no validators keep their 20 tokens). The text pipeline's window is the READING window now (`active_window_tokens` read the base model's alone), and the host sizes its chunks by the reading window too (`ModelConfig::reading_window_tokens`). The one literal left in text and code is the 8-token entity-type call. Step 0 is closed: every model call in the 27 pipelines sizes what it shows and what it allows back from the reading model's window, except the 9 uncalled judgment functions named in the W3 row |
| BUILD 2a — dropped values returned and ignored inputs read (step 1, first part) | `902bf17` | closes 12 DROPPED rows, recounted by script (`register_close_2a.py`): every DROPPED row but control's `OnInferRelationships` hook, which is a 2d row. **Dropped values returned.** depth `ClassifyClusters` returns every cluster with its class (the model's classes were computed and dropped); depth `DetectChanges` computes both directions — Added and Removed — and returns every change (Added only, and none returned); BCI `ExtractP300` returns one response per measured epoch in `p300_responses` (the last one only), reads Pz when the epoch names it, and decides a detection against a DERIVED threshold — the median P300 amplitude of the epochs supplied — where it used a fixed 2.0 µV and also required the epoch's own target label, which is truth, not a detection; an epoch whose 250–500 ms window lies outside its samples is "not measured", never answered with 0.0. **Dropped inputs read.** CAD `AnalyzeToleranceChain` follows `dimension_ids` through `ToleratesFeature` edges and sums through the pipeline's own `compute_tolerance_stack`, which existed for it and was never called (it summed every tolerance node of the graph and counted a missing deviation as 0); haptic `ComputeContactGeometry` reads `object_compliance` (indentation = mean contact pressure × compliance; the object's contact radius a² / 2δ), takes the ellipse from pressure-weighted second moments, the polygon as the convex hull of the contact taxels and the edge contacts per array side, and answers an error when there is no contact (it answered the map's centre with a 0.01 mm ellipse, and its "curvature estimate" was the sensor's own radius); radar keeps the measured reflectivity and the pixel position as node data and `WeatherCellsAbove` / `SARFeaturesInRegion` filter by them; biology keeps the tissue and the habitat on the node and `CellTypesByTissue` / `SpeciesByHabitat` filter by them, `PathwayEnrichment` returns every judged pathway and names the unjudged (the threshold is a p-value / FDR level and none is computed here — said, not applied), and `AnalyzeCommunity` computes the co-occurrence network the input can carry (no feeding or competing interaction is inferred from counts); math `BuildScopeTree` builds the tree from the steps' own assumption ranges, discharges and quantifiers (`track_quantifiers` was never read; every variable sat in one global scope); code `CheckConflicts` compares the proposal with the project's stored code graphs through `project_id` (never read: the proposal was compared with itself only) and with its own files and exports; electromagnetic `AnalyzeAntennaPattern` uses the exponent it computed — every synthesised pattern was a plain cosine with a 90° beamwidth whatever was declared, under a basis that named the declared beamwidth — and its 3 dB measure is the run around the peak (it was the span from the first to the last sample within 3 dB, which is the whole circle for a main lobe at 0°). Found while there, not register rows: biology `ClassifyCellTypes` showed the model the first 10 marker genes of a cluster — every gene is shown; code's proposal `files` were never read. A node built before this batch states no kept value and is counted, never taken as in or out. Static review of the whole diff by three independent read-only passes (types, borrows, field and method names against their definitions): no compile error found; one runtime risk found and fixed (a discharge earlier than an assumption's stated start could underflow a range width in the scope tree). Nothing compiled or run |
| BUILD 2b — `UpdateGraph` real in five pipelines (step 1, second part) | `731f679` | closes the five `UpdateGraph` ECHO rows (recounted by script, `scripts/register_close.py`). Every arm counted a batch and applied part of it. Now, in all five: every update is checked against the stored graph first and a batch is applied whole or not at all — an update that cannot be applied is an error in the output naming its index, the node and the reason; the graph is not saved and nothing is counted; an empty batch changes nothing and says so; the result lists each update with the node it touched and what was written. **kinematics:** `SetJointVelocity` was never handled (a catch-all counted it), `UpdateEndEffectorPose` stored no pose, `RemoveJoint` counted a joint that was not there, `AppendToChain` hung its nodes on a chain node it never looked for — the velocity and the pose are stored on the node (two fields it gained) and an appended pair is wired as a built chain is wired; an angle outside the node's limits is applied and said. **CAD:** a feature's parameters were only words in the node's text, so `ModifyFeatureParameter` had nothing to change, and `AddConstraint` / `RemoveConstraint` were never handled — parameters and an assembly constraint's data are node data (two fields the node gained; the builder fills them; an older node is read from its text at the two decimals it kept), a parameter changes as data and the text follows, a constraint is added as a built graph builds it and removed with its edges, an upper deviation below the lower is refused, and a material links to the material node of that name when the graph holds one. **3D:** four of eight kinds of update were never handled (`UpdateMaterial`, `UpdatePhysicsState`, `SetShapeKey`, `AddConstraint`) and `MoveObject` left the location and the world box where they were — all eight are applied: the location follows the transform, the world box is the object's dimensions about it (the pipeline's own collision-nomination model), a shape key's value, a bone's pose and an object's velocities are node data (four fields the node gained), a bone is found by name under its armature and a shape key by name on its object, and a material links to the material node of its id or name (added when the graph holds none). **proteomics:** two of six kinds of update added a bare node under the root and four did nothing, under a note that said "N changes" — all six build the node, its path and the edge to its protein as the builder does (`ModifiedBy`, `ExpressedIn`, the interaction's own directed kind and `BindsTo`, `FoldsInto`, `Contains`, `ParticipatesIn`), an item the graph already holds is refused or replaced where it is, the item a node was made from is node data (a `properties` field it gained), and a pathway node is made when the graph holds none. **geospatial:** `UpdateProperties` and `AddTrajectoryPoints` wrote a version note and changed nothing, and `AddFeature` kept a point and dropped a line, a polygon and every property of the feature — a feature is added with its geometry as the node's attribute and its properties as data (a `properties` field the node gained), a point move carries its geometry attribute and its text along, properties are set on the node, and trajectory points are added to the track the node keeps (coordinates, timestamps, length, box, text). Named, not a row: the host never runs `UpdateGraph` from a walk step (`modality_step_allowed` forbids it by design), so these arms are reached by direct calls only — who should reach them is a BUILD 4 question. Static review of the whole diff by three independent read-only passes: three compile errors found and fixed before the commit (edge types compared with `==` where the enum derives no `PartialEq`, in 3D; a borrowed temporary, in CAD; a method a JSON value does not have, in geospatial), one byte scan that could split a multi-byte character fixed, one dead function removed. Nothing compiled or run |
| BUILD 2c part 1 — six echo arms made real (step 1, third part) | `94a5c74` | closes 6 ECHO rows (recounted by script) — **the only commit of the campaign whose diff had no static review**: the session's permission budget ran out before it. **CAD `EvaluateFeature`** runs eight checks from the stored graph (the type; the state; every parameter a finite number; parameters in range by their name — sizes above zero, angles in (0, 360], counts whole and at least one; the parameter the feature type calls for; every parent feature and driving sketch present and not suppressed; the required material against the part's; the dimensions; the tolerances), each with its outcome and reason, and says whether the feature builds — no geometry is rebuilt. **CAD `SolveConstraints`** gives each component instance of the named assembly its degrees of freedom — six less what its live constraints state they remove: fully, under- or over-constrained, or not decidable when a constraint states no number; a suppressed constraint removes nothing; it says that no position was solved (it counted every `ConstrainedBy` edge of the graph as solved). **3D `FusePointCloud`** keeps the points on the node (a field it gained), takes its box and centroid from the finite points, joins every object whose world box holds a point by an `Intersects` edge carrying the count, and states the source truthfully — radar, sonar and depth by their own edge types, anything else by a new generic `FusedFromSensor` edge with the source in its properties (it dropped the points, kept their count in a text, and gave any other source the depth edge). **3D `AnalyzeMaterials`** answers all three sources: the glTF parameters by the metallic-roughness model's own arithmetic (the reflectance at normal incidence, the diffuse albedo, the GGX alpha, the surface class, a range check on every parameter), a graph material from its node's text, and a texture set by decoding its maps (the `image` crate, scaled down to at most 256 pixels a side: the mean albedo, roughness and metallicity by the glTF channel convention, occlusion, emission, and the normal map's mean normal and flat share) — it copied the glTF parameters and refused the other two. **Thermal `FuseWithVisible`** and the headless **`CrossLinkWithVisible`** share one real fusion, `fuse_with_visible`: the visible image is read; the thermal image's size is taken from the root node's text or from the extent of the spatial nodes; the two are taken to cover one field of view (nothing states a registration — said); every spatial node is carried to its pixel in the visible image and the visible light there is sampled onto it (three fields the node gained); an overlay PNG is written for Alpha_Blend, Colormapped_Overlay and Edge_Enhanced; Bilateral_Fusion is refused with the reason (the graph holds the thermal features, not the thermal pixels); a reference node carries the image's identity and the registration, joined from the root and from every carried node (neither arm had read the image). **Beyond the arms:** the 3D and thermal crates now depend on `image` 0.24 — the line the crate generator writes for the image pipeline, verified against the generator's own scan; their `Cargo.lock` files were not refreshed (an offline resolution needs one crate that is not in the local cache), so the first online build writes them. Checks reached: rustfmt parse 0 errors on the three files; nothing else — not compiled, not tested, not reviewed — reviewed 2026-12-12: the next row |
| BUILD 2c part 1 reviewed — the static review `94a5c74` never had (step 1, third part) | `7f425bc` | no register row closes here: the six rows of BUILD 2c part 1 are reviewed now. **One read-through by the coordinating agent and three independent read-only passes (CAD, 3D, thermal).** **Compile errors that would have failed the build — every one in `94a5c74`:** CAD — a dereference of an owned number, `&&str` passed as a string pattern at three sites, two closures called with a double reference, and a nested function whose three elided lifetimes made its own body illegal (`take`: found by the review, missed by the read-through); 3D — the source edge type formatted after it was moved into the edge; thermal — the fusion method matched by value and used twice after the move, and a nested closure that moved a borrow its outer closure needed again (`lift_edges`). **What the code said and did not do — CAD `SolveConstraints`:** it joined constraints to instance nodes, and the graph builder joins them to the part or sub-assembly a constraint names, so on every graph the builder makes it found none and called every component under-constrained with six degrees free. An instance now reaches its constraints through the component it instantiates (`InstanceOf` / `ChildOf`), a constraint joined to the instance node itself is preferred, a component instantiated more than once is named as one whose constraints cannot be assigned to a single instance, an instance without its component in the graph is not decidable, the assembly node's own statement (its degree of freedom, and `fully=` in its text) is set beside what the constraints account for and not reconciled, and a graph no constraint touches is a status of its own. **CAD `EvaluateFeature`:** parameter kinds were judged by substring, so `countersink_diameter` was a count; they are judged by whole words now. The material was judged against the first part found; against every part holding the feature now. A node that is not a dimension on a `DimensionsFeature` edge is named. **3D `AnalyzeMaterials`:** the means were taken over the crate's `thumbnail`, which keeps one source pixel per target pixel — a subsample reported as the map's mean; now over every texel of each map, one decoded map in memory at a time. The colour maps were averaged as stored (sRGB-encoded) and used in linear-light arithmetic; the albedo and the emission are means in linear light now. A metallicity stated with no base colour yielded a reflectance that assumed the colour black, contradicting the basis line beside it; it is absent. A NaN metallicity was classed a dielectric and a NaN alpha opaque; a value that is not a finite number takes no part and is named. A value no map states was 0 — a set with no albedo map came out fully transparent and one with no roughness map a perfect mirror; the glTF 2.0 default stands instead, named as a default. A packed metallic-roughness map reached by two paths was read by luminance; the metallicity is the blue channel of whichever map states it. The guard for a texel encoding no direction could never fire for 8-bit texels, so one reported field was a constant; a texel decoding to less than half a unit of length is counted as encoding no direction. **3D `FusePointCloud`:** the box centre and size were taken in f32, which two finite f32 extents can overflow; in f64 now. **Thermal `fuse_with_visible`:** the hidden colour of transparent pixels was sampled as visible light; a pixel's light is its colour by its coverage now, none is stated where nothing is visible, and the overlay composites the image over black. Nodes were changed before the fusion could refuse, and the headless operation saved afterwards; every node is placed on paper first and the graph is written only after all are placed and the overlay is on disk, and the headless operation saves only when an operation did something. The bilateral method was refused last, so a non-overlapping pair reported the wrong reason; first now. A temperature that is not finite drew a black marker; a rim now. The marker's radius had no upper bound; from 3 to 24 pixels, named in the result. The capacity of the luminance buffer was computed in u32. The summary said every spatial node was carried while it counted those outside. An earlier fusion's reference nodes and edges were overwritten in the nodes' fields without a word; they are counted and said, and the fields are documented as the latest fusion's. **Checks reached:** rustfmt parse 0 errors on the three files; nothing compiled or run |
| BUILD 2c part 2, first capture — nine step-1 arms in nine pipelines, as nine implementing agents left them when the plan's five-hour usage limit was reached | `a376815` | none closed at this commit: WIP, unreviewed, possibly incomplete when it was made. Seven of the nine agents then reported complete; their arms, as they report them. **IMU `EstimateJointAngle`:** per segment the up direction from the accelerometer and the gyroscope by a complementary filter (its time constant from the input's cut-off, else the filter's own 0.5 s, named as a parameter), each segment's tilt about the flexion axis, the joint angle the difference of the two; the joint carries the input's own names (eight optional inputs added); the whole series, its range with timestamps, the mean, the peak angular velocity and every peak-flexion instant; samples before the first gravity fix are absent with the reason. **biology `AnalyzeSpatialTranscriptomics`:** the graph built from the measurement (a spot per location with its counts, a gene per measured gene, domains by a deterministic k-means), Moran's I for every gene with its analytical variance and the normal-approximation p, a permutation p when asked, Getis–Ord Gi* for the named genes, the spatially variable genes ranked; an optional `measurement` input added; without a measurement, success false. **eeg `ExtractEpochs`:** every epoch cut from the recording around its event (EDF, BDF, GDF, BrainVision, EEGLAB or raw samples), baseline correction, an amplitude threshold, a partial-window policy, each rejection with its reason; four optional inputs added. **depth `ExtractPlanes`:** RANSAC on raw points with a seeded generator, each plane refined by least squares (a 3×3 Jacobi eigen-solver), the inlier indices, the residual, the extents, the leftover points; an optional `points` input added; no centroid is fitted as a plane — without points, success false. **control `AnalyzeStability`:** the poles of the characteristic polynomial by Durand–Kerner (with the loop closed through a feedback element and a gain when stated), a Routh–Hurwitz cross-check that names its two degenerate cases, gain and phase margins from a stated grid with bisection, the steady-state constants, Nyquist encirclements, a Lyapunov equation solved for P; models read from the input and from the stored graph; with no model anywhere, success false; the language-model fallback superseded. **network `PathAnalysis`:** Dijkstra, Yen's k shortest loopless paths, link- and node-disjointness computed for each alternative, criticality by recomputation without each link of the best path; a link with no usable cost is named and left out; four optional inputs added. **dna `FindMotifs`:** the motif database consulted — IUPAC consensus on both strands with a mismatch allowance, position weight matrices by log-odds against a stated background and threshold rule; **`AnalyzeSequence`:** the molecular weight from published residue masses for the molecule type, the SantaLucia 1998 nearest-neighbour melting temperature with its salt correction, six-frame ORFs, codon usage, k-mers, entropy; three optional inputs added. Not reported at that commit: text (two arms); the hyperspectral agent failed mid-work (three arms). Subagent tokens, as the completion notices report them: control 9.69M, dna 7.60M, network 4.92M, biology 4.39M, IMU 4.12M, depth 3.85M, eeg 3.41M |
| BUILD 2c part 2, first arms reviewed | f109706 | closes 2 rows, each reviewed by ONE read-through of the coordinating agent — not the three-pass review the earlier batches had, and the rows say so: IMU `EstimateJointAngle`, depth `ExtractPlanes`. Found in the read-through: the IMU moving-joint test's expected angles were wrong from the fourth step on (41.875 and 43.4375 where the bisector gives 42.1875 and 43.59375) — the arm was right and the assertions would have failed; corrected by hand. The depth generator's first four states were re-derived by hand and are exact. No compile error found in either by this reading. Also in this commit, not yet reviewed: the control and the dna implementers' final corrections made after `a376815`. Nothing compiled or run |
| BUILD 2c part 2, eeg and network reviewed | (the commit after `f109706`) | closes 2 rows, each reviewed by ONE read-through of the coordinating agent — not the three-pass review the earlier batches had, and the rows say so: eeg `ExtractEpochs`, network `PathAnalysis`. **eeg:** no compile error found by this reading; every format string's placeholders counted against its arguments; one doc comment made exact (the unit is the recording's, or the reader's for a format that carries none). **network — three defects in the implementer's code, found and fixed:** (1) the list of unusable links was sorted and called deduplicated but never was — every Dijkstra rerun reports the same link again, and the implementer's own test expects one entry where five would have come (`.dedup()` added); (2) the Yen search rebuilt its candidate set from the newest path alone each round, which can skip a shorter path that deviates from an older one and then report fewer paths than exist as every one — the candidate set is now kept across rounds in a binary heap, which is Yen's algorithm, with a test that fails on the old form (a four-path graph on which it returned three); (3) the old answer to `AllPaths` — every simple path of at most 8 nodes — was deleted, not superseded: restored as `all_simple_paths_within` (kept, not called), and the label made real without the fixed 8 — `AllPaths` with no `requested_paths` now enumerates every loopless path until none is left, and a graph with more than `EVERY_PATH_ENUMERATION_LIMIT` (10 000) is refused with the count reached (that last path has no test). Also made truthful: the cost basis no longer says the input named no metric when it named hops; `k_note` no longer calls the method's default 3 requested; a step whose cost overflows is reported as a step not taken, not a link left out. Two tests added. Also in this commit, filed as the design input for BUILD 2d: `HOOK_ARMS_SURVEY_2026-12-12.md`, the read-only survey of the hook, link and activity arms of all 27 pipelines. New script: `scripts/record_batch.py` (the ledger row, the totals paragraph, the TEST_ROWS section and the CHECKLIST entry of a batch, written by script). Nothing compiled or run |

## 8. Whose lines these are

Not CC's. `git blame` dates every stand-in line in the register to the draft commits of April 2026 — "Add CAD Modality" `dd613766`, "Add Radar Modality" `ddd555f2`, "Add Sonar Modality" `ada7ded8`, "Modality Draft Inclusions … only drafts" `8da09f7d`, "Add remaining drafts…" `e2b0081d` — whose own messages call them drafts. CC's work of Nov 26 → Dec 4 is the specialist readers, the returned-analysis seam, the judge flag and the honest refusals. What the November audit (`docs/SALVAGE_LEDGER_2026-11-26.md`) did was remove unreachable fabricated bodies and make refusals honest; the arms above are reachable and report success, which that audit did not target.

## 9. What each item awaits, and the order to build in

Nothing is built around something unbuilt. The order is by dependency: each step uses only what exists when it starts, and each batch is one labelled commit, recorded before any build.

**Step 0 — BUILD W: a batch must fit the reading model's window including its reply (§12.3). Awaits nothing; everything that calls a model awaits it**, because as the code stands a larger model is shown more and heard less.

1. `shared/window_batch.rs`: each item is charged its prompt size **and** the reply it asks for; the batch is what fits both; every call sends the reply budget derived from its own batch. A reply that does not parse is recorded as a failure and its batch is split and retried down to one item — never an empty success.
2. `shared/semantic_relations.rs`: the reply reservation derives from the window, and the 21 relation-window callers send it.
3. The 23 batch sites and the 21 relation sites migrated — the hook of `0405552` first.

**Step 1 — BUILD 2: make every answer true with what the arm already has. Awaits step 0 for family 4 (the hook arm), which runs the relation inference step 0 repairs; nothing else.**

1. Dropped values and ignored inputs: depth `ClassifyClusters`, depth `DetectChanges`, BCI `ExtractP300`, CAD `AnalyzeToleranceChain` (through `compute_tolerance_stack`, over the named `dimension_ids`), haptic `ComputeContactGeometry`; the radar `QueryGraph` filters; the biology `AnalyzeCommunity` flag, `PathwayEnrichment` threshold and `QueryGraph` filter; math `BuildScopeTree`; code `CheckConflicts`.
2. `UpdateGraph` made real in kinematics, CAD, 3D, proteomics, geospatial: every update is applied to the stored graph and saved; an update that cannot be applied is an error in the output, never a count.
3. The echo arms: control `AnalyzeStability` (no model in the input → an absence with the reason, not `is_stable: false`), CAD `EvaluateFeature` and `SolveConstraints`, 3D `AnalyzeMaterials` and `FusePointCloud`, thermal `FuseWithVisible` and the `HeadlessProcess` cross-link, hyperspectral `DetectAnomalies`, `AtmosphericCorrection` and `UnmixPixel`, eeg `ExtractEpochs`, dna `FindMotifs`, biology `AnalyzeSpatialTranscriptomics`, network `PathAnalysis`, text `ExtractKeywords` and `ExtractEntities`, IMU `EstimateJointAngle`, depth `ExtractPlanes`.
4. The hook arm in the 18 pipelines: `OnGraphCreated` runs the same validated inference `OnInferRelationships` runs, adds the accepted edges, keeps the rejections, and only then sets the state; `OnCrossModalityLink` writes a real cross-modal reference when the target graph exists and says why not when it does not; control's `OnInferRelationships` moves to the validated call.
5. `QueryGraph::AGIActivity` in the 18 pipelines: answered from the graph's own record, not a constant.

**Step 2 — BUILD 3: compute what is not computed. Awaits step 1 for the arm it edits** (an arm must first return what it has) **and step 0** (it adds model calls). Every INVENTED row: the value comes from the supplied data or the stored graph; a value the input does not carry is absent, with the reason in the output. The 15 model-judgment functions of §3 are uncalled in exactly these pipelines; each is read when its pipeline's batch reaches it and called where it judges what the arm invents. The 23 refusing actions (§7.1) are built where the input can carry what the named work needs, and keep their refusal by name for the inputs that cannot.

**Step 3 — BUILD 4: call sites and wiring. Awaits steps 1–2**, because a call site for an arm that echoes is the fake success this register exists to end:

- `ExportProduct`: a host route beside the graph routes and a control in the graph inspector (the seam table in §6).
- The real algorithms with no caller — `compute_tolerance_stack`, `euclidean_cluster`, `detect_anomalies_adaptive`, `compute_spectral_index_value`, the math extractors, `reconstruct_context_at_token_limit`, the geospatial rule layer — called from the arm that needs each.
- `llm_review::record_call_failure`: called at the call sites its doc describes, or the doc corrected to what records failures today (`capture::capture_zero_shot_call`).
- One file→reader table: the `file_link` crate's older one retired onto the host's.
- `src/zsei/hooks.rs` (1,006 lines, never declared, never compiled): removed or declared.

**Step 4 — build and test. Awaits steps 1–3 and every file committed.** The operator's gate.

## 10. Supersede map — what replaces what

| Superseded | By | State |
|---|---|---|
| The host's `src/zsei/hooks.rs` (never declared as a module, never compiled) | the pipelines' `TriggerSemanticHook` | real in text and code (`0405552`); real in the other 18 in step 1; the host file removed or declared in step 3 |
| The legacy `infer_semantic_relationships` (pairs only) | `infer_semantic_relationships_validated` (what 17 hook arms call) | done; control's hook still calls the legacy one (step 1); the wrapper stays uncalled elsewhere |
| The April 2026 stub `trigger_semantic_hook` in text and code | the real hooks | done `0405552` |
| CAD `AnalyzeToleranceChain`'s inline sum over every tolerance node | `compute_tolerance_stack` (`:1273`) over the named `dimension_ids` | step 1 |
| thermal `DetectAnomalies` with an assumed background | `detect_anomalies_adaptive` (`:1176`) | step 2 |
| geospatial's two contact codes (the builder's exact-topology block; the derived region relations) | the one rule `geometry::contact_relation` | done `44702d8` |
| geospatial `Adjacent` (named, never emitted) | emitted for a single-point contact | done `75d1c5e`, `44702d8` |
| The UI's edge data, older than the emitters | regenerated from the emitters | done `75d1c5e` |
| A modality graph created without its derivable relations | derivation after every modality `CreateGraph` (`src/pipeline/executor.rs:596`, `src/graph_derive.rs`) | done `75d1c5e`; not in a binary |
| `ExportProduct` refusing every format in 8 pipelines | the shared writer `shared/graph_export.rs` (GraphML, Cytoscape JSON, TSV) | done `1a1f838` |
| `.sbml` the only biology file that reached a specialist reader | `.grn` accepted as text and the additive `ReadRegulatoryNetwork` reader | done `ec6a566` |
| The relevance strategy `keywords-only` | `graph-first` (default: 2-hop walk) (`src/k_registry.rs:11`) | done |
| The search default `scan` | not superseded: `token` is opt-in (`OZONE_SEARCH_DEFAULT`, `src/zsei/search.rs:340`) until the evaluation harness says otherwise | open by design |
| Span-out score floor and per-pipeline caps | floor 0, budget-bound; caps removed (CC `4539a4d`, Dec 1) | edited; not in a binary |
| Two file→reader tables (the host's `file_reader::prepare`; the `file_link` crate's `analyze_file_routed`) | one table | step 3 |
| `llm_review::record_call_failure`'s doc ("call failures are recorded through it") | what actually records: `capture::capture_zero_shot_call` into `pipeline_zero_shot_calls.jsonl` | step 3 |
| The handoff generator's build stamp `c34dee7` | `de7b906` (Dec 1, 11:25) | done this session |
| The salvage ledger count "21 real / 30 refusing" | 28 / 23 (§7.1) | done |

## 11. The finalized state — how it works once steps 1–4 are closed

1. **A file arrives** (link, change, boot sweep, a walk's attachment). The host's reader route (`file_reader::prepare`) or the additive specialist reader (chosen by extension, else by the file's signature) calls the pipeline's reader action; the judge flag is attached at the one seam every orchestrator call crosses; a returned analysis becomes a graph; after every modality graph is created the derivation step computes the measured relations the rules name (`assets/graph_derivation_rules.json`), once per graph.
2. **The walk's graph stage (4b)** runs three passes over every graph the run captured: parse and create; the semantic hook — every pipeline's hook offers its nodes to the model in windows sized to the reading model, keeps an edge only when the validator accepts it and keeps every rejected proposal on the graph; the cross-modality links for the pairs that have a typed link.
3. **Work asked for later on an existing graph** — export, query, get, stream, every analysis — goes through the host route and the inspector control, so the judge flag, the kept analysis, the derivation and the jurisdiction gate hold for it as they hold for a file.
4. **Every action answers truly.** A value comes from the supplied data or the stored graph. A value the input does not carry is absent, with the reason in the output. A failed model call is a recorded failure. No arm reports work it did not do.
5. **Relationship closure:** 671 types — 602 emitted, 62 reserved, 7 derived; the audit's `--check-buckets` exits 0; UI edge data equals the emitter's.
6. **Search:** graph-first relevance (2-hop walk) by default; keyword validation and settlement run as passes; fan-out and span-out bounded by budget, never by caps.
7. **Everything is compiled and tested** — stated only once the operator's gate has run.

## 12. State at `0405552`: build truth, the four programs, and budgets against the uncapped ruling

### 12.1 Build truth (binary times against git)

| what | newest binary | sources newer than it |
|---|---|---|
| host | `target/release/ozone-studio`, Dec 1, 11:27 | `src/orchestrator/keyword_settle.rs` (Dec 1, 12:06), `span_out.rs` (Dec 1, 16:52), `mod.rs` (Dec 2), `graphs.rs` and `graph_on_link.rs` (Dec 3), `specialist_readers.rs` (Dec 3), `src/graph_derive.rs` and `src/pipeline/executor.rs` (Dec 5) |
| pipelines | `target/pipelines/release/`, Nov 30, 19:06–19:35 | everything since: E9's `shared/semantic_relations.rs` (Dec 1, 13:05) and `shared/window_batch.rs` (Dec 1, 13:33), CC's reader work of Dec 2–4, today's five pipeline commits |

Nothing of today's work is compiled, and neither is the Dec 1 batching change.

### 12.2 Graph search first, keyword program, fan-out, span-out

| program | source | lines | tests in the file | last commit | in the host binary |
|---|---|---|---|---|---|
| keyword program | `src/keyword_program.rs` | 1,389 | 14 | `1cf1c68`, Nov 26 | yes |
| keyword contract | `shared/contracts/keyword_model.rs` | 1,589 | — | `cb9a1f6`, Nov 10 | yes |
| keyword loops | `src/orchestrator/keyword_loops.rs` | 101 | 0 | `02185c8`, Nov 10 | yes |
| keyword settlement | `src/orchestrator/keyword_settle.rs` | 957 | 8 | `a0052d2`, Dec 1, 12:06 | **no** |
| graph-first relevance | `src/k_registry.rs` — the `relevance` strategy is `graph-first` (default: 2-hop walk) or `keywords-only` (legacy) | 274 | — | `a9828ac`, Nov 7 | yes |
| search strategies | `src/zsei/search.rs` — default `scan`; `token` by `OZONE_SEARCH_DEFAULT` | — | — | `f5e5e8c`, Nov 22 | yes |
| fan-out | `src/orchestrator/graph_fanout.rs`, `graph_fanout_edge_names.rs` | 521, 565 | 7 | `c801f95`, Nov 27; `134ba97`, Nov 7 | yes |
| span-out | `src/orchestrator/span_out.rs` | 658 | 3 | `4539a4d`, Dec 1, 16:52 | **no** |
| methodology gather, stage 3 | `src/orchestrator/mod.rs:2627` — "graph-first span-out from the run's captured graphs" | — | — | Dec 2 | **no** |
| derivation | `src/graph_derive.rs` (declared at `src/lib.rs:76`) | 296 | 3 | `75d1c5e`, Dec 5 | **no** |

The last recorded verification of these programs is CHECKLIST `:7407` (Nov 8, on that day's binary): keyword-program E2E 9 PASS / 0 FAIL / 1 SKIP; SW1c pass — the span-out decoy leak closed. Nothing of them has run since. The Dec 1 edits are unbuilt: settlement calls now carry the meta-chain model and pause the pass on a missing key (`a0052d2`); span-out's score floor is 0 and budget-bound, and the per-pipeline caps are removed (`4539a4d`).

Standing rulings on record: caps removed, "chunking is the only cap" (CHECKLIST L120, Nov 11); "windows and chunks appropriate for ALL pipelines, MCPs and tools that traverse context" (E9, Dec 1). The host exports the reading window to every pipeline as `OZONE_READING_WINDOW` — the smallest real window among the models a pipeline call can land on (`src/config/mod.rs:947–966`) — and `OZONE_CONTEXT_LENGTH` as the base model's.

### 12.3 Budgets against the uncapped ruling: the reply was left out

The ruling was applied to what a model is **shown** and not to what it is **allowed to answer**. Measured:

- **Window-sized batches with a fixed reply cap.** 23 sites in 13 pipelines size a batch from the reading window through `shared/window_batch.rs`. 19 of them send a fixed reply cap of 300–1000 tokens and turn a reply that does not parse into an empty result (`from_str(…).unwrap_or_default()`); in the other 4 the scan found no literal cap inside the function (to be read). Computed for depth `classify_clusters_llm` (`depth/main.rs:1004`) with the helper's own formula and a representative cluster:

  | reading window | batch | reply cap 600 tokens holds | clusters with no room in the reply |
  |---|---|---|---|
  | 8,192 | 118 | 19 rows | 99 |
  | 32,768 | 600 | 19 rows | 581 |
  | 131,072 | 2,528 | 19 rows | 2,509 |

  Before Dec 1 this site sent batches of 20, which the 600-token reply could hold. E9 removed the fixed 20 and kept the 600.
- **Relation windows.** 21 sites in 18 pipelines use `semantic_relations::windows_for`, whose input budget stops a fixed 2500 tokens short of the window. Radar's (`radar/main.rs:1229`) sends `llm_zero_shot(&prompt, 800)` and makes an unparsable reply an empty list. This is the validated inference that 17 hook arms call.
- **The hook of `0405552`.** My text hook sends `max_tokens: 900` inside that reservation — the same defect, in code written today.
- **Not a budget:** the code hook's `k = 1` (one nearest neighbour nominated per function) equals the host's own automatic judge (`src/orchestrator/code_relations.rs:34`). It is the nominate-and-judge's own parameter and is left as the host has it.

None of this is in a binary — E9 is dated after the last pipeline build — so it would appear at the next build. It is closed by step 0 (§9), in three parts: W1 (`cb345f2`), W2 (`349c22e`), W3 (§7.3).

**What the packers never covered (measured after W2).** 71 model calls in the modality pipelines carry a literal reply budget: 40 are yes/no or ≤ 20 tokens; 19 sent a list of items with no window sizing at all; the rest are single-answer calls with a fixed budget. W3 closes the ones that run today and names the rest (§7.3). One group is larger than a batch and is its own step:

- **The text pipeline** — the pipeline every walk runs (text `Analyze`, `ReconstructFromChunks`, `CreateGraph` after each response) — carries 11 chunk-extraction sites with a fixed reply budget (`scan_text_budgets.py`): `text_next_sentence` 600, `text_section_event` 400, `text_paragraph` 300, `text_embedded_modality` 250, `text_grammar_relationships` 800, `text_sentence_list` 2000, `text_keywords` 300, `text_entities` 500, `text_topics` 200, `text_paragraph_boundaries` 400, and one unnamed at `text/main.rs:6604` (800). Five of them fit their chunk to the window behind that same number; six take the chunk as it comes. On a large-context model a chunk is large and the reply is not: keywords of a hundred pages asked in 300 tokens. The cross-sentence site of that list is fixed in W3; the other eleven are W4, closed in the ledger (§7.3): every literal reply budget in the text pipeline above a yes/no is derived, and the text pipeline and the host now size by the READING window (the smallest in the model chain) — the text pipeline had read the base model's window alone.

Every zero-shot call in the pipelines is captured at every attempt, failed or not, under its own call-site name (`capture::capture_zero_shot_call` into `pipeline_zero_shot_calls.jsonl`; the site travels with the call so the host's `/model/call` records it under the same name) — the call sites added today follow that path. What is not captured today is a reply that was cut: it arrives as an empty success, not as a failure.
