# Test backlog — tests left awaiting + new tests for everything captured (operator 2026-11-19: "the walks, ozone-mcp with Claude as the model being called, all the tests left awaiting and new tests with all this — once completed we come back to those tests to fully test all new captures")

NOT RUN YET as a campaign. This is the plan to execute when the build work is complete. Doctrine (memory + operator): no mocks — test the real thing; drive mini-projects THROUGH Ozone (`ozone_orchestrate` is the prompt; follow with `ozone_walk_feed` / `ozone_walk_mine`; this agent offers itself with `ozone_agent_offer` and ANSWERS the model calls via `ozone_agent_requests` / `ozone_agent_report` — i.e. Claude is the model Ozone calls); never script with the internal token; narrow scope and say what is started/registered; record each result in the graph (study containers / task notes) AND in CHECKLIST.md; verify by independent means (rebuild data, compare to a second source), never trust a self-report.

## 0. How a walk-test is run (the harness)
1. Start the host (`target/debug/ozone-studio`, RUST_LOG=info), `ozone_agent_offer` (capabilities model / code-review / methodology-authoring); helper scripts for pending requests (peek/nxt/loop in the session scratchpad — recreate if cleared).
2. Issue the test prompt with `ozone_orchestrate` (project chat or meta portion); watch with `ozone_walk_feed` + `ozone_run_status` + `ozone_callgraph_*`; answer each durable agent request (JURISDICTION REVIEW, simulate, voice-select, AMT/I-Loop ticks, text-modality calls) with `ozone_agent_report` — yes/no as JSON text (bare YES/NO also parses).
3. Pass = the walk COMPLETES with the expected tool calls recorded (call graph), expected containers/edges in the graph, no confetti dropped, no step silently skipped; evidence captured (container ids, call-graph run ids, log lines).
4. Failure → fix, re-run, record; a test that only passes on a mock does not count.

## A. Tests left awaiting from earlier streams (status as last known)
| ID | Test | How | Pass criteria | Last state |
|---|---|---|---|---|
| A1 | Paused task 532 (meta-chat walk) RESUMES with failure-aware re-simulation (#24) | resume through the run-checkpoint path; answer the re-simulation request | resumes from the failed step, re-simulates before retry, completes | first exercise pending |
| A2 | Ley 172-13 capture walk | `ozone_orchestrate`: capture Art. 80 + data-subject rights via browser_download → document_extract → quote into the DO rule set (graph as text modality, link to DO rule set, record via `graph_container_id`) | official text quoted, graphed, methodology m41394 updated, legal-review recorded | NOT captured (PDF returned no text via browser) |
| A3 | Self-hearing live re-observation | voice loop → audio Identify → ears-mcp | `self_heard` + SoundClass `speech` | DONE 2026-11-18 (re-run after changes) |
| A4 | Chat prompts feed the consciousness and it replies/fires automatically (meta portion + project chat) | prompt in each chat; watch chat_signal → I-Loop → reflection → voiced reply (`speak_chat_replies`) | reflection readable per scope, spoken row, source selection honoured | built, full walk test pending |
| A5 | Call-site expansion adoptions (#1–#13) | per call site: trigger the path, confirm the zero-shot call fires with a registry row and strength-N votes, judgments recorded | each site fires, hits/judgments logged | review done, adoptions not exercised |
| A6 | Provider identity (resolver/menu/containers/edges/ledger) under a walk that uses an MCP/agent step | walk with a provider step + `$step[N].key` reference | provider resolved by id, session carried (no `unknown session ''`), edges + ledger rows | built, regression walk pending |
| A7 | Stage 3 gather noise | trivial prompt; count methodologies gathered + votes | measure ~35 irrelevant methodologies today; target: relevance-gated | OPEN finding |
| A8 | AMT loop after the security-mcp fix | restart host; count re-expansion candidates/requests | no SecurityFinding churn from tool failures | root cause fixed 2026-11-18, restart re-check pending |
| A9 | Vault (phase 1) | `/vault/*` + CLI round trip | secret stored/read through the broker only | built; vault-mcp broker not built |
| A10 | Voice per-source selection | set `[voice] consciousness_sources` / `speak_chat_replies`; produce I-Loop / assistant / chat responses | only selected sources spoken; others `not-selected` with reason | built, not exercised live |
| A11 | Lexicon end-to-end | utterance with new words; `/lexicon/resolve|learn` | pronunciation from the native lexicon, learned entries persisted | done for one utterance; multi-language pending |
| A12 | Roblox sign-in + Studio round trip | operator test with the fixed Cordial; Vinegar first run; `tools/roblox-mcp/studio_roundtrip.mjs` | sign-in completes; real Studio plugin answers a create-part command | waiting on operator |
| A13 | Review-verdict handling | identical call class twice; binary-marker review text | one review per call; marker present; (caching if built) | marker verified; caching not built |  → 2026-11-23: caching built; identical call twice = ONE review (LIVE PASS)

## B. New tests for the captures of 2026-11-17/19 (each driven through a walk, real data)
Each row: prompt to `ozone_orchestrate` (examples) → expected tool calls → graph evidence → viewer evidence where one exists.
| ID | Capture | Walk prompt (example) | Expected | Real data |
|---|---|---|---|---|
| B1 | Image ArtStudy + tile-zone graph | "Study this painting/render and build its graph" | `art_study`/`visual_graph` via /mcp/call with review (marker, not bytes); container `Study[art_study]` + persisted ModalityGraph with ValueZone/PartOf/AdjacentTo/Light/ColourTemperature/ValueKey; sibling edges; keyword + span-out reach it | Vermeer/Caravaggio/Monet/pen drawing, Blender renders (ground truth) |
| B2 | Lines/vanishing points/hue graph | "Find the perspective lines in this image" | graph-mcp lines extractor nodes; VPs match analytic truth on the Blender scene; portraits with no perspective → open item L5 | Blender scene (480,270), Caravaggio |
| B3 | 3D StudyMesh + mesh graph | "Check this model's topology and symmetry" | `mesh_study` (cad-mcp) + graph; counts equal Blender; glTF in WORLD space (Duck 1.655) | Duck, Spot, bunny |
| B4 | CAD study + CAD graph | "What features does this part have?" | `cad_study` + `cad_graph`; 608ZZ = 22×22×7, Sketch→Revolution→Chamfer | 608ZZ bearing, ESP32 STEP |
| B5 | PCB/schematic studies + graph + viewer | "Review this board" | ee_erc/ee_drc/ee_pcb_study on COPIES, components↔nets↔decoupling edges; viewer counts = study counts | KiCad demo boards, Hardware_Lab copies |
| B6 | Music/mix study + audio timeline graph | "Analyse this track" | LUFS = ffmpeg ebur128, tempo/key with alternatives, sections/chords/beats graph; viewer tempo = tool tempo | CC-licensed track with annotations (private mp3 only on operator OK) |
| B7 | Ears identify + self-hearing + consent gates | voice loop utterance; attempt `ears_listen` with settings off | Speech SoundClass; listen REFUSED unless mode + consent | live |
| B8 | Camera | `camera_status`, consented push capture | refused by default; frame returned only with operator-set consent; frame deleted | live camera (operator enables) |
| B9 | EEG/BCI real data | "What does this recording show?" | spectral study on Sentdex (32 sessions, within-session left/right p=0.26, none-vs-LR p=0.003) and KaraOne MM05; graph of channels/windows/bands | Cerebrix Sentdex + KaraOne |
| B10 | Video + cinema + VFX chain | "How is this clip cut and graded?" | transitions (14 on Sintel trailer, ffmpeg's 6 within 0.1 s), cinema pacing, VFX grain/colour/matte measures | Sintel trailer |
| B11 | Geospatial / DNA / proteomics / chemistry / kinematics / network / hyperspectral / IMU / thermal / depth / control | one walk each: "study this <file>" | published values reproduced (Germany 9 borders; phiX174 genes incl. wrap; hemoglobin 15,247.93 Da mono; caffeine C8H10N4O2; R2D2 FK; karate club stats; Indian Pines confusable classes; HAR walking not static; FLIR E96; Middlebury depth; Coupled Electric Drives nonlinear flag) | ~/ozone-data/real (manifest) |
| B12 | Radar / sonar / haptic / EM / stack-up / biology / music-truth (NOT BUILT YET — tests defined when built) | per RESEARCH_AND_SEARCH_CAPTURE §5–§6 | radar ranges 1.17/1.80/1.99 m reconciled; biology: QC/normalisation, Newick clades, FFL motifs vs null | open |
| B13 | Text / code / math studies + graphs | "Map this book/this repo/this derivation" | Alice: 12 chapters, top entity Alice (316); code: tree-sitter functions/complexity + macro calls; math: sympy simplify/solve known answers | Alice (public domain), this repo's Rust/JS, textbook problems |
| B14 | Affinity table + runner | `affinity_status`, `affinity_run` on one file per modality, then scan ON for a watch dir (opt-in) | table marks `registered`; job id + `affinity_job` results; scan only when enabled AND a row is `scan`; nothing auto-runs by default; camera/mic never auto | live |
| B15 | Study recorder + readMetrics | record a large study | no truncation; rebuild from topics identical; missing piece → null | 14.7 KB study |
| B16 | Study→subject / sibling edges | two studies of one file + a `File:` container | References/ReferencedBy/RelatedTo both ways; no invented edge when no file container | live graph |
| B17 | Graph fan-out + search | `SearchContainersByKeywords` + host span-out over each graph type | nodes show their label (not Region#7); fan-out reaches structure/spatial/flow/similarity edges | graphs recorded in B1–B13 |
| B18 | Jurisdiction review input | any image/audio tool call through /mcp/call | review text contains the size+hash marker, never bytes; one review per call | live |
| B19 | UI viewers | open each file type in the UI | mesh/PCB/schematic/image/audio/CAD-mesh counts equal the pipelines; layered view with ≥ 2 layers (missing test); selection bus links graph ↔ geometry (panels not wired yet) | real files from the manifest |
| B20 | Supervisor + registry | restart host; `ozone-studio mcp list` | ports 3220/3240/3283–3289 spawned by the supervisor; no stale stdio stubs (security-mcp stub still open) | live |
| B21 | Settings + guard security | operator-only `/mcp/tools/settings` and `/modality/affinity` POST; loopback guard on every tool server | tools/pipelines can never set consent; direct calls without the internal token refused | live |
| B22 | Roblox tool | `roblox_status/launch/logs/stop` with `allow_launch` off then on | launch refused when off; logs redacted | live |

## C. Regression suites to run first (before any walk)
`cargo test --lib` (378 at last run); pipeline suites: image (25), 3D (48), audio, voice (14), others via `CARGO_TARGET_DIR=target/pipelines cargo test --release` in each modality dir; Python: tools/craft-mcp tests (36 + real-data additions), tools/graph-mcp (31 extractor + 9 tool + opt-in FreeCAD/host fan-out), tools/ee-mcp (pcb_study, music_study), tools/cad-mcp self-test (FreeCAD), `ui`: `npm run build`, typecheck, viewer tests (53); engine-bridge `npm test`.

## D. Open items that block a test (fix first)
Radar/sonar/haptic/EM/stack-up/biology studies not built; Ley 172-13 text not captured; review caching; security-mcp stdio stub; layered-view rendered test; graph panels ↔ selection bus; Roblox operator steps. See docs/SESSION_CAPTURE_REMAINING_WORK_2026-11-19.md.
