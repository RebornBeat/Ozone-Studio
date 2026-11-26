# Pipeline usage and supersession review: every pipeline (2026-11-26)

> **Operator:** "let's do a full review of all pipelines being used or not and what is deprecated, stale and/or superseded and to be removed or not … ensure we capture anything and don't drop anything needed."

**Status:** a REVIEW with PROPOSED verdicts. Nothing is removed by this document. Removals happen only after the operator confirms each one, and only after the pipeline's features are captured here (section 4) with where each now lives. The one removal already made (15 PipelineCreation, the operator's instruction) is captured in full in section 3.

## 1. Evidence (all files committed beside this document)
| source | file | what it shows |
|---|---|---|
| static callers | `docs/evidence/pipeline_static_callers_2026-11-26.tsv` | host `.execute(N)` / named constants / `pipeline_id ==`; UI `executePipeline(N)` / `pipelineId:` / tab list; tool servers (`pipeline_id: N`, "#N)"); other pipelines; the modality routing table (100–127) |
| runtime use | `docs/evidence/pipeline_runtime_usage_2026-11-15_to_25.tsv` | 188,564 recorded spans in `zsei_data/capture/call_spans.jsonl` (2026-11-15 → 11-25): calls and successes per pipeline id |
| implementation profile | `docs/evidence/pipeline_implementation_profile_2026-11-26.tsv` | purpose line, honest refusals, `success: true` arms, canned markers, unreachable blocks |
| bodies read | this review | the small general pipelines read in full (section 2 notes) |

**Limits of the evidence:**
- Static search cannot see a pipeline chosen at run time from data: blueprint steps (non-provider steps are coerced to 9), a UI call whose id comes from the server, or links run through generic `/pipeline/execute` (30 / 31 / 32 via `ozone_link` and the UI).
- The runtime log covers only 11 days and only executor spans.
- So "no caller found" means **no evidence of use**, not proof of non-use. That is why removals are proposals.

**Runtime use observed (11 days):**
- 9 prompt (186,846)
- 17 traversal_ml (843)
- 100 text (415)
- 39 decision_gate (172, intercepted by the host's `decision_review`)
- 12 methodology_create (136)
- 10 voice (64)
- 46 self_model / narrative (27)
- 21 context_aggregation (21)
- 901 / 902 OMEX (9)
- 103 audio (4)
- 120 CAD (4)
- 47 relationship (2)
- 23 task_recommendation (1; result discarded)

## 2. Every pipeline: evidence and PROPOSED verdict
Verdicts:
- **KEEP:** used, or recent work.
- **FIX:** used but canned or partly fake; an EDIT.
- **DECIDE-KEEP:** no caller, real logic; keep and wire it, or remove.
- **DECIDE-REMOVE:** no caller, canned or superseded; remove after the capture.
- **ROW:** a registry row with no crate; remove the row.
- **UNREG:** a crate with no registry id, unreachable by id; register it or remove it.

| id | crate | purpose | callers / runtime | implementation | proposed verdict + where its job lives |
|---|---|---|---|---|---|
| 1 | general/auth | Ed25519 challenge auth | host auth module (in-process); tools ref | real | KEEP (verify: is the host's in-process auth the only path? then the pipeline is a second copy: DECIDE) |
| 2 | general/theme_loader | UI themes / pipeline UI registry | none found (the UI reads `/pipeline/registry`) | real file reads | DECIDE-KEEP: the UI ThemeArea / pipeline-ui may load it dynamically (check the UI before removing) |
| 3 | general/zsei_query | ZSEI reads | tools ref; pipelines call host `/zsei/query` directly | real | DECIDE: superseded by the host route `/zsei/query`, which every pipeline uses |
| 4 | general/zsei_write | ZSEI writes | none | real | DECIDE: superseded by `/zsei/query` write variants (Create / UpdateContainer …) |
| 5 | general/task_manager | tasks | host graphs.rs + UI tab | real | KEEP |
| 6 | general/workspace_tab | workspaces UI | UI (tab, MetaPortion) | real (one canned marker: "would call ContextAggregation") | KEEP + FIX the marker |
| 7 | general/library_tab | library UI | UI tab | was 100 % canned | KEEP: **rebuilt 2026-11-26** on ZSEI + the host registry + a favorites store (uncommitted rebuild now committed) |
| 8 | general/settings_tab | settings UI | UI tab | real | KEEP |
| 9 | general/prompt | LLM interface | host (15 files), runtime 186,846 | real | KEEP |
| 10 | general/voice | voice I/O | host + UI, runtime 64 | real; StartListening / StopListening / StopSpeaking / ArchiveInteraction were empty successes | KEEP + FIX those four arms (listening is the Ears; consent-gated) |
| 11 | general/methodology_fetch | methodology retrieval | none | real | DECIDE: the host stages / AMT fetch methodologies directly (check `stages.rs` before removing) |
| 12 | general/methodology_create | create methodologies | host, runtime 136 | real | KEEP (the meta path; it also supersedes 15) |
| 13 | general/blueprint_search | blueprint search | none | real | DECIDE: the host stages search blueprints (`SearchBlueprints` ZSEI query) |
| 14 | general/blueprint_create | create blueprints | none by id (host zsei/storage refs by name) | real | DECIDE-KEEP: the meta path may create blueprints in-process; check |
| 15 | general/pipeline_creation | create custom pipelines | none | STUB | **REMOVED 2026-11-26** (the operator's instruction); full capture in section 3 |
| 16 | general/zero_shot_simulation | pre-execution simulation | no id call; runtime 0 | real | DECIDE: the host's own simulation stage may supersede it (check decision_review / stages) |
| 17 | general/traversal_ml | ML traversal | host keyword_program, runtime 843 | real | KEEP |
| 18 | general/code_analysis | general structural code analysis | none | real (2158 lines) | DECIDE: superseded by modality **code (101)**? Compare features before removing (port any missing) |
| 19 | general/package_context | package context | none | **canned** (empty "Package X") | DECIDE-REMOVE or rebuild: package_link already extracts linked-manifest context; registry metadata is DATA |
| 20 | general/text_analysis | general structural text analysis | none | real (1408 lines) | DECIDE: superseded by modality **text (100)**? Compare features (port first) |
| 21 | general/context_aggregation | context for LLM prompts | host (7 files), runtime 21 | real | KEEP |
| 22 | general/graph_visualization | graph view | none | **canned** (one "Center" node) | DECIDE-REMOVE: the UI graph views read the host graph routes (graph_events, callgraph, `/graph/query`) |
| 23 | general/task_recommendation | recommend tasks | host response.rs (result DISCARDED), runtime 1 | **canned** ("code_review", blueprint 1) | FIX (recommend from real methodology / blueprint matches on the walk's keywords and topics) or DECIDE-REMOVE together with the discarded host call |
| 24 | general/reordering | container ordering | none | was canned (invented scores) | DECIDE: **rebuilt 2026-11-26** (stored usage / embedding cosine); keep or remove |
| 25 | general/browser_navigation | browser extraction | no id call (jurisdiction policy ref) | real | DECIDE: superseded by **browser-mcp** (tools/browser-mcp, driven through Ozone MCP)? |
| 26 | general/integrity_check | ZSEI integrity | none | real | DECIDE: superseded by the ZSEI `VerifyIntegrity` query + `src/integrity`? |
| 27 | general/consensus | §20 proposals / votes | none | was canned ("user1", 5 / 1) | DECIDE: **rebuilt 2026-11-26** (local proposal store, notify-and-gate); keep, or remove with the gap "consensus = future host / P2P feature" recorded |
| 28 | general/external_reference | external refs | tools ref | real | DECIDE: overlaps the file / url / package link pipelines (30 / 31 / 32) |
| 29 | general/package_relationship | package relations | none | was "nothing" without looking | DECIDE: **rebuilt 2026-11-26** (dependents / conflicts / graph from the package_link store) |
| 30 | general/file_link | link files | ozone_link MCP + UI (generic execute) | real | KEEP (linking ≠ extraction; it now links any existing file) |
| 31 | general/url_link | link URLs | UI | real | KEEP |
| 32 | general/package_link | link packages | UI | real | KEEP |
| 33 | general/sync | P2P sync | none by id | real (424 lines) | DECIDE: the host sync / P2P modules (`src/network`, marketplace) may supersede it; check |
| 34 | general/device_register | devices | none (static 0, runtime 0) | was canned ("Desktop") | **READ 2026-11-26:** the host OWNS devices in auth (`src/auth/mod.rs`). A device is created automatically when a new public key authenticates (named "Device-N", type unknown) and by QR pairing. It is listed by `/devices` and approved through `/devices/keys` and `/devices/keys/decide`. `AuthManager::register_device` exists but is never called. NOT in the host: rename, device type, primary device, unregister, "which device is this". **Proposed:** add those five as host routes on the auth device list (an EDIT), then remove the pipeline. My 2026-11-26 file-backed rebuild is a SECOND device registry (a duplicate truth): keep it only until the host routes exist, or revert it now (operator) |
| 35 | (no crate) | HomeReturn | — | — | ROW: remove the registry row (no implementation exists) |
| 36 | (no crate) | TaskViewer | — | — | ROW |
| 37 | general/log_viewer | logs | none | **canned** (two 2023 log lines) | DECIDE-REMOVE or rebuild over the host's real logs (callgraph / walk_metrics / model_calls) |
| 38 | general/device_status | device status | no id call | **canned** ("Desktop", CPU 25 %, uptime 86400) | DECIDE-REMOVE: the host health / monitor routes give real resource use (`/health`, monitor) |
| 39 | consciousness/decision_gate | decision gate | host (intercepted), runtime 172 | canned ethics (the binary path) | KEEP the id (the host `decision_review` intercepts it). FIX: the binary's own Evaluate should refuse and name the host path |
| 40–42 | consciousness/experience_memory, experience_search | experience memory / retrieval | no id call | real | DECIDE: the consciousness store (`src/consciousness/store.rs`) handles experiences in-process? |
| 43 | consciousness/emotional_state | emotional baseline | UI `executePipeline(43)` | real (constants removed 2026-11-26) | KEEP |
| 44 | consciousness/reflection | I-loop | no id call (host `i_loop.rs` in-process) | real | DECIDE: superseded by the host I-loop? |
| 45 / 46 / 53 | consciousness/self_model | internal language / narrative / voice identity | 46: host + runtime 27 | real | KEEP |
| 47 | consciousness/relationship | relationship development | host stages, runtime 2 | real | KEEP |
| 48 | (no crate) | EthicalAssessment | — | — | ROW (the ethics function lives in the host decision_review) |
| 49 | (no crate) | EthicalSimulation | — | — | ROW |
| 50 | consciousness/experience_playback | playback | none | real | DECIDE |
| 51 | consciousness/emotional_response | user feedback | none | real | DECIDE |
| 52 | consciousness/collective_consciousness | shared wisdom | none | real (one canned marker) | DECIDE |
| 54 | consciousness/consciousness_dashboard | Meta Portion data | host response.rs ref | real | KEEP? (check whether the UI MetaPortion reads it or host routes) |
| 55 | general/context_viewer | Context Viewer UI data | none | real | DECIDE (the UI context viewer may use host routes) |
| 56 | general/web_search | web search | host + runtime (jurisdiction search) | real | KEEP |
| — | consciousness/consciousness_config, consciousness_integrity, consciousness_query, consciousness_sync, emotional_calibration, self_awareness | supporting pipelines | **no registry id at all** | real (self_awareness: constant formula) | UNREG: unreachable by id; register them or remove them (their functions overlap the host consciousness modules) |
| — | general/spss | own statistical-parametric synthesis (Y1c, 2026-11-25) | no registry id | new work | KEEP (recent voice work; register it when the voice campaign uses it) |
| 100–127 | modalities/* | modality engines | the host routing table (graph_on_link / file_reader); runtime 100, 103, 120 | real + honest refusals | KEEP all (linkable formats in WORKSPACE_EXTENSION_MATRIX) |
| 900–902 | OMEX text parser / knowledge linker / realizer | executor tiers | host constants; runtime 901 / 902 | — | KEEP (check the crates' location: not under assets/pipelines) |

## 3. Removed: 15 PipelineCreation. FULL capture (its features, and where each lives now)
Source: `git show 7f88312:assets/pipelines/general/pipeline_creation/main.rs` (it is kept in git history). It was a STUB: Create returned a minted id and wrote nothing; Validate reported no errors without validating; Test returned a canned "test passed"; ListTemplates listed three templates that do not exist; every other action returned success doing nothing. Already recorded as a stub in `docs/STATUS_2026-11-10.md` §S, line 221.

| its feature (the input contract) | where the real capability lives now |
|---|---|
| Create {name, description, language (rust / python / javascript / typescript), input_schema [SchemaField {name, field_type, required, description}], output_schema, source_code?, template?} | **Capability creation on an identified need** = `src/orchestrator/tool_creation.rs` (the `capability_tool_draft` call site, E30): drafts a tool spec, validates it by real parsing, writes `<data_dir>/created_tools/<name>/{tool.json, implementation.mjs, origin.json}`, registers one MCP row (stdio, `auto_start = false`), records provenance on the gap, and hands the finding to the marketplace (a manifest only). **Methodologies:** `methodology_create` (12, runtime 136). **Remote / native pipelines:** `/pipelines/register` (scoped credentials, R64) and `tools/gen_pipeline_crates.py` (the crate layout) |
| language choice | Created tools are Node ES modules (`implementation.mjs`). Rust / Python / TS custom pipelines from model text are deliberately NOT created: `executor::invoke_pipeline` would run them unsandboxed with host privileges (tool_creation.rs header). **GAP (recorded):** a sandboxed path for other languages |
| input / output schema | The tool spec carries its own schema (tool.json). **CHECK in the build pass** that the drafted spec has input / output schema parity with SchemaField {name, type, required, description} |
| Update / Delete | Tool rows: `/mcp/tools/register`, `/mcp/tools/unregister`; artifact removal `tool_creation::remove_artifact`. **GAP:** an "update a created tool's implementation" route; today it is unregister + recreate |
| Validate | tool_creation validates by REAL parsing at creation |
| Test | Nothing model-written is executed by the host. Running a created tool is the operator's explicit opt-in (`/mcp/tools/:name/autostart`, `/start`) |
| Export / Import | Export = the tool.json manifest through the marketplace bridge. Import = the P2P marketplace reviewed fetch (`/marketplace/offers/decide`; notify-and-gate, never auto-apply) |
| ListTemplates | No templates exist. The guides and the generator are the reference: `docs/guides/DEVELOPER_GUIDE.md`, `tools/gen_pipeline_crates.py` (TEMPLATE) |
| as a CALL SITE | Capability creation is a JUDGEMENT ("is a tool needed for this gap?"), handled by the capability closure (`stages::close_capability_gaps`, strength-5) plus tool_creation. Recorded in the call-site review (§A #42) |

**Removed with it:**
- registry row 15, the bootstrap row, `PipelineType::PipelineCreation`, theme_loader's and task_manager's 15 → name mappings, and the runtime index entry (`zsei_data/pipelines/index.json`: 83 → 82);
- comments corrected in tool_creation.rs, executor.rs and grpc (the "32 pipeline_creation" comment was wrong: 32 is PackageLink).

## 4. Before ANY further removal (rule for every DECIDE row)
1. Read the crate fully and list every action and feature.
2. Find where each feature lives now (a host route, module or other pipeline), or record the GAP.
3. Port anything real that has no other home first.
4. Then remove the crate, its registry / bootstrap / enum / index / UI / theme_loader / task_manager rows, and correct the comments.

Steps 1 and 2 for each DECIDE row are the next EDIT. Done so far:
- 15 (section 3).
- 7, 23, 24, 27, 29, 34, read in full while auditing the live fake successes (see the live-fake audit below).

## 5. Live fake successes found by the same audit (they stay listed until fixed or removed)
- **3D:** StepSimulation, ExportScene (a /tmp path that is never written), ApplyModifier, BooleanOperation, ComputeLOD.
- **Depth:** Segment (empty clusters), ComputeOccupancy.
- **Geospatial:** TemporalChange (compares node counts, then returns nothing), BuildSpatialIndex.
- **Sound:** ExportProduct (a /tmp path).
- **StreamToUI:** success without streaming in 16 crates.
- **Voice:** StartListening / StopListening / StopSpeaking / ArchiveInteraction.
- **Canned general pipelines:** 19, 22, 23, 37, 38 (and 7, 24, 27, 29, 34, now rebuilt).

**Per-arm handling (the operator's rule: review each like the 51 blocks):**
- Implement it where real data allows. For example: TemporalChange → a real node-by-node diff of the two graphs; BuildSpatialIndex → a real grid index written to the graph; depth Segment → clustering of node centroids (stated); ExportScene / sound export → real writers for formats the graph can supply.
- Otherwise state exactly what is missing.
- StreamToUI: decide what streaming means for a pipeline. The host graph_events stream already carries graph updates, so the arm should either push the graph to that stream or say it does nothing.

## 6. Side findings
- The host `list_devices` scans only user ids 1..999 (a hidden cap). **EDIT:** iterate the real user set.
- `task_recommendation` is called on every response delivery and its result is discarded. Wasted work and canned output.

## 7. Operator decisions 2026-11-26 (second pass): removed with capture
| id | removed | its features | where each lives now |
|---|---|---|---|
| 19 PackageContext | crate, registry / bootstrap / enum / theme_loader / task_manager rows, index entry | Fetch {registry, name, version} → a package record (description, keywords, dependencies, API summary, usage patterns, last updated). All CANNED (an empty "Package X"); other actions returned success with nothing | API context for linked packages: **package_link (32)**, real. Package, library, upgrade, connection and download analysis: **security-mcp**, design in `docs/SECURITY_MCP_PACKAGES_AND_LOGS_CAPTURE_2026-11-26.md` §2–3 (package_inventory, lockfile_audit, advisory_check, upgrade_diff, package_connections). Downloads: security-mcp `download_check` (EXISTS) |
| 22 GraphVisualization | same rows | GetGraph {center_id} → one "Center" node, no edges (canned) | The native engines and the UI graph views: GraphNativeWorkspace, CallGraphView, graph_events stream, `/graph/*` and `/callgraph/*` routes |
| 23 TaskRecommendation | same rows + the host call in `response.rs` Stage 13 | GetRecommendations {workspace, project, limit}, GetSimilarTasks {task, limit}, GetNextSteps {task}: one canned "code_review" row. The host sent action "Suggest", which the crate never had → it failed on every response (runtime: 1 recorded call, 0 successes), with the result discarded | Dynamic tab switching / injection: ThemeArea `orchestration_stage` → engines-tab attention, project live activity, `onStepActive` pipeline-UI injection, `createDynamicTab`. Proposals of what to do next: assistant proposals as review rows (`consciousness/proposals.rs`). Next steps: task / blueprint steps (`stages.rs`, `/tasks` next_step). **Recorded GAP:** "similar past tasks" has no host route; if wanted, it is `shared/similarity.rs` over task keyword sets (an EDIT, not a pipeline). `types/ui.rs::TaskRecommendation` (§21.3) is now unused. It is left in place and listed here |
| 37 LogViewer | same rows | GetLogs → two canned 2023 lines | Ozone-Studio logs: `/callgraph/live`, `/runs`, `/system`, `/meta`, `call_spans.jsonl`, `walk_metrics.jsonl`, UI CallGraphView / ModelSwitchTimeline / the Meta pane. Security logs: security-mcp (`crash_forensics` kernel journal EXISTS; auth_events / kernel_watch / audit_log / package_events = design §4). **UI GAP:** a plain filtered log list over the callgraph routes (UI-last) |

The runtime index is now 78 entries.

Still awaiting a decision: 24 / 27 / 29 (rebuilt), 3 / 4 / 11 / 13 / 16 / 18 / 20 / 25 / 26 / 28 / 33 / 38 / 55, the consciousness DECIDE rows, the ROW-only ids 35 / 36 / 48 / 49, and the six crates with no id.

## 8. Operator green light (2026-11-26, third pass): superseded general pipelines. PORT FIRST, then remove. STATE AT STOP
**Operator:** 1, 3, 4, 11, 13, 16, 20, 25, 28 (→ 30–32), 33 and 55 are superseded; my decisions apply to the rest. **Consciousness pipelines: DO NOT TOUCH** (a full capture comes later). Order: modalities → general → consciousness.

### 8.1 Ported into the host / engines BEFORE removal (EDITED, uncompiled)
| from | feature | now lives in |
|---|---|---|
| 3 ZSEIQuery | GetFileReferences, GetExternalReferences, GetWorkspaceContext (declared since the spec; the host answered "Unsupported query type" although ozone-mcp exposes them; the crate returned empty successes) | `src/zsei/query.rs` (process + process_read + is_read_query; helper `children_of_types`); comment in `src/file_beacon.rs` corrected |
| 3 | ContainerExists | GetContainer (NotFound = absent) |
| 4 ZSEIWrite | MoveContainer (root / self / missing-parent / cycle checks) | new `ZSEIQuery::MoveContainer` (`src/types/zsei.rs`), `query.rs::move_container`, the write list in `grpc/mod.rs`, ripple "moved" + pre-write snapshot + **eviction of all three changed containers from the hot cache** (`src/zsei/mod.rs`) |
| 4 | AddRelationship / RemoveRelationship / UpdateEmbedding / UpdateMetadata / UpdateContext | `UpdateContainer` (context / metadata / hints) |
| 4 | BatchCreate | repeated `CreateContainer` |
| 4 | Rollback (the crate ignored `target_version`) | `/history/restore` (operator-confirmed, dry run, reversible) + the integrity monitor's rollback |
| 11 MethodologyFetch | SearchByTopics | `GetMethodologiesByTopics` implemented in `query.rs` (declared, never handled): stored context.topics overlap |
| 11 / 13 | GetRecent / GetPopular / GetByCategory (read a legacy side index; `local/methodologies/index.json` does not exist) | new `ZSEIQuery::ListContainersByType` (an unknown type is an error) + callers read stored hints and categories; added to ozone-mcp READ_QUERIES |
| 11 / 13 | GetById, keywords, signature, GetForTask, GetByModality | GetContainer, GetMethodologiesByKeywords, SearchBlueprints(ByKeywords), host stages |
| 20 TextAnalysis | stats + Flesch RE, FK grade, Gunning Fog, ARI (+ MATTR-50 and the sentence / syllable rules from the graph tool's text.py) | `modalities/text/readability.rs` + `TextModalityAction::Readability` (raw values, no clamping, basis stated; 4 tests) |
| 20 | deterministic Normalize | `normalize_whitespace` + `TextModalityAction::NormalizeWhitespace` (fixes the source's bug that collapsed every paragraph break) |
| 20 | NOT ported (stated) | DetectLanguage (a 5-language word list defaulting to English: an invented default; LID = Lexicon path); overlap chunking (the text engine deliberately has no overlap); keyword stoplist (doctrine). Covered: keywords / entities / topics → the text engine; FindSimilar → similarity.rs; BuildAMT → host amt.rs |
| 18 CodeAnalysis | `parse_build_output` | `modalities/code/build_log.rs` + `CodeModalityAction::ParseBuildLog` (rust incl. bare errors + warning locations, tsc, gcc / clang / go colon form, unstructured lines kept; 2 tests) |
| 18 | NOT ported (stated) | BuildAndCheck / OnFileSave ran any `sh -c` unsandboxed and uncapped (it violates the build-guard rule; its ZSEI wire format never worked). Builds = `build_guarded.sh` / security-mcp build_guard. Complexity / parse / deps / similarity already in the code engine |
| bug found | `CodeModalityOutput::default()` lacked `rust_parse` + `similarity` (a compile error from 11-25 / 26) | fixed; every manual Default impl in all crates scanned: none other incomplete |
| 16 ZeroShotSimulation | Simulate / Validate* / CheckGaps | host `stage_4_zero_shot_simulation`, `peer_import::validate_methodology_body`, `registry::validate_blueprint`, `close_capability_gaps`. PreviewOutput was canned ("<type output>") |
| 25 BrowserNavigation | navigate / snapshot / click / type / scroll / eval / screenshot / sessions | browser-mcp (allowlist, origin guard, eval off by default). **GAP recorded:** Xvfb virtual display + x11vnc view (headful browser on a server) → browser-mcp design item |
| 26 IntegrityCheck | checks of `local/<id>.json` with md5 (not the host layout); CheckSubtree checked the root only | VerifyIntegrity, the integrity monitor `run_check`, blake3 snapshots, rollback + impact analysis, `/history/*` |
| 28 ExternalReference | its own side registry; health = file existence (URLs "would need HTTP") | 30 / 31 / 32 Refresh + GetStatus, file_beacon, `GetExternalReferences` (now real). Per-project health summary = caller-side |

### 8.2 Read, not yet finished when stopped
- **33 Sync:** a separate `sync_state.json` (InitGenesis only writes flags; libp2p is the host's `src/network/mod.rs`: connect / approve / revoke peer, pairing, broadcast, marketplace exchange, status). Remaining check: genesis / bootstrap-peer config and SetSyncMode vs `batch_sync_interval_secs` → record or port, then remove.
- Not yet read: **55** ContextViewer (Register* writes vs host graph routes), **1** Auth (host `/auth/challenge`, `/auth/authenticate`, sessions, pairing; RegisterDevice → the auth device list), **38** DeviceStatus (canned; host /health + monitor), **2** ThemeLoader (does the UI ThemeArea load through it? check before deciding), **24 / 27 / 29** (rebuilt; my decision pending: remove 24 if host hotness ordering covers it; 27 → P2P notify-and-gate in the host; 29 → package_link store), **34** (five host routes: rename / type / primary / unregister / current, then remove), **ROW-only 35 / 36**.

### 8.3 Removal step (NOT done yet for any 8.1 crate)
For 1, 3, 4, 11, 13, 16, 18, 20, 25, 26, 28, 33, 55 (+ 38, 35 / 36 rows, and 24 / 27 / 29 / 34 when decided):
- `git rm` the crate;
- remove its registry / bootstrap / `BuiltinPipeline` (+ name arm) / theme_loader / task_manager / `zsei_data/pipelines/index.json` rows;
- remove any remaining comment references;
- the jurisdiction policy mentions of 16 / 25 (`orchestrator/jurisdiction/policy.rs`): check before removal.

### 8.4 After general: everything still open
- Live fake-success arms (§5).
- `list_devices` 1..999 cap.
- security-mcp tools (capture doc).
- Modality open list (FULL_STATE §13.4): this is NOT complete. Convergence, awaiting-extractor readers, capless OPEN rows, sidecar, CAD, parsers, chemistry, CAP-diar / track.
- Voice (§13.5).
- Feedback / relationships / identity / judgement (§13.6).
- Then consciousness (full capture first).
- Build pass when the operator says go: new tests to compile include readability.rs (4) and build_log.rs (2).

## 9. Third pass completed (2026-11-26, after the stop point): remaining decisions, last ports, REMOVALS DONE
### 9.1 Decisions and ports for the §8.2 rows
| id | verdict | features → where they live now (ported in this pass where marked) |
|---|---|---|
| 33 Sync | removed | Its state was a separate `sync_state.json`: InitGenesis / ConnectBootstrap / SetSyncMode wrote flags only. Real P2P = host `src/network/mod.rs` (libp2p; p2p_port, max_peers, mDNS, batch_sync_interval_secs; connect / approve / revoke peer; pairing; broadcast; marketplace exchange; status) + the `/network/*` and `/pairing/*` routes. **GAP recorded:** no persisted bootstrap-peer list that the host connects to at start (connect is per call) |
| 55 ContextViewer | removed | Its own side indices under `$OZONE_DATA_PATH/context_viewer/`, filled only by its own Register* actions, which nothing called. Host / UI: AmtTreeView, AmtActivitySection, ForkLineageView, `GetCrossModalPairs`, per-walk graph ids, `/graph/index` / `/graph/query` |
| 1 Auth | removed + **PORTED** | Challenge / authenticate / validate = host `/auth/challenge`, `/auth/authenticate`, `validate_session`. Its Logout cleared a session map inside its own process only. **New host `POST /auth/logout`** (`AuthManager::logout` had no route; the UI's logout only cleared local state, so the token stayed valid on the host) + the desktop bridge `auth:logout` (`ui/electron/main.js`, `preload.js`) + the store's `logout()` calls it. RegisterDevice → automatic at authenticate / pairing |
| 2 ThemeLoader | removed | Hard-coded theme metadata. The home dashboard and its tabs = `ui/src/themes/home_dashboard`, `pipeline-ui.tsx`; components = host `/pipeline/ui-component`; registry = `/pipeline/registry`; the chosen theme = config `ui.theme`. **UI-last item recorded:** its `code_editor` theme (tabs Files + Analysis; onFileOpen / onFileSave) was never built in the UI; analysis is now the code engine (101) |
| 38 DeviceStatus | removed | Canned ("Desktop", 25 % CPU). Real values: `/health`, `/monitor/summary`, security-mcp process_top / memory_pressure / hardware tools |
| 24 Reordering (my rebuild) | removed | ReorderByUsage = the stored hints that traversal_ml (17) and hotness already use (trust stored hotness). ReorderByRelevance (cosine over stored embeddings) is what the host's declared-but-UNHANDLED `ZSEIQuery::SemanticSearch` should do. **GAP recorded:** implement SemanticSearch (embedding cosine, caller-set top_k, real filters); the rebuild's code is in git history at `6f0f1a9:assets/pipelines/general/reordering/main.rs` |
| 27 Consensus (my rebuild) | removed | Proposals to share methodologies / blueprints = the host marketplace's notify-and-gate (manifests announced; the receiving operator decides at `/marketplace/offers/decide`; never auto-applied; blueprints private). The §20 "voting consensus" spec is superseded by that doctrine (memory `project_p2p_notify_and_gate`). The rebuild is in git history (`6f0f1a9`) |
| 29 PackageRelationship (my rebuild) | removed + **MOVED** | GetDependents / FindConflicts / GetRelationshipGraph / GetDependencies now live in **package_link (32)**, the owner of the store they read (`relations_action`, `all_package_refs`, new output field `relations`). GetDependencies states the DATA source (registry metadata), never an empty "none" |
| 34 DeviceRegister (my rebuild) | removed + **PORTED** | **Host:** `KeyEntry` gains `device_type` and `primary` (persisted with the key registry; the users map is in memory and rebuilt on authenticate); `AuthManager::set_key_profile` (rename / type / primary; one primary), `current_device`, `all_users`; routes `POST /devices/keys/profile` (operator) and `GET /devices/current` (session); unregister = `/devices/keys/decide {approve:false}` (revokes the key and ends its sessions); register = automatic. `/devices` now covers EVERY user (the 1..999 id scan was a hidden cap) and shows the key profile |
| 35 HomeReturn, 36 TaskViewer | rows removed | No crate ever existed. ThemeLoader's own comment named TaskViewer deprecated in favour of TaskManager (5). Home = the home dashboard theme |
| 48 / 49 | untouched | consciousness rows (operator: consciousness last) |

### 9.2 Removed in this pass (crates via `git rm`, plus registry / bootstrap / BuiltinPipeline + name arms / task_manager name arms / runtime index 78 → 57)
1 Auth, 2 ThemeLoader, 3 ZSEIQuery, 4 ZSEIWrite, 11 MethodologyFetch, 13 BlueprintSearch, 16 ZeroShotSimulation, 18 CodeAnalysis, 20 TextAnalysis, 24 Reordering, 25 BrowserNavigation, 26 IntegrityCheck, 27 Consensus, 28 ExternalReference, 29 PackageRelationship, 33 Sync, 34 DeviceRegister, 38 DeviceStatus, 55 ContextViewer, and rows 35 / 36. Every crate stays readable in git history (`git show d1eb0db:assets/pipelines/general/<crate>/main.rs`).

**General pipelines remaining:** 5 task_manager, 6 workspace_tab, 7 library_tab, 8 settings_tab, 9 prompt, 10 voice, 12 methodology_create, 14 blueprint_create, 17 traversal_ml, 21 context_aggregation, 30 file_link, 31 url_link, 32 package_link, 56 web_search, and spss (no id yet).

### 9.3 Found while removing (fixed)
- **Jurisdiction egress (security):** `pipeline_egress` treated EVERY id in 1..=127 as an audited local pipeline. With ids freed, a pipeline registered later under one would have been judged local without review.
  - "Audited" now means the id EXISTS in the compile-time registry, or in the fixed modality range 100..=127.
  - The 16 and 25 arms are removed; the test now asserts a freed id is unaudited.
  - `src/orchestrator/jurisdiction/policy.rs`.
- **No caller left:** no `.execute(id)`, `get_pipeline_*(id)`, UI `executePipeline(id)` or tool call for any removed id. The remaining name matches are call-site labels ("zero_shot_simulation" is the stage-4 call site, not the pipeline) and comments.

### 9.4 Gaps recorded by this whole review (each an EDIT)
- **ZSEI:** `SemanticSearch` (declared, unhandled); `GetPackageInfo`, `GetURLContext`, `GetContextForTask` (declared, unhandled: they return "Unsupported query type", which is honest). `LinkFile` / `LinkURL` / `LinkPackage` / `UnlinkFile` / `Rollback` variants are declared and unhandled (linking is the 30–32 pipelines; rollback is `/history/restore`): implement them or delete the variants (a decision).
- **Network:** a persisted bootstrap-peer list.
- **browser-mcp:** an Xvfb virtual display + VNC view.
- **UI (last):** a code_editor theme; a device profile editor (the routes exist); a plain log list; the security views.
- **Similar past tasks** (from 23).
