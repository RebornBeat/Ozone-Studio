# FULL STATE — everything completed and everything left (captured 2026-12-02, HEAD 951cd57)

This is the one summary document. Detail lives in the ledgers named at the end; nothing here supersedes them.

## 0. How far to trust this
- **Nothing since 2026-11-30 has been compiled or tested.** "Built" below means EDITED.
- What was checked: every changed Rust file parses (`rustfmt`, syntax only: type and borrow errors are still possible); UI `tsc --noEmit` exit 0; the relationship ledger audit is clean; changed JSON files parse.
- 163 commits since 2026-12-01 00:00; 135 files changed, 12369 insertions(+), 969 deletions(-). No file deleted or renamed. No function, type or test that existed before is missing from the tree.

## 1. COMPLETED (edited)
### 1.1 Host and orchestrator
- Judgement flow: gate, compliance (with re-ask backoff), simulation and blueprint read in spans with asymmetric merges; branch coverage; step capability-gap identification and closure; tool nomination, strength-N tool judgement and tool proposal; graph-first methodology gathering; resolve Auto → text Path 3.
- Privacy indicator (`/privacy/status` + chip, separate from P2P); AMT graft provenance (`/amt/grafts`); graph derivation engine (`/graph/derive`, rules file, 7 rules); span-out score floor 0.
- Cross-modal links fixed (one payload per executing pipeline; typed `References` / `ReferencedBy`); judgement flag set at the pipeline seam; `/zsei/stats`; `/capture/judgment-rollup`, `/capture/rejected-candidates`, `/capture/stalls-and-retries`, `/capture/code-relations`.
- Automatic judged code relations: SimilarTo after each code graph (one run per project at a time, verdicts reused by source fingerprint) and Refactors from the version history diff.
- Specialist readers routed ADDITIVELY (§2).
### 1.2 Text
- Path 3 default (sentence listing verified, corrections validated, boundaries nominated then voted); validated cross-sentence relations including far pairs by shared entity; strength-N vote on every grammar edge; Follows / Precedes / Contains / ContainedBy / paragraph and section structure; coreference merge across chunks; paragraph confirmation against the graph; entities and topics by traversal; modality-reference nodes with `linked_graph_candidates`.
### 1.3 Windows, caps, call sites
- Smallest-chain reading window; shared `window_batch`, `judge`, `model_call`; caps removed or replaced by chunking across the modality crates (voice loop and context aggregation included); judgement sites in ~25 modality crates.
### 1.4 Code pipeline
- `DependsOn` with manifest / lockfile kind and imported-item call counts; `Tests`, structural test coverage, documentation coverage; fan-in / out / recursion; same-file and cross-file type references; judged architecture layer and design pattern; judged SimilarTo / AlternativeTo / RelatesTo / Refactors (chunked pieces for long sources); native Python (`pysyn`) and Rust (`rustsyn`) paths with data flow, both off by default, with an automatic parity log.
### 1.5 Native readers (2026-12-02)
- biology `ReadKgml` and `ReadSbml`; dna GTF behind `ReadGff`; network `ReadNetworkConfig` (ip route, iptables-save, lldpctl keyvalue, resolv.conf, ip tunnel); dna `ReadGff`; proteomics `ReadInteractions`; kinematics URDF transmissions; 3D glTF skins and animation channels; geospatial `ExtractPlaceReferences`, and geocoding now through geospatial-mcp instead of a model's guess.
### 1.6 UI
- Review store (rejected candidates, unparsed replies, stalls, retries, judgements by kind, code relations); privacy chip; graft view; ZSEI status item; renderers: text, code, image, math current, and a generic edge renderer for the others driven by a generated file.

### 1.7 Added after this capture (2026-12-02)
- Readers: biology `ReadSbml` (catalyst / inhibitor only where the sboTerm says so) and `ReadGmt` (gene PartOf set); GTF behind dna `ReadGff`. All routed additively (`.sbml`, `.xml` with `<sbml`, `.gmt`, `.gtf`).
- UI: the speaking waveform was random data; now a uniform activity pulse.
- Older checklist items S2 / S6 / S7 / S9 already had edits (T4 / T7 / T5 / T2); noted in CHECKLIST, not ticked (no live run).

### 1.8 Later on 2026-12-02
- Code: dependency version constraints and features from the manifest; imported items also count type-annotation and inheritance uses.
- Readers: biology `ReadBioPax` (`.biopax`, BioPAX `.owl`). Math: `Requires` between labelled statements. Relationships now 469 emitted / 121 reserved / 7 derived / **73 to emit** (§6.2's table predates the last items; the ledger JSON is authoritative).
- Syntax check note: run `rustfmt --color never` (a coloured internal message had not been counted). `math/main.rs` has a rustfmt "trailing whitespace" internal message that predates this phase; it is not a syntax error.

## 2. Routing (decided 2026-12-02: additive, multi-modality cross-reference)
A file keeps its ordinary graph; a native reader adds a second, linked graph. Table and transition rule: `docs/WORKSPACE_EXTENSION_MATRIX_2026-11-26.md` (last section). Already-processed files gain the specialist graph at their next trigger.

## 3. Replaced behaviour (old path NOT kept — listed so nothing disappears silently)
- Geospatial `Geocode` / `ReverseGeocode`: model-guessed coordinates → the geocoder tool (no fallback).
- Geospatial relationship inference: 25-node threshold / 12-node chunks / 80-character cut → all pairs planned to the window.
- Hyperspectral absorption features: a model prompt over a 20-point sample → native measurement over the whole spectrum.
- Model-made values removed: geocode `importance`, biology enrichment FDR from a score, BCI defaults, sentiment 1/3 split, heuristic network metrics, invented default labels.
- Fixed caps replaced: first-N takes in voice loop, context aggregation and modality prompts; the 3D 256 MiB bound (now derived from memory — still a refusal above it).
Everything else superseded in design stays as legacy (regex code paths, text Paths 1 / 2, `code-graph-mcp`).

## 4. New files
- assets/graph_derivation_rules.json
- assets/pipelines/modalities/biology/kgml.rs
- assets/pipelines/modalities/code/pysyn.rs
- assets/pipelines/modalities/dna/gff.rs
- assets/pipelines/modalities/network/netconf.rs
- assets/pipelines/modalities/proteomics/sif.rs
- assets/pipelines/shared/judge.rs
- assets/pipelines/shared/model_call.rs
- assets/pipelines/shared/window_batch.rs
- docs/CODE_CALL_GRAPH_REDUNDANCY_LEDGER_2026-12-01.md
- docs/EDIT_MANIFEST_2026-12-01.md
- docs/FULL_STATE_AND_ALL_LEFT_2026-12-01.md
- docs/MASTER_OPEN_ITEMS_2026-12-01.md
- docs/MODALITY_RELATIONSHIP_GAPS_ALL_2026-12-01.md
- docs/MODALITY_RELATIONSHIP_GAPS_DECISIONS_2026-12-01.md
- docs/TEXT_PATH3_COMBINED_DESIGN_2026-12-01.md
- docs/TEXT_RELATIONSHIPS_AND_GRAMMAR_REVIEW_2026-12-01.md
- docs/TEXT_WINDOWS_PATHS_AND_VOTES_REVIEW_2026-12-01.md
- docs/TO_EMIT_NEXT_TRIAGE_2026-12-01.md
- docs/WINDOWS_AND_CHUNKS_REVIEW_ALL_PIPELINES_2026-12-01.md
- docs/WINDOWS_PER_MODALITY_AND_CALL_SITE_EXPANSION_METHOD_2026-12-01.md
- docs/WINDOWS_SPANOUT_FANOUT_SEARCH_HITS_AND_CAPS_2026-12-01.md
- docs/evidence/full-review/REMAINING_2026-12-01.md
- src/graph_derive.rs
- src/orchestrator/code_relations.rs
- src/orchestrator/specialist_readers.rs
- src/privacy.rs
- tools/relationship_audit/gen_ui_emitted_edges.py
- ui/src/components/PrivacyChip.tsx
- ui/src/graphRenderers/emittedEdgeTypes.json
- ui/src/views/capture/ReviewStoreView.tsx

## 5. Switches (environment)
| Switch | Default | Meaning |
|---|---|---|
| OZONE_READING_WINDOW | smallest chain window | reading window exported to pipelines |
| OZONE_SPAN_OUT_SCORE_FLOOR | 0 | span-out score floor |
| OZONE_PRIVACY_WINDOW_SECS | 900 | privacy chip look-back |
| OZONE_GRAPH_DERIVE_RULES | assets/graph_derivation_rules.json | derivation rules file |
| OZONE_JUDGE_INJECT | on | set `judge` on judged modality actions |
| OZONE_CODE_RELATIONS_AUTO | on | automatic SimilarTo |
| OZONE_CODE_REFACTORS_AUTO | on | automatic Refactors from history |
| OZONE_CODE_PYTHON_NATIVE / OZONE_CODE_RUST_NATIVE | off | native code paths |
| OZONE_CODE_PARITY | off | log regex-vs-native differences |
| OZONE_TEXT_GRAMMAR_EDGE_VOTES | on | vote on each grammar edge |
| OZONE_TEXT_ENTITY_TRAVERSAL / OZONE_TEXT_TOPIC_TRAVERSAL | on | traversal nominators |
| OZONE_3D_MAX_FILE_BYTES | derived | 3D size bound override |
| OZONE_SOURCE_PATH | set by the text pipeline from its Analyze file path | source path on rejected-candidate rows (was never set; wired 2026-12-02) |

Switches that default ON and cost model calls: judge injection, SimilarTo, Refactors, grammar-edge votes, entity and topic traversal.

## 6. LEFT TO COMPLETE
### 6.1 Gates (nothing else can be called working before these)
1. Host build (`-j1`, memory cap, build guard); every crate in `EDIT_MANIFEST_2026-12-01.md` (the code crate gained `quote`; its lock file updates offline).
2. Rust tests (27 new test functions added in this phase, plus earlier ones).
3. Live rows: `MASTER_TEST_GUIDE` §30 and `TEST_ROWS_PER_EDIT.md`.
4. Parity: Python native vs regex vs `code_worker.py`; Rust native vs regex. Then decide the defaults.
5. Text Path 1 / 2 / 3 comparison on the same files.
6. EU sync and push: only on the operator's go.

### 6.2 Relationship types (468 emitted, 121 reserved with reason, 7 derived by rule, 74 to emit)
| Modality | Count | Types |
|---|---|---|
| 3D | 7 | DrivenBy, Drives, KeyframeAt, CollidesWith, CachedAs, ShaderConnectsTo, UVLayerOf |
| CAD | 7 | ParametricDrivesFeature, ConstrainsComponent, ToleranceChain, GDTAppliesTo, DatumOf, RequiresMaterial, MatesWidth |
| biology | 8 | Transcribes, ExpressedIn, OccursIn, CommunicatesWith, LigandReceptorOf, LocatedIn, CorrelatesWith, PhenotypeOf |
| control | 4 | Stabilizes, OutputsTrajectory, FeedforwardTo, NoisyFrom |
| depth | 4 | SurfaceGeometryOf, FillsVolume, ReconstructedFrom, RegisteredTo |
| dna | 1 | HomologousTo |
| electromagnetic | 5 | ObstructedBy, ReflectsFrom, AntennaPatternOf, TemporallyCorrelatedWith, PropagationModelOf |
| geospatial | 3 | LocatedAt, ServedBy, OnRoute |
| haptic | 5 | CharacterizesMaterial, CorrelatesWithNormal, SlidesOn, IdentifiesMaterial, DeformsUnder |
| hyperspectral | 2 | SimilarSpectralCurve, ClassifiedAs |
| kinematics | 2 | GearMatesTo, BioKinematicToMecha |
| math | 2 | Requires, References |
| network | 3 | LoadBalancedBy, AdvertisesPrefix, ForwardedBy |
| proteomics | 1 | CoexpressedWith |
| radar | 6 | DetectedAtRange, InterferesWith, DerivedFromPulse, DerivedFrom, VersionOf, RefinesTo |
| sonar | 9 | DetectedAtRange, ReconstructsTo, PenetratesTo, MovingWithVelocity, BeamformedFrom, ShadowedBy, PropagatesThrough, ScatteredBy, RefractedBy |
| sound | 3 | ReconstructsTo, DerivedFromRawWaveform, PropagatesVia |
| thermal | 2 | ThermalBridgeTo, HeatFluxThrough |

Reasons per type: `reserved_edge_types.json` (`to_emit_next_reasons`); reader inventory: `TO_EMIT_NEXT_TRIAGE_2026-12-01.md`. J12 (a recorded graph per modality) also needs live runs.

### 6.3 By area
- Code: `MASTER_OPEN_ITEMS` §H (graph-level data-flow nodes, JS/TS flows, other lockfiles, `Method` nodes decision, identifier references beyond annotated types, one-line Python bodies, metric quality, code-graph-mcp retirement checklist).
- Text: tests for the new votes; comparison runs; hub-node topics.
- Windows / size: 3D streaming readers (a real design); per-modality threshold review (audio, proteomics, IMU, control, EEG, geospatial, haptic, BCI, EM, 3D — image and video done).
- Call sites: threshold → judged rows from 118; the 18 "NEEDS SITE" register rows not covered by this phase; BCI labelled data; biology pathway membership.
- Hits: learners (decided: never pre-answer a vote; needs live verdict volume and a held-out evaluation).
- UI: J16; contribution counters (no real source yet); node styling for modalities without a renderer; App.css duplicate selectors (needs a visual pass); verify list (CHECKLIST 191–198, L204–L209).
- Routing: (GTF, SBML, GMT and BioPAX readers built after this capture); network dumps without a recognised first row. (Corrected: the link step reports no route at all, only rejections.)

### 6.4 Older open work (NOT re-audited in this phase — carried as recorded)
`docs/evidence/full-review/NOT_BUILT_REGISTER.md`:
- A. Partially built — what is left
- B. Not built — by priority (P1 first)
- C. Not built — edits that live in other documents (no row in the edit tables above)
- D. Not run / not observed (gates and tests)
- E. Not reviewed (operator-deferred) — to be done by Ozone's own graph traversal
- F. Decisions still open (each blocks the edits named)
- G. Added 2026-11-15 (after the methodology apply)
- H. Jurisdiction review redesign (operator 2026-11-15; docs/JURISDICTION_REVIEW_REDESIGN_2026-11-15.md) — none built
- I. Status of J0–J6 after live run 02 (2026-11-15)
- J. P2P and the 4 pending methodology updates (2026-11-15)
- K. Gates inside the simulation loop (operator 2026-11-15; docs/GATES_IN_SIMULATION_LOOP_2026-11-15.md) — none built
- L. 2026-11-27 → 11-30 (additive; levels: PARSE-ONLY / COMPILED / UNIT-TESTED / REAL-DATA / LIVE)
- M. DECISIONS 2026-11-30 (operator: "you decide on all open")
- N. EDITS 2026-11-30 evening (operator: "leave it running … ensure all captured and all edits before restart; no omission, no work dropped")
- P. VOICE BOX: every open item carried from the voice ledgers (2026-11-30 reconciliation; levels exactly as each ledger records them)
- Q. CALL SITES DESIGNED, NOT BUILT (CALL_SITE_EXPANSION_REVIEW §A "NEEDS SITE"): 18, to BUILD (operator rule: nothing stays designed-only)
- R. Restart build window: STOPPED on the operator's instruction ("no build, no test", 2026-11-30 ~23:25 UTC); partial results, exact
- T. DECISIONS 2026-12-01 (operator: "never kill — pause and resume … keep yes for review … you decide on all other open decisions … ensure al
- U. OPERATOR RULINGS + EDIT PHASE (2026-12-01 ~15:50 UTC: "provider down … of course it's paused … pause/resume properly … path 1 and 2 are mor
- V. 2026-12-01 third pass — captured (additive)
Also: CHECKLIST.md has 49 unticked boxes; `DESIGNED_NOT_BUILT_REGISTRY.md`; voice ledgers (register §P).

## 7. Soft spots to watch at the first build / run
- Uncompiled code at this volume will produce type errors; expect them first in the new readers, `pysyn`, and the code pipeline.
- Cost: the default-on switches multiply model calls; the automatic code relations grow with project size (only new or changed pairs are judged).
- `linked_graph_candidates` names a graph a text span MAY be about, not a verified per-span link.
- The silent regex fallback when `rustsyn` cannot parse a file.

## 8. Decisions taken in this phase
Hits never pre-answer a vote · cross-modal truth is the container pair · keywords by traversal is not a build · host trimmed context stays context · image / video thresholds are measurements · SimilarTo runs automatically · no whole-pair verdict from pieces · native code paths stay off until parity · routing is additive.

## Ledgers
MASTER_OPEN_ITEMS_2026-12-01.md (current list) · FULL_STATE_AND_ALL_LEFT_2026-12-01.md (§1–§24 history) · EDIT_MANIFEST_2026-12-01.md · TEST_ROWS_PER_EDIT.md · NOT_BUILT_REGISTER.md · ZERO_SHOT_CALL_REGISTRY.md · reserved_edge_types.json · CHECKLIST.md

## 9. Second capture (2026-12-02, HEAD be9cefd) — all prior states carried
- **Every earlier state / status / ledger document is carried VERBATIM** in `docs/CARRIED_OPEN_ITEMS_ALL_PRIOR_STATES.md` (generated by `tools/state_capture/carry_open_items.py`): 28 state / ledger documents = 3952 lines, plus 133 other documents = 501 self-marked open lines. Status there is as recorded on each date, NOT re-verified; many are built since. That file is the guarantee nothing dropped; §6 above and `MASTER_OPEN_ITEMS` are the curated view.
- Totals since 2026-12-01 00:00: 168 commits; 139 files (+12,985 / −974); 34 added, 0 deleted, 0 renamed; Rust 72 files (+7,737 / −583); UI 17 files; docs 37 files; 25 modality and 3 general pipelines touched; 30 new test functions; relationships 468 emitted / 121 reserved / 7 derived / 74 to emit.
- Verification unchanged: not compiled, no tests run, no live run. Mechanical shape check COMPLETED: `tools/edit_check/shape_check.py` (struct fields incl. `Self {}`, uncovered enum variants, argument counts, undeclared modules / missing Cargo dependencies, broken `#[path]`) — 0 findings on the tree; each kind except enum variants was shown to fire on a planted defect in a throwaway copy. It is not a type checker.
- Also after the second capture: lockfiles yarn / pnpm / poetry / Pipfile / go.sum and manifests go.mod / pyproject; import aliases counted and kept; uncommitted work of 9 old agent worktrees preserved as patches in `docs/evidence/worktree-snapshots-2026-12-02/` (not merged; mostly already in main, not proven line by line).

## 10. 2026-12-03 capture (all EDITED: not compiled, not tested, not run)

### 10.1 Completed since §9
| what | where |
|---|---|
| JavaScript / TypeScript data flow | code/jsflow.rs |
| Threshold review of the ten remaining modalities; invented values absent; BCI judged sites; no assumed 70 kg body mass; its four leftovers | audio, haptic, electromagnetic, BCI, IMU, 3D |
| Relationships: all 72 captured, 35 built (29 from stated data, 6 judged sites); 505 emitted, 37 to emit | `TO_EMIT_NEXT_ALL_2026-12-02.md` |
| Readers: FreeCAD expressions, `haproxy.cfg`, MaxQuant `proteinGroups.txt`, `bgpdump -m` tables | CAD, network, proteomics |
| Fake successes made honest: kinematics gear / cam / from-CAD; proteomics mass-spec, pathway mapping, PPI network; network routing analysis | |
| Depth plane extraction no longer repeats a plane, has no cap of 10, reports no invented area | depth |
| Checker: enum variant definitions are not struct literals | tools/edit_check/shape_check.py |

### 10.2 Left (the full list stays in `MASTER_OPEN_ITEMS_2026-12-01.md`)
- Build, unit tests, live runs, parity runs: none has happened. This is the largest risk.
- 37 relationship types need a field their analysis does not carry (`TO_EMIT_NEXT_ALL` §C).
- Native producers for the other lists behind the built types (`TO_EMIT_NEXT_ALL` §E).
- Not implemented, now failing honestly (`MASTER_OPEN_ITEMS`, 2026-12-03 stub sweep).
- The six judged sites have not met a real model; each asks about one partner per subject only.
- Stub sweep limit: a fake success that calls other methods would not have been found.

### 10.3 Decisions
- 2026-12-03 operator: no cap on judged volume (co-expression asks one question per protein).

## 11. 2026-12-03 later additions
Data-flow graph nodes and `FlowsTo` (ledger 671 / 506 / 37); transitive dependency sources; `GeocodeReferences`; entity character spans; jurisdiction and methodology traversals uncapped; five invented literals removed; `bgpdump` reader. **What is left, sorted by why: `MASTER_OPEN_ITEMS_2026-12-01.md` §K.**

## 12. 2026-12-03: all relationship types have an emitter
671 = 543 emitted + 121 reserved + 7 derived + 0 to emit (`TO_EMIT_NEXT_ALL` §F). What is left for relationships is producers and a build.

## 13. FULL STATE at the end of 2026-12-03 (HEAD d0e9b9b)
**Completed (EDITED only):** relationships all have an emitter (543 of 671; none left to emit). Native readers: KGML, SBML, GMT, BioPAX, OrthoXML, GFF3, SIF, MaxQuant, MGF, mzML, network dumps, haproxy, bgpdump, `show ip bgp`, pcap / pcapng, ENVI cube and spectral library, STEP PMI, FreeCAD expressions, glTF rig / UV / morph / key times, ESRI grid, point clouds. Built where actions only failed: gear train, cam motion, CAD / 3D import, control export, haptic and control analysis, depth planes, DNA alignment, terrain, exports, radar analysis from CFAR. Fabrications removed (including the EM spectrum bug and several empty successes). Host: specialist routing, analysis → CreateGraph, walk binary-file fix, two traversal caps removed. Code: data flow for Python / Rust / JS-TS with graph nodes, structural patterns, dependency sources. UI: edge and node reality.
**Left, with reasons:** `MASTER_OPEN_ITEMS_2026-12-01.md` §L.

## 14. 2026-12-03 later: current state is `MASTER_OPEN_ITEMS_2026-12-01.md` §M
Ledger 671 = 601 emitted + 63 reserved + 7 derived. Handoff for a newcomer: `docs/handoff/00_START_HERE.md`.

## Appendix — every commit since 2026-12-01 00:00 (oldest first)
- e7d0967 CC: O1 — MALLOC_ARENA_MAX=2 launch default (Electron + service unit); experiment B recorded (arena fragmentation = most of the growth; residual open); S5 graph-on-link single worker never finished a job in short windows
- 6f24803 CC: register S6 (duplicate/self-referential AMTs per restart), S7 (text vote site+exclusion lost on the nested pipeline-9 path), S8 (text call cost on line transcripts); W3 live serving
- 623cb78 CC: register S4 correction (config.toml api_key IS used by chain calls — my earlier statement was wrong), S9 rejected paragraph candidates dropped without review
- 9326e91 CC: register S9 add (line 2 also rejected: transcript heading to zero paragraphs), S4 config.toml decision re-confirmed (leave)
- 7bb2f8a CC: CHECKLIST additive 2026-12-01 (built vs found-live-not-built)
- 872ed43 CC: register S10 — no I-Loop speech this run: BitNet voter never returned a usable YES; voice votes are not captured (gap)
- 5809403 CC: S11 — BitNet CLI prompt in the model's own chat template (EOS ends the turn: 13 tokens/30 s vs ~2k tokens/4.5 min); vote parser reads every answer object (host test pending); register S11
- 6a9d378 CC: S11 fix 2 tested (k_validation 7/7); S5 add karate.gml routed as Text
- 8a7c12d CC: S11b — BitNet CLI stops at its own end-of-turn marker <|im_sep|> and trims end markers; real voice vote 6 min/2047 tokens -> 11 s/11 tokens, clean YES (verified, live)
- da00273 CC: S11c — BitNet keep-warm server route gets the same end-of-turn stop + trim (both optional routes verified with the real vote); voice spoken 13:04 UTC; S12 privacy review (keep-warm URL not classified; no per-call …
- 5328e25 CC: S13 captured — P2P connection and PRIVACY (Local only) are two separate indicators (operator ruling); design + build order, not built
- c6f7059 CC: REMAINING_2026-12-01 consolidated list (A blocking presentation … H decisions) + pointer in ALL_REMAINING
- e588e42 CC: S5 fixed — file_link writes the coarse container modality (fine name in keywords), loud CreateContainer failures, re-link repairs a missing container; 6 real files now have containers (live)
- 77fa8af CC: register S14 (.gml routed text though network has a native GML reader — stale table, operator decision; IMU csv correct per table), S15 (text 1800 s ceiling kills line transcripts; retries restart from zero)
- cc0e95c CC: register T — decisions 2026-12-01 (T1 never kill: pause/resume; T2 rejected candidates kept for review; T3 .gml to native network reader; T4 3-way vote; T5 vote site/exclusion on all paths; T6 voice votes captured…
- 7e0f863 CC: T1 no time-based kill (executor ceiling, progress_bounded, adapter backstop, I-Loop wait) — stalls are warned, never killed; T2 rejected text candidates kept for review; T3 .gml -> graph tool network (native ReadE…
- caf3be5 CC: T6 voice confirmation votes captured (voice_profile_confirm); T7 task executor never walks amt-loop lifecycle records (breaks the InitialBuild self-feeding AMT loop, S6). EDITED
- 0c9fa02 CC: T5/S7 root cause — /model/call exclusion compared chain ids to reported model_used labels (never matched); excluded_chain_id matches every reported label + unit test. EDITED
- 5721239 CC: CHECKLIST additive — S5/S11 live, T1–T11 status
- 74db34a CC: capture all 2026-12-01 edits in every ledger — TEST_ROWS_PER_EDIT rows, ZERO_SHOT_CALL_REGISTRY §41, CALL_SITE_EXPANSION_REVIEW §A 70–79, FULL_STATE §16, GRAPH_PATH_DIVERGENCE §15, PIPELINE_TESTS_NEEDED update, VO…
- 89914f4 CC: test guides fully updated — MASTER_TEST_GUIDE §29 (all pipelines on real files, all flows, monitoring) + LIVE_SURGERY plan §12 (run log, protocol additions); call graph asset regenerated (+voice_profile_confirm)
- 0753f1f CC: regenerate system call graph asset (2026-11-17 → 12-01: + site voice_profile_confirm)
- 5b7f95e CC: register S16 — doctrines vs methodologies (present / missing; new checkpoint methodology from the meta loop)
- 23fbc3c CC: register S17 (keyword_validate: 28,636 failed calls today on the missing env key, never pauses) + S18 (493 calls held as card_number, likely utterance-ID false positive, unverified)
- 0435dc8 CC: W4 live checks — T6 voice votes captured (LIVE-OK); S19 T5 exclusion not effective live (vote reached the proposer via a fallback entry claude-code not in [models.fallback]) — open, evidence recorded
- 3ce62c3 CC: S19/T5b — PromptInput carries exclude_models (serde dropped it on every nested call); prompt rebuilt
- 0cf8b38 CC: S19 live note — last self-answered vote came from a pre-rebuild prompt process (dropped exclude_models)
- b0200a4 CC: capture audit — T5b + S16–S19 + W4 in every ledger (TEST_ROWS, ZERO_SHOT §41, CALL_SITE §A 80–82, FULL_STATE §16, PIPELINE_TESTS, REMAINING, CHECKLIST); prompt unit tests 3/3
- 9a7e42b CC: CALL_SITE §A 83 — T6 voice_profile_confirm capture
- 22421f4 CC: T5/T5b LIVE-OK (votes skip the proposer); S20 BitNet concurrent votes 219–334 s each (local voter on the concurrent route)
- 2c257a3 CC: register S21 — text votes failing on OpenRouter: 429 per-minute on the free pool + router served a tool-call-only model (HTTP 400); T4 urgency
- 9643c92 CC: T2 LIVE-OK (first rejected paragraph kept for review); its votes had failed (S21+S2) — T4 urgent
- d8b2e61 CC: T4 — a failed/unparseable vote is re-asked with backoff (5 s doubling, held 60 s), never counted as no; fail-closed unchanged; test added. EDITED, building
- 7428342 CC: T4 unit-tested (text crate 45/0/1); host build running
- e5c42ab CC: T4 host tests 395/0; release building
- 43e5278 CC: capture audit 2 — T4, T2/T5 live results, S20, S21 in every ledger (ZERO_SHOT §41, CALL_SITE 84–86, FULL_STATE §16, PIPELINE_TESTS, REMAINING B4–B6/C11–C13, MASTER_TEST §29)
- de7b906 CC: close last audit gaps (S20 test row; T5b / S20 in PIPELINE_TESTS)
- baa0a6d CC: W5 host restart — T4 live, verifying
- 7deec16 CC: text windows / paths / votes review (S22) — original intent vs running code: Path 1 window, rejection moves the window, rejected spans lose sentences in the mixed case, SLM→Path2 not wired, T4 holds the window; 7 …
- 0eb38a6 CC: register U — operator rulings (T4 stays: provider down = pause; paths are test options for any model; windows everywhere) + edit-phase list U1–U11 (no build, no test)
- 3d8b914 CC: U0 corrected — routing-not-wired is a real gap; paths 1/2 are for testing to derive a combined default Path 3 for all models; U1 env selector withdrawn (refused, nothing written)
- ba3c308 CC: Text Path 3 combined default — design draft from Path 1/Path 2 strengths (code + live evidence) + confirming test plan; operator review before edits
- 23ea227 CC: FULL_STATE_AND_ALL_LEFT_2026-12-01 — every ledger swept: done-live, E1–E15 to build, grafts vs forks review (merge-back live, UI shows forks not grafts), verify / decide / test / data lists; CHECKLIST additive sta…
- 2d9e53a CC: E1 Path 1 gap coverage (every chunk byte under a sentence) + E2/T1b per-chunk checkpoint resume for text (same key as the reuse store; restores chunk + carries). EDITED, not compiled
- a0052d2 CC: E5/S17 — keyword validation/settle calls carry the meta-chain model (as other loops) and PAUSE the pass on a missing key / no model (resume next pass). EDITED; agent-load consequence recorded
- bb732fe CC: E7/S18 verified (utterance IDs pass Luhn by chance: 8/82) — card detector also requires a card layout + network prefix, test added; E6/S21 no reliable edit (router-side tool-only model, unnamed) recorded. EDITED
- 50801a1 CC: E8/T8/S13 — PRIVACY indicator separate from P2P: host destination record (src/privacy.rs) fed by the jurisdiction classifier for every model + agent call, keep-warm URL classified (S12a), GET /privacy/status, Priv…
- 1cff9cb CC: E12 — AMT graft provenance (metadata on grafted branches + amt/grafts.jsonl + GET /amt/grafts) and the lineage view shows grafts beside forks; stale merge-back v2 labels corrected. EDITED
- 2418137 CC: E11 vault item (b) satisfied by existing code (env fallback + per-child vault env injection); no edit
- 15e14fc CC: E14 review store — GET /capture/rejected-candidates + Capture 'Review store' tab (rejected candidates + unparsed replies); E13 finding: UI plan E2/E4/E5 already built (stale checkboxes). EDITED
- 970d351 CC: E9 — windows/chunks reviewed per site (text windowing kept text-only): OZONE_READING_WINDOW (smallest chain window), shared window_batch.rs for independent items, established windows_for for relations, union-find …
- 3c8cad8 CC: E9 pass 2 — all-pairs window plan (geo/CAD, non-recursive), IMU/BCI time-series carry + keyed answers, sound group join, enrichment query chunking, per-field cuts removed, invented failure labels/defaults removed,…
- a2863c3 CC: E9 5.2 — consciousness gate judges the whole AMT in window spans (asymmetric merge: any Decline, else any non-Proceed, else Proceed); host trim sites reviewed per site (§8). EDITED
- 79f894d CC: E9 §8 batch 1 — compliance and simulation judged per span (asymmetric/lowest merges), request never cut (recorded when over share), rule gate per branch span (intersection); shared split_into_line_spans. EDITED
- 299c9fe CC: E9 §8 batch 2 — previous step outputs newest-first whole (older referenced, never the newest cut), blueprint drafted per branch span with merge, oversize AMT chunks re-chunked keeping provenance. EDITED
- 5d880c9 CC: E14 complete — T1 stall rows + T4 vote re-ask rows captured (stalls.jsonl / vote_retries.jsonl), GET /capture/stalls-and-retries, shown in the Review store tab. EDITED
- 5fe2643 CC: E10 — shared judge.rs (yes/no strength-N judgement site for pipeline crates via k_validation, T4 backoff); §A 57 PCB decoupling judged in CAD ReadKicadPcb (judge flag; unjudged = labelled nominations, judged NO = …
- ec06700 CC: E10 §A 60 — shared model_call.rs (pipeline-9 call + capture for crates without one); eeg SignalWindows judge flag: every |r|-nominated channel pair judged 'functionally related?' (strength-N yes/no, channel eviden…
- 93f39ca CC: E10 §A 62/64 — audio AnalyzeMusic judge flag: each template-nominated chord judged 'is this segment chord X?' with measured chroma + concentration (NO → 'N', basis records the rejection), each novelty-nominated se…
- ba14abc CC: E10 §A 63 — thermal ComputeTileZones judge flag: each detail→PartOf nomination judged with both zones' measured evidence (NO keeps the row, marked rejected; grid.py makes no edge); unjudged PartOf labelled a nomin…
- ed5fbe4 CC: E10 §A 40/41 — structure-file content sniff in the shared route table (.pdb/.ent HETATM-only → chemistry; .cif macromolecular _atom_site with standard residues → proteomics) + file_link judgement for AMBIGUOUS con…
- 7515b34 CC: E10 §A 53/59 — biology ReadRegulatoryNetwork judge flag: each distinct free-text sign label judged activation / repression (neither = unknown kept; FFL coherence recomputed), out-degree upper-quartile nominees jud…
- fc4af20 CC: E10 §A 45 — chemistry borderline bonds: infer_bonds records pairs within ±0.15 Å of the rule cutoff; AnalyzeMolecule judge flag judges each 'is there a covalent bond?' (YES adds/keeps, NO removes; bond_dir kept al…
- 03acc15 CC: E10 §A 48 — hyperspectral RX anomalies: judge flag groups nominated pixels into 8-connected regions and judges each 'genuine anomaly warranting review?' with measured evidence (size, bbox shape, max/mean RX vs thr…
- eb4a001 CC: E10 §A 47 — haptic ClassifyTexture judge flag: references judged in |ΔRa| order 'is this surface material X?' (Ra/Rz/spectral evidence) until a YES; none → 'no reference matched (judged)'; verdicts kept on the cla…
- aa40dee CC: E10 §A 51 — eeg Analyze judge flag: each distinct annotation text gets one proposal call (an EventType or none) then a strength-N yes/no confirmation; confirmed → typed events, else Custom(text) kept; proposals + …
- b03bd17 CC: E10 §A 39 — IMU CreateGraph judge flag: near-tie dominant axes (second/largest std ratio >= 0.9 nominates) judged 'meaningful dominant axis?'; NO keeps the measured nodes, provisional, verdict in content. EDITED
- 6f30507 CC: E10 §A 43 — CAD AnalyzeFile judge flag: every OPEN shell judged 'intended open surface or modelling error?' with measured topology evidence (faces by surface type, edges, vertices, bbox, the file's other bodies); …
- 7d57c53 CC: E10 §A 42/46 — awaiting_extractor now records an extractor capability gap (the established closure family: ripple, methodology gap, Marketplace wanted; necessity vote where a walk needs it); BCI EstimateCognitiveS…
- 14ea303 CC: E10 wiring + capture — host route payloads set judge (chemistry, eeg, hyperspectral AnalyzeEnvi incl. RX review in results, CAD AnalyzeFile); register E10, TEST_ROWS, CALL_SITE review §A built, ZERO_SHOT registry …
- c34e7b1 CC: full state capture — FULL_STATE_AND_ALL_LEFT §8 (done E1-E14 incl. E9/E10, findings, left E3/E4/E15 + leftovers, operator decisions, build/test list), REMAINING update, MASTER_TEST_GUIDE §30, PIPELINE_TESTS_NEEDED
- 57f7a02 CC: decisions recorded (FULL_STATE §9); S20 — one local CLI inference per model at a time (pid lock, votes queue); compliance check re-asked with T4 backoff, never given up. EDITED
- c1dd7b1 CC: E3/E4 — text Path 3 as the combined default (layout-nominated paragraphs, sentences first, no per-paragraph votes, cross-chunk carry) and host Auto → Path 3 (model-class split removed); Paths 1/2 stay selectable. …
- 6936a96 CC: E15 — doctrines without a methodology seeded once as methodology gaps for the meta loop (marker-guarded); full-state §10 (E3/E4/E15 done, left list). EDITED
- 4dfeb2d CC: E3 corrected — real Path 3: dedicated process_chunk_path3 (sentences first with verbatim guard + gap coverage + re-ask, corrections validated on meaning keeping the original, paragraph boundaries = layout nominate…
- 9b8c4b4 CC: tool selection — word overlap only NOMINATES (select_tools / choose_provider_tools); each nominee judged strength-N yes/no 'does this tool serve this step?' (judge installed from the orchestrator executor; dropped…
- ea2fdc0 CC: blueprint branch coverage as a judgement site (ensure_branch_coverage: strength-N per AMT branch, uncovered → Address step; the removed reconciliation pass restored properly); review of methodology/tool/blueprint/…
- df8c0c7 CC: tool search proposal call site (zero-shot nominates by meaning when word overlap + judgement leave nothing; same strength-N judgement confirms). EDITED
- f42af34 CC: methodology gather is GRAPH FIRST — span-out along the run's captured graphs (attached files, prompt modality/chunk graphs, project, workspace) reaches Methodology containers by edges; keyword search second adds w…
- 641620e CC: step-time capability identification (identify_step_capability_gaps): per step, one captured zero-shot call names capabilities nothing registered/gathered provides; they enter the established closure (necessity vot…
- de297e6 CC: text relationships review + edits — paragraph nodes and Document>Section>Paragraph>Sentence hierarchy (sections nested by level), Follows/Precedes sentence order, Coreferences edge (was SimilarTo), ModalityReferen…
- bf47aea CC: text grammar structure in the graph — GrammarVerb/GrammarModifier nodes, SubjectOf/ObjectOf/ModifiedBy edges (modifies carried through), invented 'Performs' default removed; UI renderers for Paragraph, GrammarVerb…
- 851fa59 CC: full state §12 — review round 3 (graph-first gather, step-time capability identification, text relationships review, multi-tool/methodology verified); test rows
- 76a8447 CC: per-modality relationship capture — 177 unreserved declared-but-never-emitted types (class + reach), J1-J16 re-verified, spec §8/§26 code-analysis designs captured as not built, document inventory; register / test…
- 4539a4d CC: no-caps pass — span-out score floor 0 (budget-bound), pipeline-side verdicts recorded as training hits (record_judgment_sample), geospatial/video/IMU/chemistry caps removed (+ cell-grid near contacts for any size)…
- 86eb237 CC: full capture pass — edit manifest (85 commits / 89 files, none missing), per-type decisions for all 177 relationship gaps (DERIVE 106 / JUDGE 42 / RESERVE 20 / XMOD 9), text paragraph+window mechanics + the per-mo…
- cd5c1e3 CC: gap completion — graph_derive engine (data-driven rules, POST /graph/derive, 2 tests) + 7 derived rules; reserved_edge_types.json: 71 RESERVE/XMOD/JUDGE gaps with reasons + 97 DERIVE to_emit_next with the data the…
- 47750ef CC: host CreateGraph payloads carry judge:true; 3D file bound derived from available memory (was fixed 256 MiB); master open items updated (hits consumer finding, what closed, what remains). EDITED
- a870067 CC: currency review — reserved_edge_types.json de-duplicated (every never-emitted type in exactly one bucket: 670 = 445 emitted + 121 reserved + 7 derived + 97 next; 190 stale/duplicate entries removed); dated state n…
- a6693c5 CC: text_modality_guide.md — implementation status banner (2026-12-01)
- a828ed5 CC: modality guides (expansion, per-modality fan-out, zero-shot expansion, tool affinity) carry the current rules (windows, nominate-vs-judge, relationship buckets, no invented values, hits, UI renderers, ledgers); ma…
- b35a3fa CC: relationship ledger ratchet — audit script --check-buckets (no silent / duplicate / unreasoned type; run today: clean) + Rust test; baseline refreshed to today's emission. EDITED
- 2d961aa CC: ZERO_SHOT registry §44 — host-side call sites of this phase (step capability gaps, tool search proposal, tool selection, branch coverage, per-span judgements, text relation vote, sentiment spans)
- 26584c3 CC: cross-modal link bug — the host sent one LinkToModality shape with relationship names that are not variants of text/image/audio/video/math/chemistry/dna/eeg's enums (failed to deserialize) and a shape 3D/CAD/kinem…
- 7b89dd2 CC: text — strength-N judgement of every grammar relationship before it can become an edge (rejected → review store; switch OZONE_TEXT_GRAMMAR_EDGE_VOTES), far cross-sentence pairs nominated by shared entities beyond …
- d556c40 CC: judgment rollup — GET /capture/judgment-rollup streams the whole judgment_samples.jsonl (every host + pipeline verdict) and rolls it up per kind (+ per subject on request), no sampling or limit; shown in the Revie…
- 9a210c8 CC: verification record — UI tsc --noEmit clean, 54 changed Rust files parse, ledger check passes (no build, no tests run)
- f82082f CC: FULL_STATE §16 — full snapshot of finalized / built-edited / designed-not-built / left-to-design / not-run + ledger map
- 347d9ee CC: text — ContainedBy inverse emitted for every Contains edge. EDITED
- 25f2893 CC: text — cross-chunk coreference merge (nominate by canonical form, strength-N vote decides, rejected → review store). EDITED
- d94d9f5 CC: text Phase 4 — confirm existing paragraphs against graph evidence (nominate graph-tied adjacent pairs, strength-N vote, merge or review row). EDITED
- 46085ba CC: radar LocatedAt — target → GeographicLocation node from the measured geo position (none when absent); ledger moved (96 to_emit_next). EDITED
- c17ba29 CC: to_emit_next triage — what is buildable from present data vs what needs extractor carriage; radar/sonar probes recorded
- 456e0cb CC: decision — hits learners never pre-answer a vote; rollup feeds review order + held-out-evaluated nominator (FULL_STATE §17)
- bc46090 CC: code — documentation_coverage (file) + has_doc (function), measured from doc-comment lines with the window stated on the node. EDITED
- 946e803 CC: code — first model call sites: architectural layer (per file) and design pattern (per class) as strength-N yes/no judgements, nominated by path / class name; off unless CreateGraph.judge. EDITED
- 37abae1 CC: code — manifest classification: DependsOn carries dependency_kind (direct/dev/build/peer/optional) read from the nearest Cargo.toml / package.json / requirements.txt; unlisted = null, not defaulted. EDITED
- 32b98ba CC: code — package usage: DependsOn edge lists imported items with measured call counts (basis stated). EDITED
- 2458ec2 CC: code — structural test_coverage (file) + tested_by (function) from the Tests edges, basis stated. EDITED
- 7578836 CC: code — TypeDependency: function → in-file class/type References edges by whole-identifier match on parameter/return types, with role + type text. EDITED
- 83a4c7f CC: capture — MASTER_OPEN_ITEMS §H (code, 10 open) + §I (whole-stretch open list), register §V, FULL_STATE §18, CHECKLIST
- b4ef549 CC: decisions — cross-modal truth stays on the container pair (no in-graph cross-graph edges); entities/topics by traversal = second nominator with agreement or vote (FULL_STATE §19)
- fb1641f CC: text — link_to_modality writes linked_graph_candidates (target graph id + relationship) on same-modality ModalityReference nodes; durable replace, failure reported. EDITED
- 9fdd8d9 CC: code — JudgeRelations action: strength-N yes/no judge for SimilarTo / AlternativeTo / Refactors / RelatesTo over nominated pairs. EDITED
- 58442b5 CC: code — NominateAndJudge: shingle-Jaccard nomination → per-pair strength-N judgement → confirmed edges; pairs too long for the reading window are listed as deferred_oversize, not dropped. EDITED
- 8af49e2 CC: code — chunked comparison for pairs too long for the reading window: line pieces, best-matching piece pairs judged, piece-level edges only. EDITED
- 60d4e92 CC: correction — diff-based Refactors nomination is git-mcp / the history store (ozone_history_diff), not a new pipeline nominator; caller pairs removed/added hunks into JudgeRelations
- f2e0173 CC: capture — cross-file References for Python routes through code-graph-mcp; other languages open
- 645e8e4 CC: code / call-graph redundancy ledger — what each tool really is, the one real overlap (code-graph-mcp vs the pipeline's Python path), merge target = the pipeline, capability checklist, nothing removed; withdraws th…
- 89129f4 CC: code — pysyn.rs: native tokenizer + indentation-block Python parser (counterpart of rustsyn) and ParsePython action; ledger checklist updated, parity run + Analyze wiring open, code-graph-mcp stays. EDITED
- 7f032a0 CC: code — Analyze uses pysyn for Python when OZONE_CODE_PYTHON_NATIVE=1 (default off; regex path kept for parity); exact docstring feeds has_doc. EDITED
- f965d26 CC: EDIT_MANIFEST — third pass additions (every file touched, new pysyn.rs)
- 9291963 CC: ledger — code References moved to emitted (TypeDependency); 95 to_emit_next
- 62edaf4 CC: code — cross-file type references: imported types in parameter/return annotations become external Type nodes + References edges; the xfile index carries types/type_externals and resolves them with the same module-…
- 51d308d CC: code — fix: design-pattern judgement showed an always-empty ClassDef.methods; evidence now the functions inside the class range, no invented fields; corrected the class-method doc coverage open item (methods are a…
- 07d2846 CC: code — transitive dependencies: lockfile reader (Cargo.lock, package-lock.json); lock-only packages get dependency_kind=transitive. EDITED
- 0878148 CC: code — data flow (native Python): per-function name-level flows with Assignment / Transformation / PassThrough / Conditional, stored as the function's data_flow property; test written. EDITED
- 35f0c86 CC: code — Rust data flow in rustsyn (let / assign / compound assign / return / tail; Conditional inside if/match) in ParseRust output; test written. EDITED
- c451286 CC: code — rustsyn carries exact params/return/async/pub/doc; Analyze takes Rust functions from it behind OZONE_CODE_RUST_NATIVE=1 (regex path stays default; classes/imports stay regex). EDITED
- 8fad196 CC: code — JudgeProjectRelations: project-level caller reads persisted graphs, slices real function sources, runs the shared nominate_and_judge and writes the code_semantic sidecar (own layer); trigger/readback open. …
- a066d5e CC: judged code relations readback — GET /capture/code-relations + Review store panel; trigger = existing /pipeline/execute. EDITED
- b830efe CC: file_reader — code/text CreateGraph payload carries judge:true so the code pipeline's layer/pattern judgement sites run on the host route. EDITED
- e7de817 CC: host seam (RegistryExecutorAdapter) sets judge:true for the judged modality actions unless the caller states one; kill switch OZONE_JUDGE_INJECT=0. EDITED
- 6792893 CC: geospatial — Geocode/ReverseGeocode call geospatial-mcp (no model-guessed coordinates), ExtractPlaceReferences caller; the 'missing geocoder tool' claim corrected. EDITED
- 0ecc767 CC: decisions — host recorded-trim blocks stay context (14); per-modality verdicts: image reviewed (measurement, stays static), video flagged; rest of the list continues
- c42fa40 CC: video reviewed — scene threshold is stated on the output with the measured cut_score; measurement, stays static
- fe18ae7 CC: no caps — voice loop checks every profile use; context_aggregation passes all experiences newest-first (was 3 arbitrary). EDITED
- 0107297 CC: text — entities by traversal: grammar/coreference texts nominate, strength-N vote + taxonomy type decide, agreement with the extraction adds nothing. EDITED
- 6d47e23 CC: text — topics by traversal: a subject recurring across sentences nominates, windowed strength-N vote decides; keywords by traversal stays open. EDITED
- 016a562 CC: decision — keywords by traversal is not a build (graph first, keyword second; node texts already graph-searchable)
- 8bbdfa4 CC: ui — code renderers treat the now-constructed edges (Exports, TypeOf, DependsOn, References, Tests) and nodes (Variable, Type) as real with their own visuals. EDITED (tsc 0)
- 38600dd CC: ui — image and math edge renderers brought in line with what the pipelines now emit (relationship audit). EDITED (tsc 0)
- 9f25916 CC: ui — generic edge renderer for the 23 modalities without a dedicated one, driven by a generated emittedEdgeTypes.json (real vs schema-only edges per modality) + generator with --check. EDITED (tsc 0)
- ce031f0 CC: §27 — real ZSEI container count + tree depth: ZSEIQuery::GetStats, GET /zsei/stats, status bar item. EDITED (tsc 0)
- bd9b755 CC: ui — StatusBar comment placement after the ZSEI stats hook
- 4a52d67 CC: FULL_STATE §22 snapshot, App.css note, CHECKLIST line
- 0fc913f CC: automatic judged code relations — code_relations.rs (coalesced per project, SimilarTo, k=1), fingerprint reuse of verdicts in nominate_and_judge, hook at the executor seam; decisions recorded (§23). EDITED
- fbd6f08 CC: code — OZONE_CODE_PARITY: Analyze records regex-vs-native differences per file to code_parity.jsonl so the native defaults flip on evidence. EDITED
- eac5269 CC: automatic Refactors — history-store diff → replacement pairs → code pipeline JudgeRefactors → semantic sidecar; test written. EDITED
- 4fb3f08 CC: pysyn test — the relative from-import is the third import (compile-style review fix)
- f6c8511 CC: manifest — autonomous continuation additions + the sidecar read-modify-write soft spot stated
- b126cdd CC: semantic sidecar split into one file per relation + host mutex for Refactors writers; route reads all relation files (race closed). EDITED
- 6f17024 CC: to_emit_next triage — reader inventory per modality from the honest not-implemented stubs, with the order of work
- 26fe9c2 CC: biology — native KGML pathway reader (ReadKgml): typed relationships only from stated rows, unmapped listed; 6 ledger types now emitted. EDITED
- 7684480 CC: network — native ip route / iptables-save / lldpctl readers (ReadNetworkConfig): only stated rows become edges, unread rows listed. EDITED
- bc4bcbc CC: dna — native GFF3 reader (ReadGff): gene → transcript TranscribesTo and parent/child Contains only from the file's Parent links; unread rows listed. EDITED
- 136d2cf CC: biology KGML reader uses the shared native XML reader (no duplicate XML scanner). EDITED
- a2c765f CC: kinematics — URDF transmissions: actuator nodes drive the joints the file names (DrivesJoint, reduction on the edge). EDITED
- 9b2ccd5 CC: proteomics — native interaction-list reader (ReadInteractions): the file's word decides the edge, unknown words listed. EDITED
- 3d0aece CC: 3D — glTF skins and animation channels read: BoundTo (mesh → joints) and Animates (action → target). EDITED
- 444b3ef CC: network — resolv.conf (ResolvedBy) and ip tunnel (TunneledThrough) readers. EDITED
- ac03b85 CC: 2026-12-02 capture — manifest, FULL_STATE §24, open item 6b (route the reader actions), CHECKLIST
- 951cd57 CC: specialist readers routed additively — a file keeps its ordinary graph and gains the native reader's graph, cross-referenced (shared routing table); already-processed files get it at the next trigger; shared XML d…
- f1f94ab CC: native SBML reader (stated modifier roles only) and GTF reader (gene_id/transcript_id); both routed additively. EDITED
- 00e1d4c CC: native GMT gene-set reader (ReadGmt, gene PartOf set), routed; open-list correction (the link step reports no route). EDITED
- eabfb6f CC: ui — the speaking waveform was Math.random (looked like a measured signal); now a uniform activity pulse. Checklist note on older boxes that already have edits. EDITED (tsc 0)
- be9cefd CC: full-state doc — additions after capture (SBML, GMT, GTF, waveform, checklist note)
- d78e4f2 CC: capture — every prior state/status/ledger document's open lines carried verbatim (generator + CARRIED_OPEN_ITEMS_ALL_PRIOR_STATES.md); FULL_STATE_2026-12-02 §9 second capture
- 420d21d CC: tools/edit_check/shape_check.py — source-level check for uncompiled edits (missing struct fields incl. Self{}, uncovered enum variants, argument counts); self-tested on a throwaway copy
- b8b5f57 CC: preserve uncommitted work from the 9 old agent worktrees as patches (nothing merged or deleted)
- 1e072c0 CC: code — five more lockfile formats and go.mod / pyproject.toml manifests; Go imports match module-path prefixes. EDITED
- be004cd CC: code — import aliases: calls counted under the alias, name and alias recorded; native Python path no longer drops them. EDITED
- 23700d4 CC: shape_check also finds undeclared modules / missing Cargo dependencies and broken #[path] includes; self-tested on a throwaway copy
- f7907d4 CC: shape_check — use-root check corrected (self-test failed first: a use root was treated as declared); nested crates skipped
- a2bd9cb CC: state — shape check completed, additions after second capture; carried-open-items refreshed
- 07dd20d CC: code — DependsOn carries the manifest's version constraint and features as written (Cargo, package.json, requirements, go.mod, pyproject). EDITED
- a4184b7 CC: code — imported items count type-annotation and inheritance uses. EDITED
- f49a71b CC: native BioPAX Level 3 reader (ReadBioPax): only stated conversions, catalysis, control types and components; routed additively for .biopax and BioPAX .owl. EDITED
- 5649def CC: math — Requires from labelled statements citing earlier labelled ones (the graph tool's rule, now in the pipeline); renderer + ledger. EDITED
- 517fced CC: state — later additions (versions, uses, BioPAX, math Requires) and the colour-off syntax check note
- e612886 CC: shape_check runs the syntax check itself (colour off, new files included); strip the five trailing-whitespace lines that made rustfmt fail on math/main.rs (whitespace only)
- 839d1b6 CC: sound — PropagatesVia from an acoustic path's stated source_id (only when a vocalization / event node carries it). EDITED
- 1ee7f82 CC: code — JavaScript / TypeScript data flow (jsflow.rs) attached to extracted functions. EDITED
- d633783 CC: threshold review of ten modalities — invented values absent, BCI judged sites, stated cut-offs, no assumed 70 kg body mass. EDITED
- 1b06450 CC: relationships — biology declared facts and CAD constraint / GD&T links (8 types); kinematics fake successes now fail; ledgers; checker false positive. EDITED
- 62e406e CC: relationships — 21 more types from stated analysis data; all 72 captured (29 built, 6 need judged sites, 37 need a field the analysis lacks). EDITED
- b29e5b4 CC: relationships — six judged sites (CollidesWith, OnRoute, LocatedAt, SimilarSpectralCurve, CoexpressedWith, InterferesWith); recorded which built types have a native producer. EDITED
- c0fe9c5 CC: CAD reader — FreeCAD expression engine entries become parametric relations. EDITED
- 2793340 CC: network reader — haproxy.cfg load balancing (content-routed .cfg). EDITED
- d4b4493 CC: depth — plane extraction removes each plane's inliers, no cap of 10, no invented area. EDITED
- 363b055 CC: MaxQuant proteinGroups reader; five arms that returned success with nothing computed now fail. EDITED
- ee024d2 CC: state capture 2026-12-03; no-cap decision recorded
- 861847c CC: network reader — bgpdump -m tables; commit appendix. EDITED
- 4c84f51 CC: geospatial — GeocodeReferences: text place references through the real geocoder into GeocodedPlace nodes. EDITED
- ceb3fe5 CC: code — data-flow graph nodes and FlowsTo edges; transitive dependencies name what pulls them in; scoped npm names kept whole. EDITED
- 1ed75e7 CC: text — entities get their character span. EDITED
- 00e002b CC: no cap — jurisdiction ruleset traversal and methodology neighbour hop return everything. EDITED
- a5c3fa0 CC: invented literal values are absent (sonar, hyperspectral, video, audio, depth). EDITED
- bb6c63c CC: capture — everything left sorted by why (MASTER_OPEN_ITEMS §K); carried items refreshed
- 2446330 CC: code — JS / TS arrow functions and class methods are functions; Go doc comments count. EDITED
- 2055c35 CC: ENVI spectral library reader (was read as a one-band cube). EDITED
- fcfc50b CC: relationships — stated-link fields and edges for the 27 sensing-modality types; two judged sites. EDITED
- 5f860c6 CC: relationships — the last 10 types; STEP PMI, glTF UV / morph / key times, OrthoXML readers. EDITED
- 168ef55 CC: ledger 671 = 543 emitted + 121 reserved + 7 derived + 0 to emit; capture; removed section text restored
- 8791733 CC: ui — generic node renderer shows which node types are real. EDITED (tsc exit 0)
- 9f19b6d CC: code — JS destructuring declarations carry data flow. EDITED
- d828b7b CC: producers — depth cluster volumes, biology regulators from a regulatory network. EDITED
- a6007ff CC: record why radar detections cannot yet become targets
- 39f7e02 CC: code — design patterns nominated by structure as well as name. EDITED
- 5a7fe6a CC: kinematics — gear train from stated meshes, cam motion, mechanisms from CAD / 3D graphs, export, mechanism graphing. EDITED
- 75c9025 CC: network — pcap / pcapng reader, routing analysis; a blank BGP metric stays absent. EDITED
- ef67f3d CC: proteomics — MGF spectra measured. EDITED
- ccbaa2c CC: capture — fork D results and what still fails as not implemented
- 311f215 CC: text — section headings with several paragraphs are topic candidates. EDITED
- 48dbe76 CC: EM — signal detection uses a real spectrum (reported a sample index as a frequency). EDITED
- 72f8ca1 CC: radar unmeasured fields optional + CFAR analysis; depth planes from the raw cloud; control and haptic analysis from files. EDITED
- 5a9017f CC: capture — fork E results
- fe0b3dc CC: host — analysis-returning readers reach CreateGraph; captures and BGP tables routed. EDITED
- 23d74a7 CC: walk — a failed ordinary build no longer stops a file's specialist reader. EDITED
- adab1b2 CC: dna — native pairwise alignment. EDITED
- 246f162 CC: geospatial — terrain measures from an ESRI ASCII grid. EDITED
- bd31514 CC: proteomics — mzML declared spectra; interaction export. EDITED
- e95093d CC: exports — biology graph formats, IMU JSON. EDITED
- d0e9b9b CC: chemistry — remove a false 'ring enumeration not implemented' note. EDITED
- 4cf7b0d CC: full state 2026-12-03 — completed and everything left (§L)
- 1e6d5f0 CC: handoff — everything left, with how to do it, for someone new (docs/handoff/, generated lists)
- bf71c29 CC: handoff regenerated at the committed state
- 7682cd1 CC: nominators for the judged relation types that had none; accurate writer routes in the handoff; clearer no-reader reasons. EDITED (python selftest passed)
- 85c019d CC: ui — graph query console and relationship coverage panel (J16). EDITED (tsc exit 0)
- a93fcf5 CC: reserved relationships made emittable in 11 spatial / sensing crates; terrain measures, MJCF and SigMF readers. EDITED
- 63ce912 CC: reserved relationships in media / science crates; UniProt and VCF readers; envelope modulation. EDITED
- 2a13315 CC: host — judged ids for the new sites; VCF, UniProt and Cisco monitor routes; cross-link rule for audio / EEG DescribedBy. EDITED
- 239567a CC: ledger 671 = 600 emitted + 64 reserved + 7 derived; corrected reserved reasons; capture
- e76b4c6 CC: eeg ConnectedTo from 10-20 channel names; thermal CausesContraction row. EDITED
- 677120d CC: kinematics — native SDF and OpenSim readers. EDITED
- 57abd18 CC: network — native MRT (RFC 6396) routing-table reader. EDITED
- f2a3c44 CC: code — imported names carry identifier reference counts. EDITED
- bac1b05 CC: capture — readers and ledger after the no-fork pass
- 2c7900d CC: handoff regenerated
