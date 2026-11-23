# Baseline vs default, default ACCEPTANCE, per-profile handling, "train both", and capturing everything from Piper before it is removed — operator decisions 2026-11-23 (captured; build follows)

## 1. Decisions (operator, 2026-11-23)
1. **Deepen all and train both:** both routes proceed — (A) deepen the rule-based engine (S1–S4 of the intelligibility plan) AND (B) learn articulation natively from the captured corpora (S5). Each is judged by the same rulers (intelligibility WER, distance to the paired real/Piper audio, baseline correlation).
2. **Piper may be REMOVED once everything needed from it is captured** (removal of the robotic/espeak/festival fallbacks follows the same rule). Capture checklist below; removal happens only when the checklist is complete AND the engine has passed the acceptance gate (so there is never a moment with no understandable voice).
3. **Baseline is not the default.** The BASELINE is what real voices are: measured distributions per class/profile/language (counts, medians, p10–p90, provenance). The DEFAULT is the voice the system speaks when nothing else is chosen; it is an ERROR/CORRELATION against an understandable voice and the baseline, not a copy of either.
4. **Default acceptance + every other voice type per profile** are taken into account (below).

## 2. Definitions
- **Baseline(class, profile, language):** distribution of measured descriptors from many real speakers/sources (docs/BASELINE_DATASET_QUEUE…, corpus_baseline.py). Descriptive only.
- **Understandable:** passes the intelligibility ruler — Whisper word error rate on a fixed paired text set (real speakers' own transcripts) at or below a threshold (target stages <60 % → <30 % → <15 %; real 3.3 %, Piper 3.8 % today; engine ~100 %).
- **Default voice:** the single voice used when no profile/context chooses another. Its parameters are chosen to MINIMISE error against the baseline of the human-speech profile SUBJECT TO being understandable.
- **Default acceptance (a gate, run on every change to the engine/tables/profiles):** (a) intelligibility: WER ≤ the current stage threshold on the paired set; (b) baseline correlation: each measured descriptor (F0 centre, pitch range, tilt, rate, pause share, formant spread) lies inside the baseline's p10–p90 for its profile, and the distance to the paired real utterances (mel-cepstral distance after alignment, Piper while available) does not regress; (c) no fabricated numbers: every figure carries its measurement and source. A default that fails any part is not accepted — the previous accepted default stays in force and the failure is reported.
- **Per-profile handling:** every profile (human male, human female, calm, bright, whisper, flat, narration, species, instruments …) carries its own acceptance record: the baseline partition it is a deviation from (z-distance bounds), the intelligibility result for speech profiles, the ruler results, the date/version. `voice_profile_select` only offers ACCEPTED profiles (and says why a profile is withheld); a replying-to-a-human response selects the human profile in the reply language; other contexts select other profiles. A non-speech profile (animal, instrument) has no intelligibility test but has its baseline-distance acceptance.

## 3. Capture checklist BEFORE Piper (and the espeak/festival fallbacks) is removed
| # | What to capture from Piper | Status |
|---|---|---|
| 1 | Paired audio: the SAME texts rendered by Piper and by the engine, next to the real recordings of those texts (LibriSpeech dev-clean sentences with their transcripts) | TO DO (script next) |
| 2 | Per-utterance measurements with the same ruler (F0 centre/range, tilt, formants, rate, pauses) + WER for real, Piper, engine | partly done (10 sentences); extend to the paired set |
| 3 | Per-phone statistics from Piper renders (formant targets, durations, VOT, intensity) as an analysis-by-synthesis teacher for S5 | TO DO (needs the alignment step) |
| 4 | Piper identity: model/voice name, file hashes, licence, sample rate, phonemizer (espeak-ng) behaviour on the text set (phone strings captured) | TO DO (record from ~/ozone-models/piper-voices) |
| 5 | The Piper plug-in code path and the generic piper → espeak-ng → festival chain (assets/pipelines/general/voice/main.rs) documented before deletion; tests that assert it | TO DO |
| 6 | Acceptance reference numbers kept in the repo: WER/MCD for Piper, so later engines compare to the same yardstick | DONE for 10 sentences (docs/evidence/voice-ablation), extend |
| 7 | Operator approval of the removal itself (this entry records the CONDITIONAL approval; the final removal commit is separate and gated) | CONDITIONAL |

## 4. Order
(a) paired set + measurements (1,2,4); (b) alignment (Whisper word timestamps + CMUdict phones) → per-phone statistics for Piper AND real speech (3, S5 data); (c) rule-engine stages S1–S4 re-run on the paired set with the gate; (d) learned articulation tables (S5) trained on the corpora, gated; (e) default chosen by minimum baseline error subject to intelligibility, acceptance record written per profile; (f) remove Piper/espeak/festival after the checklist and the gate pass; (g) baseline per language and profile feeds profile choice and the reply voice.
