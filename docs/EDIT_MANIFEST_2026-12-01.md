# Edit manifest — every commit of 2026-12-01 with its files (generated from git, CC)

**85 commits, 89 distinct files touched.** Integrity check at generation: files missing at HEAD that a commit added / modified = **0**; zero-byte = **0**. Working tree clean (`git status --short` empty).

Nothing is in the working tree only: every edit listed here is committed. Ledgers that carry the per-edit narrative: NOT_BUILT_REGISTER, TEST_ROWS_PER_EDIT, FULL_STATE_AND_ALL_LEFT_2026-12-01 (§8–§14), ZERO_SHOT_CALL_REGISTRY (§41–§43), CALL_SITE_EXPANSION_REVIEW (§A), CHECKLIST (additive).

## Commits (oldest first)

### `e7d0967` 06:08 — CC: O1 — MALLOC_ARENA_MAX=2 launch default (Electron + service unit); experiment B recorded (arena fragmentation = most of the growth; residual open); S5 graph-on-link single worker never finished a j
files: M:`deploy/ozone-studio.service`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`ui/electron/main.js`

### `6f24803` 07:25 — CC: register S6 (duplicate/self-referential AMTs per restart), S7 (text vote site+exclusion lost on the nested pipeline-9 path), S8 (text call cost on line transcripts); W3 live serving
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `623cb78` 07:36 — CC: register S4 correction (config.toml api_key IS used by chain calls — my earlier statement was wrong), S9 rejected paragraph candidates dropped without review
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `9326e91` 07:42 — CC: register S9 add (line 2 also rejected: transcript heading to zero paragraphs), S4 config.toml decision re-confirmed (leave)
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `7bb2f8a` 07:42 — CC: CHECKLIST additive 2026-12-01 (built vs found-live-not-built)
files: M:`CHECKLIST.md`

### `872ed43` 07:56 — CC: register S10 — no I-Loop speech this run: BitNet voter never returned a usable YES; voice votes are not captured (gap)
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `5809403` 08:26 — CC: S11 — BitNet CLI prompt in the model's own chat template (EOS ends the turn: 13 tokens/30 s vs ~2k tokens/4.5 min); vote parser reads every answer object (host test pending); register S11
files: M:`assets/pipelines/general/prompt/main.rs`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`shared/contracts/k_validation.rs`

### `6a9d378` 08:34 — CC: S11 fix 2 tested (k_validation 7/7); S5 add karate.gml routed as Text
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `8a7c12d` 08:55 — CC: S11b — BitNet CLI stops at its own end-of-turn marker <|im_sep|> and trims end markers; real voice vote 6 min/2047 tokens -> 11 s/11 tokens, clean YES (verified, live)
files: M:`assets/pipelines/general/prompt/main.rs`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `da00273` 09:05 — CC: S11c — BitNet keep-warm server route gets the same end-of-turn stop + trim (both optional routes verified with the real vote); voice spoken 13:04 UTC; S12 privacy review (keep-warm URL not classif
files: M:`assets/pipelines/general/prompt/main.rs`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `5328e25` 09:10 — CC: S13 captured — P2P connection and PRIVACY (Local only) are two separate indicators (operator ruling); design + build order, not built
files: M:`CHECKLIST.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `c6f7059` 09:18 — CC: REMAINING_2026-12-01 consolidated list (A blocking presentation … H decisions) + pointer in ALL_REMAINING
files: M:`docs/ALL_REMAINING_WORK_2026-11-26.md`, A:`docs/evidence/full-review/REMAINING_2026-12-01.md`

### `e588e42` 09:20 — CC: S5 fixed — file_link writes the coarse container modality (fine name in keywords), loud CreateContainer failures, re-link repairs a missing container; 6 real files now have containers (live)
files: M:`assets/pipelines/general/file_link/main.rs`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `77fa8af` 09:21 — CC: register S14 (.gml routed text though network has a native GML reader — stale table, operator decision; IMU csv correct per table), S15 (text 1800 s ceiling kills line transcripts; retries restart
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `cc0e95c` 09:24 — CC: register T — decisions 2026-12-01 (T1 never kill: pause/resume; T2 rejected candidates kept for review; T3 .gml to native network reader; T4 3-way vote; T5 vote site/exclusion on all paths; T6 voi
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `7e0f863` 09:32 — CC: T1 no time-based kill (executor ceiling, progress_bounded, adapter backstop, I-Loop wait) — stalls are warned, never killed; T2 rejected text candidates kept for review; T3 .gml -> graph tool netw
files: M:`assets/pipelines/modalities/text/main.rs`, M:`assets/pipelines/shared/modality_ext.rs`, M:`docs/WORKSPACE_EXTENSION_MATRIX_2026-11-26.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`src/orchestrator/adapters.rs`, M:`src/orchestrator/mod.rs`, M:`src/pipeline/executor.rs`

### `caf3be5` 09:34 — CC: T6 voice confirmation votes captured (voice_profile_confirm); T7 task executor never walks amt-loop lifecycle records (breaks the InitialBuild self-feeding AMT loop, S6). EDITED
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`src/consciousness/voice_loop.rs`, M:`src/lib.rs`

### `0c9fa02` 09:42 — CC: T5/S7 root cause — /model/call exclusion compared chain ids to reported model_used labels (never matched); excluded_chain_id matches every reported label + unit test. EDITED
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`src/grpc/mod.rs`

### `5721239` 09:43 — CC: CHECKLIST additive — S5/S11 live, T1–T11 status
files: M:`CHECKLIST.md`

### `74db34a` 09:44 — CC: capture all 2026-12-01 edits in every ledger — TEST_ROWS_PER_EDIT rows, ZERO_SHOT_CALL_REGISTRY §41, CALL_SITE_EXPANSION_REVIEW §A 70–79, FULL_STATE §16, GRAPH_PATH_DIVERGENCE §15, PIPELINE_TESTS_
files: M:`docs/CALL_SITE_EXPANSION_REVIEW_2026-11-17.md`, M:`docs/FULL_STATE_CAPTURE_2026-11-27.md`, M:`docs/GRAPH_PATH_DIVERGENCE_REVIEW_2026-11-30.md`, M:`docs/PIPELINE_TESTS_NEEDED_2026-11-30.md`, M:`docs/VOICE_LIVE_CAPTURE_STATE_2026-11-30.md`, M:`docs/ZERO_SHOT_CALL_REGISTRY.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `89914f4` 09:58 — CC: test guides fully updated — MASTER_TEST_GUIDE §29 (all pipelines on real files, all flows, monitoring) + LIVE_SURGERY plan §12 (run log, protocol additions); call graph asset regenerated (+voice_p
files: M:`docs/LIVE_SURGERY_TEST_PLAN_2026-11-14.md`, M:`docs/MASTER_TEST_GUIDE.md`

### `0753f1f` 09:58 — CC: regenerate system call graph asset (2026-11-17 → 12-01: + site voice_profile_confirm)
files: M:`assets/call_graphs/system_call_graph.json`

### `5b7f95e` 09:58 — CC: register S16 — doctrines vs methodologies (present / missing; new checkpoint methodology from the meta loop)
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `23fbc3c` 09:59 — CC: register S17 (keyword_validate: 28,636 failed calls today on the missing env key, never pauses) + S18 (493 calls held as card_number, likely utterance-ID false positive, unverified)
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `0435dc8` 10:15 — CC: W4 live checks — T6 voice votes captured (LIVE-OK); S19 T5 exclusion not effective live (vote reached the proposer via a fallback entry claude-code not in [models.fallback]) — open, evidence recor
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `3ce62c3` 10:17 — CC: S19/T5b — PromptInput carries exclude_models (serde dropped it on every nested call); prompt rebuilt
files: M:`assets/pipelines/general/prompt/main.rs`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `0cf8b38` 10:23 — CC: S19 live note — last self-answered vote came from a pre-rebuild prompt process (dropped exclude_models)
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `b0200a4` 10:26 — CC: capture audit — T5b + S16–S19 + W4 in every ledger (TEST_ROWS, ZERO_SHOT §41, CALL_SITE §A 80–82, FULL_STATE §16, PIPELINE_TESTS, REMAINING, CHECKLIST); prompt unit tests 3/3
files: M:`CHECKLIST.md`, M:`assets/pipelines/general/prompt/main.rs`, M:`docs/CALL_SITE_EXPANSION_REVIEW_2026-11-17.md`, M:`docs/FULL_STATE_CAPTURE_2026-11-27.md`, M:`docs/PIPELINE_TESTS_NEEDED_2026-11-30.md`, M:`docs/ZERO_SHOT_CALL_REGISTRY.md`, M:`docs/evidence/full-review/REMAINING_2026-12-01.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `9a7e42b` 10:26 — CC: CALL_SITE §A 83 — T6 voice_profile_confirm capture
files: M:`docs/CALL_SITE_EXPANSION_REVIEW_2026-11-17.md`

### `22421f4` 10:32 — CC: T5/T5b LIVE-OK (votes skip the proposer); S20 BitNet concurrent votes 219–334 s each (local voter on the concurrent route)
files: M:`CHECKLIST.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `2c257a3` 10:39 — CC: register S21 — text votes failing on OpenRouter: 429 per-minute on the free pool + router served a tool-call-only model (HTTP 400); T4 urgency
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `9643c92` 10:45 — CC: T2 LIVE-OK (first rejected paragraph kept for review); its votes had failed (S21+S2) — T4 urgent
files: M:`CHECKLIST.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `d8b2e61` 10:57 — CC: T4 — a failed/unparseable vote is re-asked with backoff (5 s doubling, held 60 s), never counted as no; fail-closed unchanged; test added. EDITED, building
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`shared/contracts/k_validation.rs`

### `7428342` 10:59 — CC: T4 unit-tested (text crate 45/0/1); host build running
files: M:`CHECKLIST.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `e5c42ab` 11:07 — CC: T4 host tests 395/0; release building
files: M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `43e5278` 11:25 — CC: capture audit 2 — T4, T2/T5 live results, S20, S21 in every ledger (ZERO_SHOT §41, CALL_SITE 84–86, FULL_STATE §16, PIPELINE_TESTS, REMAINING B4–B6/C11–C13, MASTER_TEST §29)
files: M:`docs/CALL_SITE_EXPANSION_REVIEW_2026-11-17.md`, M:`docs/FULL_STATE_CAPTURE_2026-11-27.md`, M:`docs/MASTER_TEST_GUIDE.md`, M:`docs/PIPELINE_TESTS_NEEDED_2026-11-30.md`, M:`docs/ZERO_SHOT_CALL_REGISTRY.md`, M:`docs/evidence/full-review/REMAINING_2026-12-01.md`

### `de7b906` 11:25 — CC: close last audit gaps (S20 test row; T5b / S20 in PIPELINE_TESTS)
files: M:`docs/PIPELINE_TESTS_NEEDED_2026-11-30.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `baa0a6d` 11:31 — CC: W5 host restart — T4 live, verifying
files: M:`CHECKLIST.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `7deec16` 11:41 — CC: text windows / paths / votes review (S22) — original intent vs running code: Path 1 window, rejection moves the window, rejected spans lose sentences in the mixed case, SLM→Path2 not wired, T4 hol
files: M:`CHECKLIST.md`, A:`docs/TEXT_WINDOWS_PATHS_AND_VOTES_REVIEW_2026-12-01.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `0eb38a6` 11:46 — CC: register U — operator rulings (T4 stays: provider down = pause; paths are test options for any model; windows everywhere) + edit-phase list U1–U11 (no build, no test)
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `3d8b914` 11:47 — CC: U0 corrected — routing-not-wired is a real gap; paths 1/2 are for testing to derive a combined default Path 3 for all models; U1 env selector withdrawn (refused, nothing written)
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `ba3c308` 11:48 — CC: Text Path 3 combined default — design draft from Path 1/Path 2 strengths (code + live evidence) + confirming test plan; operator review before edits
files: A:`docs/TEXT_PATH3_COMBINED_DESIGN_2026-12-01.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`

### `23ea227` 11:51 — CC: FULL_STATE_AND_ALL_LEFT_2026-12-01 — every ledger swept: done-live, E1–E15 to build, grafts vs forks review (merge-back live, UI shows forks not grafts), verify / decide / test / data lists; CHECK
files: M:`CHECKLIST.md`, A:`docs/FULL_STATE_AND_ALL_LEFT_2026-12-01.md`

### `2d9e53a` 12:02 — CC: E1 Path 1 gap coverage (every chunk byte under a sentence) + E2/T1b per-chunk checkpoint resume for text (same key as the reuse store; restores chunk + carries). EDITED, not compiled
files: M:`assets/pipelines/modalities/text/main.rs`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `a0052d2` 12:06 — CC: E5/S17 — keyword validation/settle calls carry the meta-chain model (as other loops) and PAUSE the pass on a missing key / no model (resume next pass). EDITED; agent-load consequence recorded
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/orchestrator/keyword_settle.rs`

### `bb732fe` 12:15 — CC: E7/S18 verified (utterance IDs pass Luhn by chance: 8/82) — card detector also requires a card layout + network prefix, test added; E6/S21 no reliable edit (router-side tool-only model, unnamed) r
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/orchestrator/jurisdiction/policy.rs`

### `50801a1` 12:47 — CC: E8/T8/S13 — PRIVACY indicator separate from P2P: host destination record (src/privacy.rs) fed by the jurisdiction classifier for every model + agent call, keep-warm URL classified (S12a), GET /pri
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/grpc/mod.rs`, M:`src/lib.rs`, M:`src/orchestrator/jurisdiction/policy.rs`, A:`src/privacy.rs`, A:`ui/src/components/PrivacyChip.tsx`, M:`ui/src/components/StatusBar.tsx`, M:`ui/src/ozoneClient.ts`

### `1cff9cb` 12:56 — CC: E12 — AMT graft provenance (metadata on grafted branches + amt/grafts.jsonl + GET /amt/grafts) and the lineage view shows grafts beside forks; stale merge-back v2 labels corrected. EDITED
files: M:`docs/AMT_EXPANSION.md`, M:`docs/STATE_CAPTURE.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/grpc/mod.rs`, M:`src/orchestrator/amt.rs`, M:`ui/src/data/amtLineage.ts`, M:`ui/src/views/hierarchy/ForkLineageView.tsx`

### `2418137` 12:56 — CC: E11 vault item (b) satisfied by existing code (env fallback + per-child vault env injection); no edit
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `15e14fc` 12:57 — CC: E14 review store — GET /capture/rejected-candidates + Capture 'Review store' tab (rejected candidates + unparsed replies); E13 finding: UI plan E2/E4/E5 already built (stale checkboxes). EDITED
files: M:`docs/UI_UX_FORK_PLAN.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/grpc/mod.rs`, M:`ui/src/panels/CapturePanel.tsx`, A:`ui/src/views/capture/ReviewStoreView.tsx`

### `970d351` 13:05 — CC: E9 — windows/chunks reviewed per site (text windowing kept text-only): OZONE_READING_WINDOW (smallest chain window), shared window_batch.rs for independent items, established windows_for for relat
files: M:`assets/pipelines/modalities/3D/main.rs`, M:`assets/pipelines/modalities/BCI/main.rs`, M:`assets/pipelines/modalities/IMU/main.rs`, M:`assets/pipelines/modalities/biology/main.rs`, M:`assets/pipelines/modalities/control/main.rs`, M:`assets/pipelines/modalities/depth/main.rs`, M:`assets/pipelines/modalities/electromagnetic/main.rs`, M:`assets/pipelines/modalities/geospatial/main.rs`, M:`assets/pipelines/modalities/haptic/main.rs`, M:`assets/pipelines/modalities/hyperspectral/main.rs`, M:`assets/pipelines/modalities/network/main.rs`, M:`assets/pipelines/modalities/proteomics/main.rs`, M:`assets/pipelines/modalities/sound/main.rs`, M:`assets/pipelines/modalities/thermal/main.rs`, M:`assets/pipelines/shared/semantic_relations.rs`, A:`assets/pipelines/shared/window_batch.rs`, A:`docs/WINDOWS_AND_CHUNKS_REVIEW_ALL_PIPELINES_2026-12-01.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/config/mod.rs`

### `3c8cad8` 13:33 — CC: E9 pass 2 — all-pairs window plan (geo/CAD, non-recursive), IMU/BCI time-series carry + keyed answers, sound group join, enrichment query chunking, per-field cuts removed, invented failure labels/
files: M:`assets/pipelines/modalities/3D/main.rs`, M:`assets/pipelines/modalities/BCI/main.rs`, M:`assets/pipelines/modalities/CAD/main.rs`, M:`assets/pipelines/modalities/IMU/main.rs`, M:`assets/pipelines/modalities/biology/main.rs`, M:`assets/pipelines/modalities/control/main.rs`, M:`assets/pipelines/modalities/depth/main.rs`, M:`assets/pipelines/modalities/geospatial/main.rs`, M:`assets/pipelines/modalities/hyperspectral/main.rs`, M:`assets/pipelines/modalities/kinematics/main.rs`, M:`assets/pipelines/modalities/network/main.rs`, M:`assets/pipelines/modalities/proteomics/main.rs`, M:`assets/pipelines/modalities/sound/main.rs`, M:`assets/pipelines/shared/window_batch.rs`, M:`docs/WINDOWS_AND_CHUNKS_REVIEW_ALL_PIPELINES_2026-12-01.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `a2863c3` 13:50 — CC: E9 5.2 — consciousness gate judges the whole AMT in window spans (asymmetric merge: any Decline, else any non-Proceed, else Proceed); host trim sites reviewed per site (§8). EDITED
files: M:`docs/WINDOWS_AND_CHUNKS_REVIEW_ALL_PIPELINES_2026-12-01.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/orchestrator/stages.rs`

### `79f894d` 14:07 — CC: E9 §8 batch 1 — compliance and simulation judged per span (asymmetric/lowest merges), request never cut (recorded when over share), rule gate per branch span (intersection); shared split_into_line
files: M:`docs/WINDOWS_AND_CHUNKS_REVIEW_ALL_PIPELINES_2026-12-01.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/orchestrator/amt.rs`, M:`src/orchestrator/stages.rs`

### `299c9fe` 14:21 — CC: E9 §8 batch 2 — previous step outputs newest-first whole (older referenced, never the newest cut), blueprint drafted per branch span with merge, oversize AMT chunks re-chunked keeping provenance. 
files: M:`docs/WINDOWS_AND_CHUNKS_REVIEW_ALL_PIPELINES_2026-12-01.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/orchestrator/amt.rs`, M:`src/orchestrator/stages.rs`

### `5d880c9` 14:22 — CC: E14 complete — T1 stall rows + T4 vote re-ask rows captured (stalls.jsonl / vote_retries.jsonl), GET /capture/stalls-and-retries, shown in the Review store tab. EDITED
files: M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`shared/contracts/k_validation.rs`, M:`src/grpc/mod.rs`, M:`src/orchestrator/adapters.rs`, M:`src/orchestrator/mod.rs`, M:`ui/src/views/capture/ReviewStoreView.tsx`

### `5fe2643` 14:33 — CC: E10 — shared judge.rs (yes/no strength-N judgement site for pipeline crates via k_validation, T4 backoff); §A 57 PCB decoupling judged in CAD ReadKicadPcb (judge flag; unjudged = labelled nominati
files: M:`assets/pipelines/modalities/CAD/main.rs`, A:`assets/pipelines/shared/judge.rs`, M:`tools/graph-mcp/extractors/pcb.py`, M:`tools/graph-mcp/extractors/text.py`

### `ec06700` 14:41 — CC: E10 §A 60 — shared model_call.rs (pipeline-9 call + capture for crates without one); eeg SignalWindows judge flag: every |r|-nominated channel pair judged 'functionally related?' (strength-N yes/n
files: M:`assets/pipelines/modalities/eeg/main.rs`, M:`assets/pipelines/modalities/eeg/signal_windows.rs`, A:`assets/pipelines/shared/model_call.rs`, M:`tools/graph-mcp/extractors/sigseries.py`

### `93f39ca` 14:42 — CC: E10 §A 62/64 — audio AnalyzeMusic judge flag: each template-nominated chord judged 'is this segment chord X?' with measured chroma + concentration (NO → 'N', basis records the rejection), each nov
files: M:`assets/pipelines/modalities/audio/main.rs`

### `ba14abc` 14:43 — CC: E10 §A 63 — thermal ComputeTileZones judge flag: each detail→PartOf nomination judged with both zones' measured evidence (NO keeps the row, marked rejected; grid.py makes no edge); unjudged PartOf
files: M:`assets/pipelines/modalities/thermal/main.rs`, M:`tools/graph-mcp/extractors/grid.py`

### `ed5fbe4` 14:45 — CC: E10 §A 40/41 — structure-file content sniff in the shared route table (.pdb/.ent HETATM-only → chemistry; .cif macromolecular _atom_site with standard residues → proteomics) + file_link judgement 
files: M:`assets/pipelines/general/file_link/main.rs`, M:`assets/pipelines/shared/modality_ext.rs`

### `7515b34` 14:47 — CC: E10 §A 53/59 — biology ReadRegulatoryNetwork judge flag: each distinct free-text sign label judged activation / repression (neither = unknown kept; FFL coherence recomputed), out-degree upper-quar
files: M:`assets/pipelines/modalities/biology/main.rs`

### `fc4af20` 14:48 — CC: E10 §A 45 — chemistry borderline bonds: infer_bonds records pairs within ±0.15 Å of the rule cutoff; AnalyzeMolecule judge flag judges each 'is there a covalent bond?' (YES adds/keeps, NO removes;
files: M:`assets/pipelines/modalities/chemistry/main.rs`, M:`assets/pipelines/modalities/chemistry/molparse.rs`

### `03acc15` 14:49 — CC: E10 §A 48 — hyperspectral RX anomalies: judge flag groups nominated pixels into 8-connected regions and judges each 'genuine anomaly warranting review?' with measured evidence (size, bbox shape, m
files: M:`assets/pipelines/modalities/hyperspectral/main.rs`

### `eb4a001` 14:50 — CC: E10 §A 47 — haptic ClassifyTexture judge flag: references judged in |ΔRa| order 'is this surface material X?' (Ra/Rz/spectral evidence) until a YES; none → 'no reference matched (judged)'; verdict
files: M:`assets/pipelines/modalities/haptic/main.rs`

### `aa40dee` 14:53 — CC: E10 §A 51 — eeg Analyze judge flag: each distinct annotation text gets one proposal call (an EventType or none) then a strength-N yes/no confirmation; confirmed → typed events, else Custom(text) k
files: M:`assets/pipelines/modalities/eeg/main.rs`

### `b03bd17` 14:58 — CC: E10 §A 39 — IMU CreateGraph judge flag: near-tie dominant axes (second/largest std ratio >= 0.9 nominates) judged 'meaningful dominant axis?'; NO keeps the measured nodes, provisional, verdict in 
files: M:`assets/pipelines/modalities/IMU/main.rs`

### `6f30507` 15:03 — CC: E10 §A 43 — CAD AnalyzeFile judge flag: every OPEN shell judged 'intended open surface or modelling error?' with measured topology evidence (faces by surface type, edges, vertices, bbox, the file'
files: M:`assets/pipelines/modalities/CAD/main.rs`

### `7d57c53` 15:05 — CC: E10 §A 42/46 — awaiting_extractor now records an extractor capability gap (the established closure family: ripple, methodology gap, Marketplace wanted; necessity vote where a walk needs it); BCI E
files: M:`assets/pipelines/modalities/BCI/main.rs`, M:`src/orchestrator/graph_on_link.rs`

### `14ea303` 15:07 — CC: E10 wiring + capture — host route payloads set judge (chemistry, eeg, hyperspectral AnalyzeEnvi incl. RX review in results, CAD AnalyzeFile); register E10, TEST_ROWS, CALL_SITE review §A built, ZE
files: M:`CHECKLIST.md`, M:`assets/pipelines/modalities/hyperspectral/main.rs`, M:`docs/CALL_SITE_EXPANSION_REVIEW_2026-11-17.md`, M:`docs/ZERO_SHOT_CALL_REGISTRY.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/orchestrator/file_reader.rs`

### `c34e7b1` 15:07 — CC: full state capture — FULL_STATE_AND_ALL_LEFT §8 (done E1-E14 incl. E9/E10, findings, left E3/E4/E15 + leftovers, operator decisions, build/test list), REMAINING update, MASTER_TEST_GUIDE §30, PIPE
files: M:`docs/FULL_STATE_AND_ALL_LEFT_2026-12-01.md`, M:`docs/MASTER_TEST_GUIDE.md`, M:`docs/PIPELINE_TESTS_NEEDED_2026-11-30.md`, M:`docs/evidence/full-review/REMAINING_2026-12-01.md`

### `57f7a02` 15:18 — CC: decisions recorded (FULL_STATE §9); S20 — one local CLI inference per model at a time (pid lock, votes queue); compliance check re-asked with T4 backoff, never given up. EDITED
files: M:`assets/pipelines/general/prompt/main.rs`, M:`docs/FULL_STATE_AND_ALL_LEFT_2026-12-01.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/orchestrator/stages.rs`

### `c1dd7b1` 16:08 — CC: E3/E4 — text Path 3 as the combined default (layout-nominated paragraphs, sentences first, no per-paragraph votes, cross-chunk carry) and host Auto → Path 3 (model-class split removed); Paths 1/2 
files: M:`assets/pipelines/modalities/text/main.rs`, M:`docs/TEXT_PATH3_COMBINED_DESIGN_2026-12-01.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/orchestrator/mod.rs`

### `6936a96` 16:08 — CC: E15 — doctrines without a methodology seeded once as methodology gaps for the meta loop (marker-guarded); full-state §10 (E3/E4/E15 done, left list). EDITED
files: M:`docs/FULL_STATE_AND_ALL_LEFT_2026-12-01.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/lib.rs`, M:`src/orchestrator/amt.rs`

### `4dfeb2d` 16:20 — CC: E3 corrected — real Path 3: dedicated process_chunk_path3 (sentences first with verbatim guard + gap coverage + re-ask, corrections validated on meaning keeping the original, paragraph boundaries 
files: M:`assets/pipelines/modalities/text/main.rs`, M:`docs/TEXT_PATH3_COMBINED_DESIGN_2026-12-01.md`, M:`docs/ZERO_SHOT_CALL_REGISTRY.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `9b8c4b4` 16:24 — CC: tool selection — word overlap only NOMINATES (select_tools / choose_provider_tools); each nominee judged strength-N yes/no 'does this tool serve this step?' (judge installed from the orchestrator 
files: M:`src/orchestrator/stages.rs`, M:`src/orchestrator/tool_routing.rs`

### `ea2fdc0` 16:26 — CC: blueprint branch coverage as a judgement site (ensure_branch_coverage: strength-N per AMT branch, uncovered → Address step; the removed reconciliation pass restored properly); review of methodolog
files: M:`docs/FULL_STATE_AND_ALL_LEFT_2026-12-01.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/orchestrator/stages.rs`

### `df8c0c7` 16:28 — CC: tool search proposal call site (zero-shot nominates by meaning when word overlap + judgement leave nothing; same strength-N judgement confirms). EDITED
files: M:`docs/FULL_STATE_AND_ALL_LEFT_2026-12-01.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`src/orchestrator/tool_routing.rs`

### `f42af34` 16:33 — CC: methodology gather is GRAPH FIRST — span-out along the run's captured graphs (attached files, prompt modality/chunk graphs, project, workspace) reaches Methodology containers by edges; keyword sea
files: M:`src/orchestrator/mod.rs`

### `641620e` 16:33 — CC: step-time capability identification (identify_step_capability_gaps): per step, one captured zero-shot call names capabilities nothing registered/gathered provides; they enter the established closu
files: M:`src/orchestrator/stages.rs`

### `de297e6` 16:38 — CC: text relationships review + edits — paragraph nodes and Document>Section>Paragraph>Sentence hierarchy (sections nested by level), Follows/Precedes sentence order, Coreferences edge (was SimilarTo)
files: M:`assets/pipelines/modalities/text/main.rs`, M:`docs/GRAPH_RELATIONSHIP_REGISTRY.md`, A:`docs/TEXT_RELATIONSHIPS_AND_GRAMMAR_REVIEW_2026-12-01.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `bf47aea` 16:40 — CC: text grammar structure in the graph — GrammarVerb/GrammarModifier nodes, SubjectOf/ObjectOf/ModifiedBy edges (modifies carried through), invented 'Performs' default removed; UI renderers for Parag
files: M:`assets/pipelines/modalities/text/main.rs`, M:`docs/TEXT_RELATIONSHIPS_AND_GRAMMAR_REVIEW_2026-12-01.md`, M:`ui/src/graphRenderers/textEdges.ts`, M:`ui/src/graphRenderers/textNodes.ts`

### `851fa59` 16:40 — CC: full state §12 — review round 3 (graph-first gather, step-time capability identification, text relationships review, multi-tool/methodology verified); test rows
files: M:`docs/FULL_STATE_AND_ALL_LEFT_2026-12-01.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `76a8447` 16:47 — CC: per-modality relationship capture — 177 unreserved declared-but-never-emitted types (class + reach), J1-J16 re-verified, spec §8/§26 code-analysis designs captured as not built, document inventory
files: M:`CHECKLIST.md`, M:`docs/FULL_STATE_AND_ALL_LEFT_2026-12-01.md`, A:`docs/MODALITY_RELATIONSHIP_GAPS_ALL_2026-12-01.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`

### `4539a4d` 16:52 — CC: no-caps pass — span-out score floor 0 (budget-bound), pipeline-side verdicts recorded as training hits (record_judgment_sample), geospatial/video/IMU/chemistry caps removed (+ cell-grid near conta
files: M:`CHECKLIST.md`, M:`assets/pipelines/modalities/IMU/main.rs`, M:`assets/pipelines/modalities/chemistry/molparse.rs`, M:`assets/pipelines/modalities/geospatial/geometry.rs`, M:`assets/pipelines/modalities/network/main.rs`, M:`assets/pipelines/modalities/text/main.rs`, M:`assets/pipelines/modalities/video/main.rs`, M:`assets/pipelines/shared/judge.rs`, M:`docs/FULL_STATE_AND_ALL_LEFT_2026-12-01.md`, A:`docs/WINDOWS_SPANOUT_FANOUT_SEARCH_HITS_AND_CAPS_2026-12-01.md`, M:`docs/evidence/full-review/NOT_BUILT_REGISTER.md`, M:`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md`, M:`shared/contracts/k_validation.rs`, M:`src/orchestrator/span_out.rs`

## Most-touched files

- `docs/evidence/full-review/NOT_BUILT_REGISTER.md` — 52 commits
- `docs/evidence/full-review/TEST_ROWS_PER_EDIT.md` — 31 commits
- `CHECKLIST.md` — 13 commits
- `docs/FULL_STATE_AND_ALL_LEFT_2026-12-01.md` — 9 commits
- `assets/pipelines/modalities/text/main.rs` — 7 commits
- `src/orchestrator/stages.rs` — 7 commits
- `assets/pipelines/general/prompt/main.rs` — 6 commits
- `src/grpc/mod.rs` — 5 commits
- `docs/CALL_SITE_EXPANSION_REVIEW_2026-11-17.md` — 5 commits
- `docs/PIPELINE_TESTS_NEEDED_2026-11-30.md` — 5 commits
- `docs/ZERO_SHOT_CALL_REGISTRY.md` — 5 commits
- `docs/WINDOWS_AND_CHUNKS_REVIEW_ALL_PIPELINES_2026-12-01.md` — 5 commits
- `shared/contracts/k_validation.rs` — 4 commits
- `docs/evidence/full-review/REMAINING_2026-12-01.md` — 4 commits
- `src/orchestrator/mod.rs` — 4 commits
- `src/orchestrator/amt.rs` — 4 commits
- `assets/pipelines/modalities/IMU/main.rs` — 4 commits
- `assets/pipelines/modalities/hyperspectral/main.rs` — 4 commits
- `src/lib.rs` — 3 commits
- `docs/FULL_STATE_CAPTURE_2026-11-27.md` — 3 commits
- `docs/MASTER_TEST_GUIDE.md` — 3 commits
- `docs/TEXT_PATH3_COMBINED_DESIGN_2026-12-01.md` — 3 commits
- `assets/pipelines/modalities/BCI/main.rs` — 3 commits
- `assets/pipelines/modalities/biology/main.rs` — 3 commits
- `assets/pipelines/modalities/network/main.rs` — 3 commits
## Addendum (currency review, same day)
Commits after this manifest was generated: the no-caps pass (4539a4d), the full capture pass (86eb237), the gap completion (cd5c1e3, 47750ef), the currency review (a870067 and following). Regenerate with the script in this document's header (`git log --since="2026-12-01 00:00" --name-status`) for the exact current list; the integrity result at the last regeneration: none missing, none empty; 52 changed Rust files parse (`rustfmt --emit stdout`, parse-only, proven to detect a broken file) — which is NOT a compile.

## Verification done WITHOUT building or running tests (2026-12-01, after the third pass)
- **UI:** `ui/node_modules/.bin/tsc --noEmit -p ui/tsconfig.json` → exit 0, no errors (PrivacyChip, StatusBar, VaultChip, ReviewStoreView incl. the stalls / retries / judgment-rollup blocks, ForkLineageView + amtLineage grafts, the text node / edge renderers).
- **Rust:** all 54 changed `.rs` files parse (`rustfmt --emit stdout`, parse-only; proven to flag a broken file) — NOT a compile: type, borrow and trait errors remain possible until the build pass.
- **Data files:** `graph_derivation_rules.json`, `reserved_edge_types.json` parse; the relationship ledger check (`audit_relationship_emission.py --check-buckets`) passes (0 silent / 0 duplicate / 0 unreasoned).

## Third pass additions (2026-12-01, later) — every file touched
- `assets/pipelines/modalities/text/main.rs`: grammar-edge vote, far cross-sentence pairs, ContainedBy inverse, cross-chunk coreference merge, Phase 4 paragraph confirmation, `link_to_modality` typed relations + `linked_graph_candidates`.
- `src/orchestrator/graphs.rs`: `link_action_for` (cross-modal payload per pipeline). `src/grpc/mod.rs` + `ui/src/views/capture/ReviewStoreView.tsx`: `/capture/judgment-rollup` + tab.
- `assets/pipelines/modalities/radar/main.rs`: `LocatedAt`. `assets/pipelines/modalities/reserved_edge_types.json`: ledger move.
- `assets/pipelines/modalities/code/main.rs`: documentation_coverage / has_doc, test_coverage / tested_by, manifest `dependency_kind`, `imported_items`, TypeDependency, judged layer + pattern (`CreateGraph.judge`), `JudgeRelations`, `NominateAndJudge` (+ chunked pieces), `ParsePython`, native Python in Analyze (`OZONE_CODE_PYTHON_NATIVE`).
- **NEW FILE** `assets/pipelines/modalities/code/pysyn.rs` (+ 1 unit test).
- Docs: `TO_EMIT_NEXT_TRIAGE_2026-12-01.md`, `CODE_CALL_GRAPH_REDUNDANCY_LEDGER_2026-12-01.md`, FULL_STATE §16–§20, MASTER_OPEN_ITEMS §H / §I, register §V, ZERO_SHOT §45.

## Autonomous continuation additions (2026-12-01, after the third pass)
- **NEW FILES:** `src/orchestrator/code_relations.rs` (automatic SimilarTo + Refactors triggers, `replacement_pairs` + test), `tools/relationship_audit/gen_ui_emitted_edges.py`, `ui/src/graphRenderers/emittedEdgeTypes.json` (generated), `docs/TO_EMIT_NEXT_TRIAGE_2026-12-01.md`, `docs/CODE_CALL_GRAPH_REDUNDANCY_LEDGER_2026-12-01.md`.
- `src/orchestrator/adapters.rs` (judge injection `OZONE_JUDGE_INJECT`; code CreateGraph hook), `src/orchestrator/mod.rs` (module), `src/orchestrator/file_reader.rs` (code/text CreateGraph `judge`), `src/grpc/mod.rs` (`/capture/code-relations`, `/zsei/stats`), `src/zsei/query.rs` + `src/types/zsei.rs` (`GetStats`), `src/consciousness/voice_loop.rs`, `assets/pipelines/general/context_aggregation/main.rs` (no caps).
- `assets/pipelines/modalities/code/{main.rs,pysyn.rs,rustsyn.rs,Cargo.toml}` (JudgeRelations / NominateAndJudge / JudgeProjectRelations / JudgeRefactors, fingerprint reuse, parity log, native Python + Rust paths, data flow, lockfile reader, cross-file types, `quote` dependency), `assets/pipelines/modalities/geospatial/main.rs` (geocoding via geospatial-mcp, ExtractPlaceReferences), `assets/pipelines/modalities/text/main.rs` (entities + topics by traversal).
- UI: `ReviewStoreView.tsx` (code relations), `StatusBar.tsx` (ZSEI), `graphRenderers/{index,codeEdges,codeNodes,imageEdges,mathEdges}.ts`.
- **Sidecar race CLOSED (2026-12-01):** the semantic sidecar is one file PER RELATION (`graphs/code_semantic_<project>__<relation>.json`), so `JudgeProjectRelations` (per relation) and `JudgeRefactors` (Refactors only) never write the same file, and the host serialises the Refactors writers with an async mutex. `GET /capture/code-relations` reads every `__<relation>` file of the project.

## 2026-12-02 additions (after the restart) — native readers
- NEW FILES: `biology/kgml.rs` (on `shared/xml.rs`), `network/netconf.rs`, `dna/gff.rs`, `proteomics/sif.rs`; each with unit tests.
- `biology/main.rs` (`ReadKgml`, `GeneNode`), `network/main.rs` (`ReadNetworkConfig`), `dna/main.rs` (`ReadGff`), `proteomics/main.rs` (`ReadInteractions`), `kinematics/{main.rs,urdf.rs}` (URDF transmissions), `3D/{main.rs,glue.rs,readers.rs}` (glTF skins / animations); ledger + generated UI edge file.

## 2026-12-02 (later)
- new: `assets/pipelines/modalities/code/jsflow.rs`
- edited: code, audio, haptic, electromagnetic, BCI, IMU, biology, CAD, kinematics `main.rs`; `3D/mesh_study.rs`; `src/orchestrator/adapters.rs` (SortSpikes, ExtractSSVEP judged); `tools/edit_check/shape_check.py` (enum variant definitions are not struct literals)
- 2026-12-03: new `docs/TO_EMIT_NEXT_ALL_2026-12-02.md`; edited 3D, CAD, biology, control, electromagnetic, geospatial, haptic, hyperspectral, kinematics, math, network, radar, sonar `main.rs`; `ui/src/graphRenderers/mathEdges.ts`.
- 2026-12-03: six judged relationship sites; edited 3D, geospatial, hyperspectral, proteomics, radar `main.rs`, `src/orchestrator/adapters.rs`.
- 2026-12-03 readers: CAD/fcstd.rs (expressions), CAD/main.rs, network/{netconf,main}.rs, shared/modality_ext.rs (`.cfg` sniffed).
- 2026-12-03: new proteomics/maxquant.rs; edited proteomics, network, depth main.rs, modality_ext.rs, adapters.rs.
- 2026-12-03: bgpdump reader — network/{netconf,main}.rs, modality_ext.rs.
- 2026-12-03 later: code, geospatial, text, sonar, hyperspectral, video, audio, depth main.rs; ui codeEdges.ts; src/orchestrator/jurisdiction.rs; src/zsei/query.rs.
- 2026-12-03: ENVI spectral library reader — hyperspectral/{real,main}.rs.
- 2026-12-03 forks: sonar, radar, depth, electromagnetic, haptic, sound, thermal, 3D (main, readers, glue), CAD (main, step), control, dna (main, new orthoxml.rs), biology, kinematics; modality_ext.rs, adapters.rs.
- 2026-12-03: tools/relationship_audit/gen_ui_emitted_edges.py, ui/src/graphRenderers/{index.ts,emittedEdgeTypes.json}.
- 2026-12-03 fork C: depth/{main,pointcloud}.rs, biology/{main,grn}.rs.
- 2026-12-03: code/main.rs (structural pattern nomination).
- 2026-12-03 fork D: new kinematics/{mechanism,import}.rs, network/pcap.rs, proteomics/mgf.rs; kinematics, network (main, netconf), proteomics main.rs.
- 2026-12-03: text/main.rs (hub heading topics).
- 2026-12-03 fork E: radar/{main,real}.rs, depth/{main,pointcloud}.rs, control, haptic, electromagnetic main.rs.
- 2026-12-03 fork G: src/orchestrator/{specialist_readers,file_reader}.rs, shared/modality_ext.rs.
- 2026-12-03: src/orchestrator/{graphs,graph_on_link}.rs (specialist reader after a failed build).
- 2026-12-03 fork F: new dna/align.rs, geospatial/dem.rs, proteomics/mzml.rs, biology/export.rs; dna, geospatial, proteomics, biology, IMU, chemistry main.rs.
- 2026-12-03: new tools/state_capture/gen_handoff.py, docs/handoff/00–08; README pointer.
- 2026-12-03: new tools/voicebox-presentation/nominate_relations.py; shared/modality_ext.rs (reasons for .asc / .mzML); gen_handoff.py (writer routes, tuple producers).
- 2026-12-03: UI GraphQueryConsole.tsx, RelationshipCoverageView.tsx, CapturePanel.tsx; gen_ui_emitted_edges.py.
- 2026-12-03 forks H / I + host: 22 modality files, new kinematics/mjcf.rs, electromagnetic/sigmf.rs, proteomics/uniprot.rs, dna/vcf.rs, sound/modulation.rs; adapters.rs, file_reader.rs, modality_ext.rs, crosslink.mjs.
- 2026-12-03 (no forks): new kinematics/models.rs, network/mrt.rs; kinematics, network, eeg, thermal, code main.rs; code/{jsflow,pysyn}.rs; modality_ext.rs.
- 2026-12-03: geospatial/{dem,main}.rs (GeoTIFF), code/jsflow.rs (member writes).
- 2026-12-03: results_as_analysis in BCI, CAD, IMU, biology, chemistry, control, depth, electromagnetic, geospatial, haptic, hyperspectral, kinematics, math, network, proteomics, radar, sonar, sound, thermal; new tools/state_capture/producer_verdicts.py.
