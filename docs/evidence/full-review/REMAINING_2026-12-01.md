# Everything remaining, 2026-12-01 (consolidated; additive)

Sources read for this list:
- `NOT_BUILT_REGISTER.md` sections A–K (pre-11-27, pointer only, §F below), L, M, N, O, P, Q, R, S1–S13;
- `CHECKLIST.md`;
- `docs/ALL_REMAINING_WORK_2026-11-26.md`;
- `docs/VOICE_LIVE_CAPTURE_STATE_2026-11-30.md`.

Every row names its register ID; the register holds the evidence. Nothing here is marked done unless it was built AND tested (unit or live), and the row says which.

Levels:
- **LIVE** = verified on the running host;
- **TESTED** = unit tests pass;
- **BUILT** = compiled;
- **EDITED** = source changed, not compiled;
- **CAPTURED** = designed / recorded only.

## A. Blocking the presentation (the operator's goal: test every modality on real files, display, then the narrated presentation)
| # | Item | State | Next |
|---|---|---|---|
| A1 | **S5:** 6 of 16 real files got NO FileReference container (DNA FASTA, chem SDF, GeoJSON, OBJ, STEP, URDF). Cause: file_link wrote fine modality names into the coarse container `Modality` enum → CreateContainer refused → `.ok()?` hid it. | EDITED 2026-12-01 (coarse modality + loud failure); file_link build running | Build → re-link those 6 folders → graph-on-link queues them → serve their call sites |
| A2 | **S5:** karate.gml (network) and uci_standing.csv (IMU) linked as **Text** → text analysis, not a network / IMU graph | CAPTURED | Check the route table (`modality_ext::route`) for .gml / IMU .csv vs the graph-tool routes; fix per the route table, not a new path |
| A3 | **Text transcript (777-126732.trans.txt):** `failed_analyze`, retrying. S9: rejected paragraph candidates skipped with no review row (lines 1–7 lost); S8: one utterance per line = ~7 calls per line | CAPTURED (S8 / S9) | Decide S9 (keep rejected candidates for review) → fix → re-run |
| A4 | **Results display** (artifact page per modality: real file, source / licence, graph stats, what the graph shows) | NOT STARTED | After A1–A3: read the ledger + containers |
| A5 | **Presentation** (Slides type; narration ideally by Ozone's own voice; use cases for good across speech, vocals, medicine, EEG, DNA, …; credits from `~/ozone-data/real/manifest.tsv`) | NOT STARTED | After A4 is reviewed |

Already complete on real files:
- speech (wc_m105 .ogg) → graph 53987;
- audio (Sintel .wav) → 53988;
- EEG (KaraOne .npz, signal tool) → 53989;
- phylogeny (.nwk) → 53893;
- image (Vitruvian .jpg) → 54163;
- PCB (.kicad_pcb) → 54165;
- video (Sintel .mp4) → 54171.

Each still needs its graph CONTENT checked (A4), not just the status.

## B. Built + tested, not yet live (need the next host rebuild + restart)
| # | Item | State |
|---|---|---|
| B1 | S11 fix 2: `parse_yes_no` reads every answer object (all agree → vote; YES+NO → none) | TESTED (k_validation 7/7) |
| B2 | Everything in A1 / S13 / S7 / S2 once built (host-side parts) | — |

## C. Live defects found today, open
| # | Item | State |
|---|---|---|
| C1 | **S2:** the shared vote primitive counts a failed / unparseable vote as "no"; no per-vote outcome; no pause + retry | CAPTURED (design: Confirmed / Refused / Failed(cause)); operator review (touches every vote site) |
| C2 | **S7:** text votes lose `call_site` + `exclude_models` on the nested pipeline-9 path (N6/M4 not effective for text; votes reach the answering agent) | CAPTURED; next: log which pipeline-9 branch (direct reason) |
| C3 | **S10:** voice confirmation votes are NOT captured anywhere (prompt / model / raw reply / parsed) | CAPTURED; fix at the voice call site |
| C4 | **S6:** each restart re-raises "initial main AMT for this project"; duplicate / self-referential AMTs (54050 from 53962's own label) | CAPTURED |
| C5 | **S12 (a):** OZONE_LLAMA_SERVER_URL not seen by `classify_destination` (a remote keep-warm URL would be labelled local) | CAPTURED (part of S13) |
| C6 | **O1 residual:** host memory growth after the arena fix (~0.76 → ~1.0 GB over ~3 h) | OPEN; guard at 4.5 GB |
| C7 | 122 stale pending agent requests from before this host start (M7: records, not answered) | kept as records |

## D. Designed / decided, not built
| # | Item |
|---|---|
| D1 | **S13:** two status indicators (P2P connection kept; PRIVACY "Local only" vs off-device destinations). Operator ruling captured; build order in the register |
| D2 | **Vault item (b):** chain calls read provider keys from the vault (config.toml api_key LEFT as is by the operator) |
| D3 | **Q:** 18 designed-not-built call sites (register §Q, CALL_SITE_EXPANSION_REVIEW §A "NEEDS SITE") |
| D4 | **L7:** graph-mcp tests for the host-owned extractors (text / dna / geo / code) |
| D5 | OMEX span unit (earlier "later" list) |

## E. Voice Box (register §P; VOICE_LIVE_CAPTURE_STATE)
- **P1** Y17 calibration (NOT RUN).
- **P2** §9 run order: lexicon resolve, align, re-fit, sanity, run_fit_all (NOT RUN since 11-25).
- **P3** 7 CRITICAL sanity flags.
- **P5** Piper reference set (required before the robotic fallback + Piper removal).
- **P6** per-category live-training profiles.
- **P7** X7b + Measure run.
- **P9** decision: do live self-heard renders join the evaluation set?
- **P10** the unexplained missing 11-24 render.
- **P11** living-baseline default voice (docs-only by decision).
- **Live today:** speech confirmed + spoken at 12:25, 13:04 and ~13:17 UTC after S11 / S11b / S11c (BitNet in its own chat format + end-of-turn stop, both optional routes verified).

## F. Earlier register sections (A–K, L1–L16, M1–M7, N1–N10)
- Their open rows stand as written in the register; not repeated here.
- Rows closed since: N1–N10 BUILT + unit-tested (R); M1 LIVE; L15 superseded by S4 / S11.

## G. Data acquisition (later, by the operator's order)
- Resume the EEG download walk (paused, nothing downloaded).
- Batches 2+ via web_search → URL link (pipeline 31) → download_check.
- Link batch 1's source URLs through pipeline 31.

## H. Decisions waiting on the operator
1. **S2:** 3-way vote outcome (touches every vote site).
2. **S9:** keep rejected paragraph candidates for review (and whether one-utterance lines are paragraphs).
3. **S13:** build now or after the presentation.
4. **P9.**
5. **Live training:** readiness to switch it on.

## Added 2026-12-01 14:25 UTC (after W4)
| # | Item | State |
|---|---|---|
| C8 | **S17:** keyword_validate failed 28,636 times today on the missing env key, never pausing | OPEN (route via the meta chain; pause on a missing key) |
| C9 | **S18:** 493 keyword calls held as card_number (likely utterance IDs) | OPEN (verify; detector refinement) |
| C10 | **S19 / T5b:** votes reached the proposer because pipeline 9 dropped exclude_models | FIXED + unit-tested; live confirmation pending |
| D6 | **S16:** doctrines missing as methodologies: no self-reported confidence; never cap training data / no letter-to-sound; privacy routes | for the meta loop |
| B3 | T1 / T2 / T3 / T5 / T6 / T7 | LIVE since 14:10 UTC (T6 confirmed; the others confirm as their cases occur) |

## Added 2026-12-01 ~15:25 UTC
| # | Item | State |
|---|---|---|
| B4 | T5 + T5b votes skip the proposer | LIVE-OK 14:29 |
| B5 | T2 rejected candidates kept for review | LIVE-OK 14:45 (33 rows, all from failed votes: re-judge after T4) |
| B6 | T4 a failed vote is re-asked, never a no | TESTED (text 45/0/1, host 395/0); release building, live at restart |
| C11 | S20 BitNet concurrent votes 219–334 s each | OPERATOR DECISION (sequential for a local voter / keep-warm server) |
| C12 | S21 OpenRouter free: 429 per-minute + daily; a tool-only model served (HTTP 400) | OPEN (a catalog capability check) |
| C13 | the 33 rejected transcript lines: re-judge from the review store once T4 is live | OPEN |

## Update (end of the edit phase, 2026-12-01)
- E1, E2, E5, E7, E8, E9, E10, E11, E12, E13 and E14 are EDITED (see FULL_STATE_AND_ALL_LEFT_2026-12-01 §8).
- **Left:** E3 Path 3, E4 routing, E15 methodology gaps, the E9 / E10 leftovers (§8.3), the verify list, operator decisions (§8.4), then build + tests (§8.5).
