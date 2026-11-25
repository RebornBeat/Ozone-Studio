# FULL STATE as of 2026-11-24 (late) — everything built, edited, running, measured, ruled, and remaining

Companion docs: GRAPH_FIRST_TRAINING_AND_TESTING_ALL_MODALITIES_2026-11-24.md (method + findings), VOICE_V1_V11_EDIT_LEDGER_2026-11-24.md, VOICE_W1_W10_EDIT_LEDGER_2026-11-24.md (remaining edits, captured first), ALL_MODALITIES_GAP_ANALYSIS_AND_TRAINING_PLAN_2026-11-24.md, SOUND_MODALITY_AUDIT_AND_NATIVE_PLAN_2026-11-24.md, CALL_SITE_EXPANSION_REVIEW rows 26–32, STATIC_LOGIC_REGISTRY (2026-11-24), EDITS_PENDING_BUILD_TEST (E37–E41), CHECKLIST.md (2026-11-24 entries).

## A. BUILT AND TESTED (compiled, tests passed, run live)
| item | evidence |
|---|---|
| voice pipeline (V1 duration rules, V2–V4 pause/range/variation, V8 tones/nasal/segmentation, IPA rendering, `avb_off` ablation flags) | 18 tests pass; deployed `target/pipelines/release/voice` |
| audio pipeline (any-format decode, Describe, Align with 3 tied sub-states/phone) + `shared/align.rs` + `shared/acoustics.rs` | 29 tests pass (align 2); deployed `…/release/audio` |
| host (judge-route failure semantics, `/lexicon/segment`) | `cargo build` clean; host restarted and running |
| own aligner | self-test on engine renders (exact boundaries): **19.0 ms mean, 92.6 % ≤50 ms**, likelihood non-decreasing (gate ≤30 ms / ≥80 %) |
| human alignment (uncapped input) | 2,010 of 2,703 LibriSpeech dev-clean utterances / 40 speakers aligned (real-Lexicon words only), 0 skipped, 8 EM iterations |
| graph-first corpus | containers 51847–51849 (all 2,703 recordings, 54,402 words); 51852–51859 (2,010 aligned, 125,305 phone tokens); graph-mcp `speech_corpus` extractor, speaker-sharded (no cap) |
| fitted duration rules | 10 rules from 125,305 tokens → `zsei_data/voice/duration_rules.json`, loaded by `duration.rs` |
| baseline file | `zsei_data/voice/baselines/ozone-default.json` (LibriSpeech, 40 speakers / 104 windows — a SEED, to be re-measured on all windows) |

## B. MEASURED (voice; Whisper base.en, 61 sentences, 918 words, same ruler)
base 52.6 % · rules on 49.5 % · dur off 48.3 % · human baseline active 55.8 % (vary off 49.5 / pause off 51.0 / range off 52.9) · **fitted durations + variation off 48.0 %** · **fitted + human baseline on 53.6 %**. Pauses: 10.6 % of word gaps ≥100 ms (p10/p50/p90 110/290/610 ms; share ≈10.5 %). Phrase-final lengthening vowel ×1.6, coda ×1.5; stress/voicing context effects small in continuous speech; initial constants were wrong. Variation costs ~5.6 points while unfitted — it stays ON and is fitted, not dropped. Target stated by operator: 10–20 % WER.

## C. EDITED, NOT BUILT, NOT TESTED (this pass: "capture all edits, no builds, no tests")
| id | what | files |
|---|---|---|
| W1 | audio `Measure {items:[{id,audio_path,spans:[{label,start_ms,end_ms}]}]}` — native per-span F1–F3 (LPC, central half), rel dB, F0, harmonic ratio, tilt | assets/pipelines/modalities/audio/main.rs |
| W2 | `fit_phone_acoustics.py` — per-phone medians from graph containers via `Measure`; writes `phone_tables_*.json` format the engine loads; installs only with `--install` after the gate | tools/voicebox-presentation/ |
| W3 | tables load from `<data_dir>/voice/phone_tables/default.json` by default (`OZONE_AVB_TABLES` still wins; `OZONE_AVB_OFF=tables`); render provenance reports `tables` and `duration_rules` | voice/avb.rs, voice/main.rs, duration `pub mod` |
| W4 (engine side) | fitted pause model: `Timing {hazard by words-since-pause, length p10/p50/p90}` read from the baseline file's `timing` section, used for pause placement instead of the static rule when present | voice/variation.rs, voice/avb.rs |
| W5 | `fetch_corpora.py` — verified-listing downloads (OpenSLR 12) with md5 vs publisher, safe extraction, quarantine → `~/ozone-data/real/`; RUNNING in background (dev-other, test-clean, test-other, train-clean-100) | tools/voicebox-presentation/ |
Compile risks for the next build: `Measure` closure borrow (`med(&mut f1)` then `f1.len()` inside `json!`), `duration::source()` import path (`avb::duration` now `pub mod`), `variation::Timing` field `timing` added to `Draw` (all constructors), `words_since` mutable in the pause block, unused-variable warnings.

## D. STILL TO EDIT (captured in the W-ledger, not yet written)
W4 data side `fit_variation.py` (hazard, pause lengths, per-speaker rate/range from every aligned gap and every window → baseline `timing` section) · W6 `corpus_manifest.py` (LibriSpeech/VCTK/FLEURS/CV layouts → speech_corpus JSONL → graph shards) · W7 graph-mcp `lexicon_timing` extractor (Lexeme/phone timing relationships with Recording provenance) · W8 `lexicon_gap_status.py` (gap words ↔ real data arriving; excluded utterances rejoin) · W9 held-out split + bigger eval set on the graph; Piper/other voices as graph entities · W10 registries/guides.

## E. RULINGS IN FORCE (all in memory + docs)
No caps / no subsampling (only a declared held-out split) · real data only; NO letter-to-sound or engine-made phones in training (gap words stay out, captured natively in the Lexicon, resolved by real data) · no stage dropped on an unfitted ablation; variation stays ON · graph first, read from graph, write back with relationships · forced aligner NOT installed (own aligner) · microphone OFF, consent gate unchanged · no confidence scores; jurisdiction reviews answered by the agent; downloads via quarantine + download_check, listing-verified URLs · local first then EU.

## F. REMAINING (ordered)
1. Finish W-edits (D) → ONE build pass: cargo build audio+voice+host; unit tests for Measure (synthetic vowel F1/F2 recovery), table loader, Timing; run W2 on one container, then all; run W4 data fit; gate (WER + distance + V10 acceptance); WER stage runs with variation ON; `wer_by_phone.py` per-phone/word error analysis.
2. Data: finish downloads (dev-other, test-clean, test-other, train-clean-100 → ~7 GB; train-clean-360 21 GB and train-other-500 82 GB need disk — host has 27 GB free: operator decision/extra disk); VCTK, FLEURS, VoxLingua107, Common Voice (verify listings + licences); real pronunciations for the 710 gap words; resume Commons language and animal harvests; graph every corpus (shards), align all.
3. Fit everything on the full graph: acoustics (W2), durations at finer resolution, rate/pause/range (W4), per language after LID; Lexicon timing relationships (W7); redo Piper comparison from graph rows (reference only); re-measure baselines on every window.
4. LID (VoxLingua107 + FLEURS, held-out gate) → per-language rules; nine Commons languages aligned; mammals (per-species baselines, call-level, all bands), EEG language links.
5. All modalities: generic signal core; extractors with relationships for the zero-edge graphs (control, electromagnetic, haptic, hyperspectral, network, proteomics, radar, video); cross-modal edges (Recording→SoundClass/Species/EEG window); per-modality engines' honest-stub Analyze replaced.
6. Ops: ears-mcp/graph-mcp autostart after host restart (needed `POST /mcp/tools/<tool>/autostart`); OpenRouter key into the vault (operator: `! ./target/debug/ozone-studio vault set ApiKey OPENROUTER_API_KEY`) then re-run judgments strength-N; end-of-campaign reverts (restore ~/ozone-backups/amt_reexpansion_candidates.2026-11-23.json, restart host without sweep switches OZONE_KEYWORD_SETTLE=off / OZONE_LEGAL_REVIEW=off, delete attach_tmp/); meta_fallback to Ozone's own chain + BitNet fallback test; CAD walk B4 and other walk-campaign tests; release file claims; v3 presentation (v1+v2 content + v2.3 progression: `tools/voicebox-presentation/baseline-voice-v2.3.html`); Artifact publishing failed twice (service error) — retry later.

## UPDATE 2026-11-24 (build/test pass for W1–W9 begun)
BUILT + TESTED: audio (30 tests incl. new synthetic-vowel formant recovery) and voice (20 tests incl. Timing/parse) build clean; W1 `Measure` works end to end through the deployed audio binary; W2 `fit_phone_acoustics.py` ran on ALL aligned graph containers (118,917 phone tokens, 1,917 recordings, 37 speakers; 3 of 40 speakers held out = 93 recordings by `heldout_split.py`; 39 phones). HELD-OUT GATE (93 utterances, 1,822 words, all stages on, variation ON, Whisper base.en): **hand table 45.8 % WER; fitted table 79.6 % → REJECTED, NOT INSTALLED.** Findings: the measured back-vowel F2 is biased high (AO F2 ≈ 1890 Hz, AA ≈ 1570 Hz; typical ≈ 900 / 1100) — the LPC picker (order 12, first three resonances with bw<400 Hz) skips true F2 for back vowels; the table also replaces hand durations by 10 ms-quantised medians (shorter). Next: ablate (durations-only table), improve the formant measurement (per-vowel tracking / wider bandwidth tolerance / sex-normalisation), re-fit, re-gate. Hand-table + fitted-duration-rules + human-baseline variation ON currently scores 45.8 % on the held-out speakers.
