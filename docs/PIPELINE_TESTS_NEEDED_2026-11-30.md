# Pipeline tests: what ran, what every pipeline still needs (2026-11-30)

**Sources:**
- Unit counts: `target/build_logs/pipe_<crate>_test.log`, from the 2026-11-30 pass run alone under the memory guard plus the re-runs after fixes. Format: passed / failed / ignored.
- Real data: `~/ozone-data/real/<dir>` as listed today.
- Call sites: ZERO_SHOT_CALL_REGISTRY (§1–§39) and CALL_SITE_EXPANSION_REVIEW §A.

Nothing is marked done above the level it reached.

## Test levels every pipeline needs (the same four for all)
- **U. Unit:** `cargo test --release` per crate, run alone (`target/build_logs/build_pipes.sh` with MODE=test).
- **R. Real data:** Analyze → CreateGraph on a real file of each format the route table gives the crate. Counts are cross-checked against an independent reader or a published number, never against the crate itself.
- **C. Call sites live:** with the host up and the model chain served, every named zero-shot site of the crate runs once on real input. Its reply is captured (zero_shot_calls.jsonl); unreadable replies go to the review queue, never dropped.
  - Blocked for non-walk jobs by §A row 69 (routing decision).
- **G. Graph live:** link the file (ozone_link) → graph_on_link ledger `complete` → the graph is read back by its id (G-EDIT) → one edit → re-read shows the edit → graph_fanout classifies every edge type (span-out weights).

## Per crate

### Modalities (28)
| crate | U (11-30) | R: real data available | R / C / G status and what is needed |
|---|---|---|---|
| 3D | 48/0/0 | mesh: obj ×2, glb ×1 | R / C / G not run this pass |
| audio | 30/**1**/0 | audio wav ×1; librispeech (flac) | **U fails: chord defect** (§A 62, decision). R not run |
| BCI | 11/0/0 | none (xdf / BCI streams awaiting) | R: needs a real BCI recording |
| biology | 11/0/0 | bio: GRN txt / json (yeast) | graph-tool GRN extractor run (FFL 70 = published, 11-30 earlier session); host R not run |
| CAD | 11/0/0 | cad: step ×1, fcstd ×1; pcb ×5 (graph-tool route) | pcb REAL-DATA + LIVE (11-30); STEP / FCStd R not run |
| chemistry | 19/0/0 (re-test pending: key-chain removal) | chem: xyz, sdf | R not run this pass |
| code | 16/0/0 | the repo itself | R / C (code call sites) not run this pass |
| control | 25/0/0 (re-test pending: fallback removal) | control: npz ×2 (u / y / ts: awaiting extractor) | R: awaiting an extractor for that layout |
| depth | 11/0/0 | depth: png ×4, npy | R not run |
| dna | 4/0/0 | bio / graphfork fasta | R not run this pass; Newick via graph tool = study (11-30) |
| eeg | 3/0/0 | eeg: KaraOne npz ×3 (graph-tool signal route) | signal route REAL-DATA (11-30). **Native EDF / BDF / GDF / BrainVision / EEGLAB: NO FILE on this machine**: needs real recordings |
| electromagnetic | 11/0/0 | antenna json / zip | R not run |
| geospatial | 28/0/0 | geo: geojson ×1 | R not run this pass; OSM XML needs a real .osm |
| haptic | 16/0/0 | none | R: needs real haptic data |
| hyperspectral | 16/0/0 | hyper: mat ×2, npz (cube / gt: awaiting) | R not run |
| image | 29/0/0 | image: jpg ×4 | R / C not run this pass |
| IMU | 17/0/0 | imu: txt / csv ×14 | R not run |
| kinematics | 11/0/0 | robot: urdf ×1 | R not run (BVH needs a real .bvh) |
| math | 9/0/0 | none in real/ | R: a real math document |
| network | 11/0/0 | network: gml, txt (edge list; graph-tool route) | R not run |
| proteomics | 20/0/0 | none in real/ (pdb / mmcif) | R: a real structure |
| radar | 16/0/0 | radar: json / csv / txt ×34 | R not run |
| sonar | 11/0/0 | none | R: needs real sonar data |
| sound | 22/0/0 | audio / librispeech | R not run |
| text | 44/0/**1** | any document | **C / G: live-host test ignored with its reason** (run `-- --ignored` with the host up); live link 11-30 failed honestly on routing (§A 69) |
| thermal | 15/0/0 | thermal: npy ×60, jpg ×60 | R not run this pass |
| uidocument | 69/0/0 | — (library crate, no binary) | — |
| video | 13/0/0 | video: mp4 ×1 | R not run |

### General (15)
| crate | U | needs |
|---|---|---|
| methodology_create 21, spss 22, traversal_ml 14, voice 20, package_link 5, task_manager 1 | all pass | R / C per their call sites (methodology authoring, voice choice: served live by the agent) |
| blueprint_create, context_aggregation, file_link, library_tab, prompt, settings_tab, url_link, web_search, workspace_tab | **0 tests** | **U: none exist.** Each needs unit tests. prompt: the model-routing tests (override vs base config; §A 69) are the most important |

### Consciousness (17): every crate 0 tests
Build only, per the standing order (consciousness last, no behaviour edits). Tests are to be written when that phase starts.

## Host
- 392 / 392 unit tests (11-27).
- NOT yet re-run after: `/graph/file`, the routes revert, `analysis_failure`.
- Needed: a unit test for `analysis_failure` / `is_missing_capability`, plus a live re-link of a text file once the release build finishes.

## graph-mcp
- BiologyGraphs 4 / 4.
- Extractors on native readers (pcb, phylogeny, signal) on real files: OK.
- The tests for the host-owned extractors (text / dna / geo / code) must become LEGACY comparisons (they are superseded by the host graph).

## Update 2026-12-01
- **text:** 44 / 0 / 1 after T2 (rejected-candidate capture). A test that a rejected paragraph / section / sentence writes a `caught_for_review` row is STILL NEEDED.
- **prompt:**
  - BitNet template + stop verified by real probes (CLI and keep-warm server);
  - unit tests for `build_bitnet_chat_prompt` and `strip_bitnet_turn_markers` are STILL NEEDED.
- **file_link:**
  - the S5 repair was verified live on 6 real files;
  - unit tests for `coarse_modality` and `wire_missing_container` are STILL NEEDED.
- **network:** `ReadEdgeList` verified on real karate.gml (34 / 78 / degree 17); a unit test with that file's numbers is STILL NEEDED.
- **Host:**
  - k_validation 7 / 7 (parser, real BitNet replies);
  - `excluded_chain_id_tests` written (host test run in progress);
  - T1 / T6 / T7 need a live check after the restart: no kill for time; voice_profile_confirm rows; no amt-loop task walked.
- **2026-12-01 14:25:**
  - **prompt:** `tests_2026_12_01` 3 / 3 (exclude_models round-trip, BitNet template, marker trim). The prompt "STILL NEEDED" items above are closed.
  - **Still needed:**
    - text: a rejected-candidate review-row test;
    - file_link: coarse_modality + wire_missing_container;
    - network: ReadEdgeList on karate numbers;
    - keyword_validate: a pause-on-missing-key test (S17);
    - the card detector: a false-positive test on utterance IDs (S18).
- **2026-12-01 15:25:**
  - **k_validation:** `a_failed_vote_is_asked_again_never_counted_as_no` (T4) passes in text (45/0/1) and host (395/0).
  - **Still needed:**
    - a live T4 check after the restart (a failed vote shows "retry N" in the text stderr / host log and the line is NOT rejected);
    - a test that a tool-only catalog model is kept out of a text chain (S21).
- **IDs (2026-12-01):**
  - **T5b:** covered by prompt `exclude_models_survives_the_trip_to_the_host`.
  - **S20:** still needs a timing check (one vote alone vs four concurrent on BitNet) after the operator's route decision.
- **2026-12-01 (end of edit phase):** every crate touched by E9 / E10 (list in FULL_STATE_AND_ALL_LEFT §8.5) needs build + tests. New tests: window_batch ×3, absorption gaussian, privacy ×2. Live checks: MASTER_TEST_GUIDE §30.
