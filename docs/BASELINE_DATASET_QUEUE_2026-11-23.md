# Baseline from ALL data — queue, method, status (operator 2026-11-23: "read, understand and capture all datasets so we can identify a true and accurate baseline across all; all data analysed, graphed and captured; no omission; presentation after everything is fully captured")

## Why the earlier "baseline-informed voice" was NOT a baseline
It was a hand-tuned profile (intonation 2.0, brightness 0.2) chosen against two English recordings and an 11-clip seed. The numbers in the first presentation (default 4 st, informed 9 st, real ~13 st) came from the RAW F0 tracker, which jumps by octaves; a baseline must come from many speakers, corrected, with counts. Method below.

## Correction recorded (same ruler, continuity filter added in tools/ears-mcp/corpus_baseline.py)
| | raw pitch range p10–p90 | corrected | tilt dB/oct | F0 median |
|---|---|---|---|---|
| Engine default (this sentence) | 3.94 | 3.85 | −12.0 | 126 |
| Engine, narration profile | 8.85 | 7.84 | −11.2 | 122 |
| Real English B / A (Nov 19 recordings) | 16.4 / 13.7 | 10.1 / 12.1 | −6.4 / −10.3 | 112 / 239 |
| 11-voice seed, median across voices | 12.7 | 10.1 | −8.1 | 125.6 |
The filter (a frame >5 st from its running median is tried an octave up/down, else dropped; shares stored per window) cut German 24.7→10.3 and Arabic 30.9→13.8; Chinese stays 25.8 (tone language and/or noisy clip — flagged, not trusted). So the honest seed: pitch range ~10 st (not ~13), the default is ~4, and "real speech about thirteen" was the raw-tracker figure.

## Method (built and tested on the 11 seed clips; run on the full sets below)
1. Resolve each corpus from its OWN listing, never guessed URLs; `curl -f`; verify size + checksum/SHA-1 + magic bytes; quarantine; `download_check`; manifest entry (REAL_DATA_MANIFEST).
2. `corpus_baseline.py measure`: windows of 12 s (≤3 per file) → validated speech ruler + continuity-corrected F0; tilt, rate, pauses, F1–F3.
3. `corpus_baseline.py aggregate`: per SPEAKER first (median over windows), then distributions across speakers (median, p10, p25, p75, p90, min, max, counts) per language / corpus / overall; SVG graphs (dot strips per language with the engine default marked).
4. Record to the graph (baseline container + figures) and into the presentation; every number says what it was measured from and how many speakers.

## Datasets — status (nothing omitted; sizes matter: 29 GB free disk)
| Dataset | What it gives | Status |
|---|---|---|
| Commons spoken articles, 18 languages × ≤30 files, ≤3 per uploader | many speakers per language (uploader hash as speaker proxy) | HARVESTING now (tools/voicebox-presentation/run_harvest.sh, paced; log ~/ozone-data/quarantine/commons/harvest.log) |
| LibriSpeech dev-clean (OpenSLR SLR12, CC BY 4.0, 337 MB, 40 speakers) | English read speech, speaker ids, sex balance | DOWNLOADING (mirror openslr.elda.org, resolved from the SLR12 page) |
| LibriSpeech test-clean (346 MB, 40 more speakers) / train-clean-100 (6.3 GB, 251 speakers) | more English speakers | QUEUED (train-clean-100 needs operator OK for size) |
| VCTK (110 speakers, ~11–15 GB single archive) | accents, mic-controlled | NEEDS OPERATOR OK (size) + licence check (CC BY 4.0 vs ODC-BY) |
| FLEURS (102 languages, CC BY 4.0) | many languages × many speakers, parallel sentences | QUEUED: resolve per-language shards from the dataset listing; sample |
| VoxLingua107 (107 languages, 6,628 h, CC BY 4.0) | language ID training + baseline for rare languages | QUEUED: sample per language; copyright stays with YouTube owners |
| Common Voice / Multilingual LibriSpeech / VoxPopuli (NC?) | more speakers/languages | LICENCE LOOKUP first |
| NSynth (1,006 instruments, CC BY 4.0; valid/test tars ~1 GB each) | instrument timbre baseline | QUEUED: valid split first |
| Animals: OpenWhistle (dolphin), giant otter, AnimalCLAP (CC subset), alp-data, Xeno-canto per recording | mammal baselines | QUEUED: resolve listings, check each licence |
| Environment: FSD50K (per-clip CC), ESC-50 (CC BY-NC 3.0, flag), UrbanSound8K (licence?) | environment baselines | QUEUED |
| Music: MedleyDB/MUSDB18/FMA/GiantSteps/MAESTRO (licences differ) | music baseline + key/tempo truth | QUEUED after licence reading |
| Our own recordings (Nov 17–19 self-heard utterances, engine renders) | engine measured the same way | DONE for 3 renders; the rest later |
| Live microphone | live baseline updates | NOT USED (background noise was on; consent gate not built) |

## After the runs
Aggregate → graphs → record to graph → corrected presentation (all voices, per-language baselines, the real gap) → the default profile is derived from the baseline (not tuned by hand) → compare it back through the ruler (render → hear → compare).

## RESULT 1 (2026-11-23): LibriSpeech dev-clean — first real multi-speaker baseline (English, read speech)
40 speakers (20 F / 20 M), 3 files each (104 windows of ≤12 s), continuity-corrected ruler (octave fixed 1.9 %, dropped 6.0 % of voiced frames). Download: OpenSLR mirror resolved from the SLR12 page, 337,926,286 bytes, sha256 76f87d09…8ab3, `download_check` pass (archive listing safe; published md5 comparison NOT performed), extracted into a fresh dir, exec bits stripped; speaker sex from the corpus's SPEAKERS.TXT (no names kept).
| group | speakers | F0 median Hz | pitch range st (p10–p90) | tilt dB/oct | rate syll/s |
|---|---|---|---|---|---|
| all | 40 | 172 (p10 105 – p90 220) | 8.9 (5.9 – 15.8) | −7.75 (−10.2 – −5.7) | 4.2 |
| female | 20 | 204 | 7.6 | −6.9 | 4.2 |
| male | 20 | 132 | 10.8 | −8.5 | 4.2 |
Reading: the engine default (F0 126, range 3.85, tilt −12.0) matches the MALE centre pitch but its range is a third of real read speech, and its tilt is 3.5–5 dB/oct too steep; the narration profile (corrected range 7.84) is near the all-speaker range but its tilt (−11.2) is not. "Real speech ≈ 13 st" (two raw-tracker clips) was too high; the multi-speaker figure is ~9 st. Data and charts: tools/voicebox-presentation/data/ (librispeech_dev_clean_baseline.json + SVG dot strips). Per-sex F0 is the first PROFILE partition (human male / human female baseline).
The engine can only speak English today (English lexicon, English letter-to-sound), so "hear the baseline per language" = hear the real recordings per language (done, v2) plus English renders at the measured profile centres (male 132 Hz / range ≈10.8 → intonation capped at 2.0; female 204 Hz / range 7.6 → intonation 1.93, tract 1.15). A voice per language needs that language's Lexicon + phoneme inventory first.
