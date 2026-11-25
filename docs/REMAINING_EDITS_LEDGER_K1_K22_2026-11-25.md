# Remaining edits to capture everything (ledger K1–K22) — 2026-11-25
Source: the study (levers L1–L8), the J/H/X/Y/R ledgers, and the emission audit (293 declared-but-never-emitted relationship types outside audio/EEG/BCI). "EDIT" = code/tool still to write; "RUN" = operator-controlled run, no edit; UI last (J16/H23). Status = NOT STARTED unless noted.

## A. Voice / graph-search levers (the path toward 10–20 %)
| K | edit | lever | where |
|---|---|---|---|
| K1 | **X7b** register class profiles (`ozone-<lang>-<class>`) as profile CONTAINERS + ledger so the host can resolve them from the graph (X7 host/pipeline side is already edited) | L1/L3 | tool/script using `create_profile_container` path |
| K2 | **X11a–c** class baseline columns `source_tilt_db`, `breathiness = 1−harmonic_ratio` (remeasure_baselines/fit_phone_acoustics) → `Profile` fields (clamped, defaults = current constants) → engine source stage (Klatt TL/AH, open quotient) + `OZONE_AVB_OFF=source` | L3 | tools/voicebox-presentation, voice/avb.rs |
| K3 | **trajectory cells consumer**: per-(phone,left,right,stress,position,class) onset/mid/offset formants + duration from `context_cells` loaded by the engine (graph-resolved by the host like X7, cache fallback) with BACKOFF to coarser cells below the n floor | L1 | voice/avb.rs + fit script + host resolve |
| K4 | **graph-resolved fraction logging**: every render/Describe reports per-phone cell n, backoff level and the share of phones above the floor (so a WER change is attributable; thin cells visible) | study §5.3 | voice, spss |
| K5 | **same-word retrieval (L5)**: `graph_tokens` tool/route — Lexeme container → aligned tokens of that word across speakers (span-out over the J8 lineage), returns durations/trajectories/F0 with provenance ids | L5 | graph-mcp server + host route (or `/graph/query` preset) |
| K6 | **realised-vs-Lexicon reductions (L4)**: `fit_reductions.py` (function-word/schwa/position reductions from speech_links realisations vs Lexeme phones, with alternates) + engine front-end loader + ablation flag | L4 | tools/voicebox-presentation, voice front end |
| K7 | **ladder runner**: one script rendering the held-out set per lever (OZONE_AVB_OFF combos), WER + paired-bootstrap CI + per-sex, writes a graph Run node ValidatedBy the gate (extends stage_wer.py + run_record) | study §5.1 | tools/voicebox-presentation |
| K8 | **second ASR ruler** (a different recogniser/model size than Whisper base.en) behind the same gate; operator picks the model | study §5.2 | stage_wer.py |
| K9 | SPSS: cell backoff/coverage in `Describe`; wire K3/K4 into `Speak` so the SPSS and rule engine share one cell source | L8 | shared/spss.rs, general/spss |
| K10 | Y13 reference voices (Piper/others) as graph Recording entities through the same Measure pipeline (reference only, never training) | comparison | graph_corpus.py + docs |
| K11 | L6 pause/rate hazard FIT (model written; fit script `fit_variation` run + loader check) | L6 | tools + voice/variation.rs |

## B. EEG / cross-modal
| K | edit |
|---|---|
| K12 | **EEG feature builder**: `build_eeg_features.py` — turns KaraOne windows (via the eeg `Measure` action on the raw .set/.fdt samples) and the Sentdex `eeg_band_features.npz`/session arrays into the `X,y,group` npz that `fit_eeg_trials.py` reads (missing today) |
| K13 | write the Measure results back onto the `Window` nodes of the `eeg_trials` graph (band power per channel as node properties) — the extractor currently records sample indices only |
| K14 | span `Measure` for the other signal modalities named in H17: IMU, radar (band/Doppler descriptors), plus video shot/scene, hyperspectral — same shape as the EEG/audio Measure |
| K15 | KaraOne EEGLAB `.set` event reader inside the pairing verifier if `scipy` cannot read the file's event struct (J7 fallback), and recorded as a Validation record into the graph |

## C. All-modality relationship emission (audit: 293 declared types never emitted outside audio/EEG/BCI)
| K | edit |
|---|---|
| K16 | triage ledger per modality (3D 19, CAD 14, IMU 4, biology 24, chemistry 10, code 9, control 9, depth 9, dna 14, electromagnetic 9, geospatial 16, haptic 8, hyperspectral 8, image 6, kinematics 13, math 12, network 15, proteomics 16, radar 25, sonar 14, sound 8, thermal 10, video 10): each type → derivable-from-the-data (emit) / needs another modality (cross-modal pass) / reserved with reason; extend `reserved_edge_types.json` |
| K17 | the emission edits themselves, modality by modality, J2-style (time/containment/order from measured data), re-ratcheting `emission_baseline.json` after each |
| K18 | J12: one REAL recorded graph per modality from the real-data set (RUN + recorder), starting with the 14 fixture dirs that have none |

## D. Wiring, tools, hygiene
| K | edit |
|---|---|
| K19 | R7 consumer: the tool-creation path reads re-mcp findings with `graduate_as` (provenance `discovered_via: reverse-engineering`, citations = probe trail) |
| K20 | start/supervise the tool servers that are down (re 3260, android 3277, browser 3280, farm 3281, document 3282) — autostart after host restart (Y14 finding) |
| K21 | `build_guard` call wired into the e2e/build scripts so builds refuse under memory pressure (OOM finding) |
| K22 | UI LAST: J16 + H23 (all captured in the audit doc §8 and the G ledger) |

## Parked with the phone (operator: later): R8, R9, R10, USB data path. Not edits (RUN, operator-controlled): Lexicon resolve of new corpora; align dev-other/train-clean-100 streaming; re-measure baselines at 10 kHz; `run_fit_all.sh`; SPSS Train; whole-corpus held-out.
