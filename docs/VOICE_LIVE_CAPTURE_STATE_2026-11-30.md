# Voice Box: live capture state (2026-11-30)

Measured from the data on disk and the code, not from memory.

## Microphone
**OFF, and not used.**
- Self-hearing (`src/consciousness/voice_loop.rs`) writes the voice pipeline's own rendered audio bytes (`audio_base64`) to `zsei_data/voice/self_heard/<ts>.wav` and classifies THAT file (audio Identify → ears).
- No recording process is running, and PulseAudio shows no source outputs.
- The background sound is the voice playing through the speakers (`Playing WAVE …` in the host log).

## What every utterance captures (live)
| record | where | state |
|---|---|---|
| spoken row (outcome, source, emotion, scopes, profile, new_profile, adjustments, reason, played_locally, self-heard labels, utterance + response containers) | `zsei_data/voice/spoken.jsonl` | 67 rows, 2026-11-17 → 11-30. 13 spoken, 54 superseded (a newer response replaced it before speaking; the row is kept). Today: 21 rows, 3 spoken |
| utterance container (voiced profile + emotion, content first 400 chars, keywords) | ZSEI, `record_utterance` | 13 (= every spoken row) |
| self-heard render (the rendered WAV) | `zsei_data/voice/self_heard/` | 8 files on disk (7 + today's newest) |
| self-hearing SoundEvent / SoundClass entities (source `self-hearing`) | ZSEI via `ears::record_identification` | labels on 6 + today's spoken rows |
| voice choice + strength-N validation votes | agent requests / decision capture | served by claude-code (see L14: the chooser and the 5 validators are the same agent) |

## Gaps found today
1. **CAP, now REMOVED in code:** self-heard renders were capped at the 50 newest and older ones were DELETED. This conflicts with "never cap training data" / capture all Voice Box output for live training.
   - The removal compiled (host check). It takes effect with the next host build.
   - No file has been deleted yet, because only 8 renders exist (< 50).
2. **Rows without a render:** the first 6 spoken rows (2026-11-17, before self-hearing was built that evening) have no WAV, which is expected.
   - One row (2026-11-24 00:27 UTC) has self-heard labels but NO file on disk, and its row gives no reason. That is a silent gap to investigate (was it written by another host run / data dir?).
3. **Silent-empty case:** when `audio_base64` is missing from a render, `self_heard` stays empty with no note (no `self_heard_note`).
   - Not observed in today's rows, but the code path records nothing. To fix: write the reason.
4. **The renders do not reach the Voice Box TRAINING corpus:** the voicebox training data (`~/ozone-data/voicebox`: align 2,093 files, stages 1,010, manifests, paired 320, synth_check, tables, 432 MB) was last written 2026-11-25.
   - The live renders + their self-hearing labels go to `zsei_data/voice` and the graph only.
   - **No code path feeds them to the voicebox fits.** Not verified either way beyond the dates. OPEN: decide whether live renders join the training/evaluation sets (they are the engine's own output, so they are evaluation material, not ground truth).
5. **Voice Box training runs are NOT running live:** the last fit / align / sanity pass was 2026-11-25 (VOICE_Y1_Y16 ledger §9 NEXT):
   - lexicon resolve for the new corpora (~33 k words);
   - align dev-other + train-clean-100 + dev-clean;
   - re-fit with validated formants;
   - sanity_check_measures on every corpus;
   - run_fit_all.

   None has run since. This is the recorded next run order, not live training.

## Status of decisions that bear on this
- Voice Box decisions 2026-11-19: deepen the from-scratch engine; remove the robotic fallback + Piper LATER, after a Piper reference set is captured.
- Living-baseline default voice (11-23): docs-only.
- No letter-to-sound in training; never cap training data; Whisper optional; mic consent-gated (OFF).

## Update 2026-11-30 23:10 UTC
- **Renders on disk:** 13 now (today's renders added; none deleted).
- **The 2026-11-24 00:27 UTC spoken row** (`at` 1795480022, self_heard ["Speech"]):
  - its render is on NO path on this disk (`find / -xdev -name "17954*.wav"` returns only the two 11-23 files);
  - the cap cannot explain it (fewer than 50 files existed).
  - **UNEXPLAINED, evidence recorded, no cause assumed.** Possible: another data dir / host run, a cleanup by another agent, a restore. To check: the shared-context notes and ZCode handoffs around 11-24.
- **Built in code tonight** (register N3 / N6, built in the restart window): the cap removed; the silent-empty note; voice votes from a model other than the chooser.

## Update 2026-12-01 (after the N1–N10 host build; three short host runs, d / expA / w1, each stopped by memory, then a PC restart)
Measured from `zsei_data/voice/spoken.jsonl`, `zsei_data/voice/self_heard/` and the host logs `target/build_logs/host_run_{2026-11-30d,expA,w1}.log`.
- **Spoken since the build: NONE.** Two new rows (00:11:37 and 00:23:33 UTC), both `superseded` ("a newer consciousness response arrived before the minimum gap elapsed"). No render, no self-hearing, no utterance container. That is expected for superseded rows.
- **N3 (cap removed; silent-empty note):**
  - not exercised live: no render happened;
  - the 13 renders on disk are all kept (none deleted).
- **N6 (votes from a model other than the chooser):**
  - the exclusion RAN: one choice (ozone-default, chosen by claude-code) went to validation, and the host logged "the chosen voice was not confirmed attempt=0" at 00:03:28 UTC;
  - **but the votes in that window mostly FAILED:** 20 `strength_n_vote` attempts logged "attempt failed … model=primary-unknown" (00:00–00:03 UTC), while OpenRouter had no key (vault incident S1) and only one BitNet generation completed (00:03:28.39, 0.14 s before the not-confirmed line);
  - **so "not confirmed" here is NOT shown to be an independent model's "no":** a failed vote and a "no" both leave the choice unconfirmed;
  - **CORRECTION:** my I-Loop reflection answer (ar-ab4d32e9c6f754db) said the choice was "put to an independent model (BitNet) and was not confirmed". That is unsupported and is recorded here as wrong;
  - the second choice I made (ozone-calm, ar-46c0d41bc0a99d4e) has no recorded outcome: the host was stopped for memory at ~00:12.
- **NEW GAP (code, to fix):** the voice validation does not record WHY a choice was not confirmed (votes said no / votes failed / no voter).
  - Per "no silent fallback" and "failure pauses + resumes", a failed vote should pause + retry, not count as unconfirmed.
  - Next: read `voice_loop::run_once` + the strength-N vote result handling, and record vote outcomes per attempt.
- **Still open (unchanged):** P1–P11 (register), live renders not feeding the voicebox training corpus (gap 4), voicebox training runs not live (gap 5), the unexplained 2026-11-24 row.
- **Mic:** still OFF; nothing records.

## Update 2026-12-01 13:45 UTC
- **Root cause of the silence (S10 → S11):** the voter BitNet answered YES, but pipeline 9 prompted it outside its chat format. So it never ended its turn: ~2k tokens / 4–6 min per vote, the YES buried in prose, parsed as "no answer".
- **Fixed on both optional routes** (template + end-of-turn stop + marker trim); a vote is ~10 s.
- **Spoken since:** 12:25:25 (ozone-calm), 13:04:43 (ozone-default), ~13:17 (self-heard render 1796131025.wav); all played locally, self-heard Speech.
- **T6:** confirmation votes are captured (`voice_profile_confirm`) from the next host build.
- **T9 (decided):** live self-heard renders join the Voice Box EVALUATION set as "engine output", never as fitting ground truth.
- **T10 (decided):** live training stays OFF until T1 / T4 are built and the P2 run order has run.
- **Mic:** still OFF.
