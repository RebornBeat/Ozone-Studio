# Why the Ozone voice is not understandable, how it was measured, and the path to an understandable voice — captured 2026-11-23 (diagnosis + plan; the Voice Box stays docs-only until the operator says go)

## 1. The finding (objective, not a feeling)
The earlier work looked at PROSODY (pitch range, tilt). The real problem is SEGMENTAL: speech recognition cannot understand the engine at all.
Intelligibility ruler = Whisper (whisper.cpp, ggml-base.en, via pywhispercpp) word error rate on the ten Harvard sentences of the Nov 19 reference set (tools/ears-mcp/intelligibility_wer.py; ASR runs locally):
| voice | WER | example (reference: "The birch canoe slid on the smooth planks.") |
|---|---|---|
| Real speakers, LibriSpeech (10 speakers, full utterances) | 3.3 % | — |
| Piper neural (plug-in, to be removed later) | 3.8 % | "The birch canoes slid on the smooth planks." |
| Ozone default | 106 % | "the expand oscillator's smooth lens." |
| Ozone calm / bright / flat / whisper | 104 / 101 / 100 / 91 % | "They expand oscillate on smooth lens." / "and also in smooth lengths." / "lift and oscillate on smooth legs." / "They'll stand us lit on smooth lamps." |
| narration-informed / baseline male / baseline female / slow-clear (rate 0.6) | 103 / 95 / 115 / 100 % | "lift and oscillate on smooth lens." … |
Every Ozone profile is ~100 % wrong (a WER above 100 % means insertions as well). So pitch range, tilt, rate and tract length are NOT what makes it unintelligible — the earlier tuning of intonation/brightness was beside the point for usability, and "default = baseline" cannot rescue a voice whose consonants and vowels are not recognised. Words with stops/affricates and final clusters are the most mangled ("birch canoe slid" → "expand oscillator's", "planks" → "lens/legs/lamps"); "smooth" often survives (nasal + fricative + vowel).

## 2. Where it comes from (measured against Piper/real + read in assets/pipelines/general/voice/avb.rs)
Same ruler (reference_measures.json, 10 sentences): engine vs Piper — F1 median 683 vs 477 Hz; F2 1682 vs 1715; **F3 2416 Hz with an interquartile spread of 82 Hz vs 3015 Hz with 1,183 Hz** (the engine's third formant is effectively a constant; real speech moves it with every consonant and vowel); tilt −13.5 vs −8.6 dB/oct; pitch range 3.5 vs 10.9 st. In the code:
1. **Static, single-point targets per phoneme** with a fixed 18 ms blend (a 0.5→1.0 linear crossfade) — no consonant–vowel formant TRANSITIONS and no place-of-articulation loci. Stops are closure + burst with a fixed formant triple [500, 1500, 2500] whatever the neighbouring vowel; the F2/F3 transition into the vowel is how real listeners tell b/d/g and p/t/k apart.
2. **No voice-onset-time (VOT)/aspiration**: voiceless stops are 45 ms silence + a short burst, voiced stops the same with a murmur — p/b, t/d, k/g differ almost only in a murmur level.
3. **Only three resonators (F1–F3), fixed bandwidths, no F4/F5, no nasal anti-resonances**: nasals M/N/NG are voiced consonants with three formants and no zero; fricative noise is one resonator at one centre (S 5.5 kHz, SH 3.2 kHz, F 1.3 kHz …) so f/th/s/sh/h are barely separable; the steep −13 dB/oct tilt comes from the missing higher poles and a single one-pole source filter.
4. **Constant per-phone amplitude and duration** (vowels 95–140 ms, consonants 60–100 ms, scaled only by `rate`): no intrinsic vowel intensities, no consonant–vowel intensity ratios, no stress-timed durations, no phrase-final lengthening, no closure durations by place.
5. **Source:** a raised-cosine glottal pulse with a fixed open phase 0.55, no aspiration phase-locked to the pulse, no per-voice source shape.
(The front-end — CMUdict pronunciations, stress — is NOT the suspect: the same phone strings give a correct "smooth" and the right syllable counts; the acoustic realisation is.)

## 3. Path to an understandable voice from here (each stage gated by the WER ruler; replace a table only if WER improves; keep failures reported)
S0 **Ruler:** WER (done, installed `pywhispercpp` 1.5.1 user-level in tools-venv — an unpinned install, record in the install log) + minimal-pair syllables (ba/da/ga, pa/ta/ka, sa/sha/fa/tha) to see which contrasts fail; target stages: <60 %, <30 %, <15 %.
S1 **Stops:** VOT + aspiration noise for voiceless stops, closure/burst intensity by place, place loci and F2/F3 transitions into the following vowel (locus equations), burst spectra by place.
S2 **Resonators and fricatives:** F4/F5, bandwidth by phone, nasal pole–zero pair for M/N/NG and nasalised vowels, wide-band fricative noise shaped per place (f/th flat and weak, s/sh strong and high), affricates.
S3 **Amplitude and duration:** intrinsic vowel/consonant amplitudes, Klatt-style duration rules (stress, position, voicing of the following consonant, phrase-final lengthening), closure durations.
S4 **Dynamics:** vowel undershoot/reduction, coarticulation windows by place and manner instead of a fixed 18 ms.
S5 **From data, not by hand (the baseline idea applied to articulation):** with the corpora already being captured (LibriSpeech has transcripts; Whisper word timestamps + CMUdict phones give a rough alignment) measure per-phone formant targets, durations, VOT and intensity DISTRIBUTIONS per profile (male/female) and per language, and fit the tables from them; Piper and real recordings are the analysis-by-synthesis teachers (compare formant tracks and VOT through the same ruler); only then is a "default = baseline" voice meaningful.
S6 **Other languages:** the same stages need each language's phoneme inventory/tones — blocked on the per-language Lexicon.
Interim for usability: Piper (WER 3.8 %) stays available as the plug-in until the engine passes the gate; removal remains a LATER step needing the operator's approval (recorded decision 2026-11-19).
Next on "go": a scratch-copy ablation (outside the repo) that applies S1/S2/S3 one at a time and reports WER per change, so the order of work is chosen from measurements.

## 4. Ablation result (2026-11-23, scratch copy of the engine outside the repo; the repo's avb.rs is UNCHANGED; patch + scripts + numbers in docs/evidence/voice-ablation/)
Toggles added to a scratch avb.rs: `vot` (aspiration after p/t/k, stronger bursts), `locus` (place-dependent burst/closure formants + a 45 ms transition into the following vowel), `poles` (F4 3.3 kHz and F5 4.5 kHz resonators), `nasal` (notch for M/N/NG), `fric` (re-tuned fricative centres/levels); `all` = everything. Two rulers: Whisper WER on the ten sentences (cliff-like) and a mel-cepstral distortion to the Piper renders after DTW (smooth; absolute scale arbitrary here, only differences matter).
| variant | WER | distance to Piper |
|---|---|---|
| none (current engine) | 106 % | 258.8 |
| vot | 101 % | 257.2 |
| locus | 104 % | 256.0 |
| vot + locus | 108 % | 255.2 |
| poles (F4/F5) | 103 % | **237.6** (largest single gain) |
| nasal | 103 % | 258.4 |
| fric | 101 % | 259.2 |
| vot + locus + fric | 106 % | 254.0 |
| all | **94 %** | 232.6 |
| all + brightness 1.0 | 101 % | 226.3 (−12.6 % vs none) |
| all + brightness 1.0 + intonation 1.6 | 97 % | 225.2 |
Reading: every single fix moves the transcripts toward the right words ("planks" → "clamps"/"plants", "slid" → "slits") but none crosses the intelligibility gate; the missing high-frequency poles are the largest single spectral gap; stop transitions, aspiration, nasals and fricative retuning each matter little ALONE. So the engine's unintelligibility is not one or two missing rules: it is the whole segmental model (hand-set single-point targets, no learned trajectories, durations and amplitudes). Honest limits: Whisper base.en often hallucinates on synthetic audio ("(speaking in foreign language)", song lyrics) so WER is a blunt ruler; the distance metric is relative; ten sentences, one voice.
Decision input for the operator: (A) keep deepening the rule-based engine — cheap steps above give ~12 % spectral improvement but no intelligibility; the real route is S5 (articulation tables learned from aligned real speech) and may still not reach unit-quality; (B) a data-driven formant-trajectory/unit method trained natively on the captured corpora (alignment from Whisper word times + CMUdict phones) — more work, but the corpora are being captured anyway; (C) keep Piper as the usable voice meanwhile and use it as the analysis-by-synthesis teacher; the earlier ruling (remove Piper only after a reference set exists and the operator approves) stands.

## 5. CORRECTION (2026-11-24) — the diagnosis above was CONFOUNDED: every engine render used the LETTER-TO-SOUND FALLBACK, not the Lexicon
A bare CLI call to the voice binary has no host token, so `fetch_lexicon` failed ("Lexicon unavailable … letter-to-sound fallback used") and the engine spoke guessed pronunciations. All numbers in §1–§4 for the ENGINE (WER ~100 %, the ablation table, the paired-set engine row, the profile WER table) therefore measured "acoustic model + wrong phonemes", not the acoustic model alone. Fix: the offline `OZONE_VOICE_LEXICON_DIR` option used to RE-RUN the measurements was REMOVED again the same day (operator: the Lexicon lives in Ozone-Studio and the graph; no side doors) — evaluations now render through Ozone with the ears-mcp tool `voice_render` (host token, batch, FAILS if any render used a fallback). The re-run on the same ten sentences gave:
| engine variant (with the real Lexicon) | WER | distance to Piper |
|---|---|---|
| all stages (vot/locus/poles/nasal/fric) | **52.6 %** | 209.5 |
| no stages (original acoustics) | 66.7 % | 240.4 |
| all stages + learned tables from the crude alignment | 102.6 % | 226.9 |
(before: ~100 % / 94 % with the fallback). So: (1) pronunciation was the dominant cause of the unintelligibility; (2) the acoustic stages DO matter once the phonemes are right (WER 66.7 → 52.6, distance −13 %); (3) tables fitted from the crude proportional alignment HURT (their measurements are contaminated by misaligned segments) and are correctly rejected by the gate — a real aligner is required before S5; (4) the next steps are the same stages measured WITH the Lexicon, and every engine number in the paired set re-measured (repair run). Lesson recorded: a render path that silently falls back must say so loudly in any evaluation harness (assert `error` is empty).
