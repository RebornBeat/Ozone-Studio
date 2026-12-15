# Modality → Tool/MCP Affinity Guide (2026-10-30, operator directive)

> **STATE NOTE 2026-12-01 (later) — the rules a new or extended modality follows now (everything below predates them):**
> 1. **Windows:** size every model call to the READING window (`OZONE_READING_WINDOW`): independent items → `shared/window_batch.rs`; pairs → `semantic_relations::windows_for` (or `all_pairs_plan`); grouping → windows + union-find; text keeps its own chunking (`docs/WINDOWS_AND_CHUNKS_REVIEW_ALL_PIPELINES_2026-12-01.md`). No `.take(N)` / `truncate` / `MAX_*` on data.
> 2. **Static rules only NOMINATE:** a measurement stays static and is stated on the edge; a judgement is a call site (`shared/judge.rs`, strength-N yes/no with the real evidence; failures re-asked, never counted) — `docs/WINDOWS_PER_MODALITY_AND_CALL_SITE_EXPANSION_METHOD_2026-12-01.md`.
> 3. **Relationships:** every declared edge type is emitted, derived by a rule (`assets/graph_derivation_rules.json`), RESERVED with a reason, or listed in `to_emit_next` (`assets/pipelines/modalities/reserved_edge_types.json`; check with `tools/relationship_audit`) — none silent.
> 4. **No invented values:** a failed call is absent (Option / honest text), never a default label or number; measurement belongs in the modality engine.
> 5. **Hits:** every verdict is a row in `judgment_samples.jsonl` (automatic through `judge::verdict_record`); hits are never rotated or limited.
> 6. **UI:** add the modality's new node / edge types to `ui/src/graphRenderers/<modality>Nodes.ts` / `…Edges.ts`.
> 7. **Ledgers:** NOT_BUILT_REGISTER, TEST_ROWS_PER_EDIT, ZERO_SHOT_CALL_REGISTRY, CALL_SITE_EXPANSION_REVIEW, CHECKLIST (additive).

> The doctrine (RUN-VS-TOOLS, parity manifest): content arrives → **the
> modality runs itself on it first** (its pipeline — the owning analysis →
> the base graph) → **tools/MCPs run ON TOP as guests**, extending the same
> graph (every addition ripples into the graph-native expansion). This guide
> is the per-modality affinity map: what exists TODAY, what's specified, and
> the new findings to look into. The affinity TABLE (the operational registry
> with `autostart: none|mcps|scan` rows) builds from this guide (registry §7).

## The affinity map (all modalities)

| Modality (pipeline) | Owning run | Tools/MCPs that run on top — TODAY | Specified / to look into |
|---|---|---|---|
| Text (100) | text pipeline: chunks, entities, topics, grammar edges | web tools, shared-context reads; extraction harvest | domorpher-core's extraction/instruction behind domorpher-agent (`domorpher_extract`) |
| Code (101) | code pipeline: functions/classes/edges | code-mcp (callgraph), code-graph-mcp (cross-file Python), git-mcp, terminal-mcp | cross-file edge build (T-C4's boundary); per-repo scan auto-run |
| Image (102) | image pipeline: bit depth, sRGB, composition (LIVE on EU) | **visual-mcp: yolo_detect/yolo_graph/yolo_segment/depth_graph** (graph-expanding; needs ultralytics); browser/farm screenshots via `/capture/ingest_image` (LIVE) | detection-model registry (§11.6 fan-out — N models, one graph); screenshot→ingest auto-run (X1a) |
| Audio (103) / Sound (110) | audio pipelines | — none registered today | whisper/analysis MCP (whisper_rs is already a pipeline dep) — NEW FINDING: the transcriber wants an MCP face |
| Video (104) | video pipeline | ffmpeg via terminal-mcp | frame-extraction → image-modality chain (video → frames → 102 fan-out) — NEW FINDING |
| Math (105) | math pipeline | — | proof-graph tools; the `.tex` routing (now canonical Math) makes pdf+tex unify here |
| Chemistry (106) / DNA (107) | chemistry/dna pipelines | — | domain MCPs (tool faces over the pipelines) — the 134 third-party tools may already carry some; audit against the affinity table |
| EEG (108) | eeg pipeline | — | same audit |
| 3D (109) | 3D pipeline | **bridges (:3210): blender_create_object/set_transform/bake/export**; threed-mcp (:3250) | Blender render → image-modality chain (BL9); glTF round-trip via the farm |
| Biology (111) / Proteomics / Haptic / Thermal / Depth / IMU / Geospatial / Electromagnetic / BCI / ParametricCAD / Kinematics / ControlSystems / NetworkTopology / Radar / Sonar / Hyperspectral | their pipelines | — none registered today | **THE AUDIT**: the fleet table lists dna/chemistry/proteomics/geospatial/mesh MCPs as "never recorded" — run their contract (MASTER_TEST_GUIDE L6) and fill this column for real |
| Web/pages (via FileReference + text) | the hosting modality's run | **browser-mcp (:3280), browser-farm-mcp (:3281), domorpher-agent (:3283 — skeleton)** | the google.com DOM-field harvest: domorpher-core turns the DOM into the traversable field |
| Any (cross-cutting) | — | terminal-mcp, git-mcp, web-mcp, ozone-shared-context (16 coordination tools), security-mcp, p2p-bridge | every tool call is modality-tagged at registration so the affinity table can key on it |

## The three operational rules

1. **Modality first, tools second.** A tool result that wants graph presence
   enters through the hosting modality's run (the ingest pattern) or as
   typed additions to its graph — never a side graph.
2. **The affinity table is declarative and per-install.** Rows:
   `{modality, tool, autostart: none|mcps|scan}` — `mcps` boot-spawns the
   modality's MCPs (supervisor pattern), `scan` auto-runs the tool over new
   un-analyzed content (X11: drop a PNG → yolo_graph, hands-free).
3. **Everything through `/mcp/call`.** Auto-run or operator-invoked, the
   call is metered, gated, rippled — the affinity table never creates a
   bypass.

## New findings to look into (captured, not built)

- **F-NEW-1**: the fleet's dna/chemistry/proteomics/geospatial/mesh MCPs have
  never been contract-tested — the affinity table's biggest empty column.
- **F-NEW-2**: audio/sound have NO tool face at all; whisper_rs in the
  pipeline deps suggests a transcriber MCP is near-free.
- **F-NEW-3**: video → frames → image-modality fan-out is the natural
  multi-modal chain (one video, N image graphs, one scene graph).
- **F-NEW-4**: tool calls should STAMP their modality scope at registration
  (capability tags today: `platform:linux/x64`) — add
  `modality:<name>` tags so the affinity table and the ripple scoping can
  key directly.

## 2026-12-15 update
- **The runner exists** (`tools/affinity-runner`): the table says what CAN run on a modality, the runner runs a row's tools on a file (`affinity_run {path, modality?, tools?}`) or, when `tool_settings/affinity-runner.json` is `enabled:true` and a tool has `autostart:"scan"`, on new files in watched folders (`max_per_tick`, `spacing_s` protect the quota). Each call is a metered, jurisdiction-gated `/mcp/call`; the tools record their own studies into the graph. Default: nothing runs unasked.
- **Missing rows (13)**: EEG, BCI, radar, sonar, thermal, IMU, haptic, hyperspectral, electromagnetic, depth, control, biology, sound have no row; image / audio / text / 3D / CAD / electronics / video / geospatial / dna / proteomics / chemistry / kinematics / network / signal / code / math do. Rows carry the modality's own pipeline number; ten of the sixteen have none yet.
- **Chains** (vfx_integration_check, cinema_review, blender_to_cad_to_pcb) are prose with `not_built` lists; they become executable sequences of routed calls.
- **YOLO** is a tool for the image modality: it nominates objects into the image graph; its per-box score is the detector's own measure (never read as confidence) and a box that matters is confirmed by the yes/no judge. `visual-mcp` runs its own `.venv` Python and the weights in its folder, with no inference time limit (fixed 2026-12-14; measured 68 % of reported correct, 53 % of labelled found on 50 COCO images).
- **Cross-modal links**: the per-pipeline cross-modal edge types (67 declared) point at placeholder reference nodes inside one graph; real links between graphs are written by a host step (rule nominates from stated evidence per modality pair, yes/no judge, typed edge in both containers): docs/CROSS_MODAL_EDGE_LINKS_AND_AUTO_RUN_2026-12-15.md.
