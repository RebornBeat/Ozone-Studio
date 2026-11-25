# Retrain EVERYTHING on real data, wired to the validated measurements — and a bias audit of everything around it (2026-11-25; operator, repeatedly: "all should be retrained on real data, all new findings wired in, ensure no bias — not just voice: the graph data, the Lexicon, phones, transitions, review all")

## A. Audit results (read-only, `tools/voicebox-presentation/bias_audit.py`, run 2026-11-25; JSON in `~/ozone-data/voicebox/bias_audit_2026-11-25.json`)
| area | finding (counts) | verdict |
|---|---|---|
| composition | five LibriSpeech manifests, 397 speakers, 39,665 recordings; sex balanced per corpus (e.g. train-clean-100: 125 F / 126 M speakers; per-speaker recordings min 26 / median 114 / max 166; Gini 0.07–0.17) | OK on sex/speaker balance; **domain bias: read audiobook speech only, General-American, adults** |
| held-out gate used so far | **3 speakers (2 M, 1 F), 93 aligned recordings** | **BIASED / NOISY** — every table verdict so far (45.8 / 79.6 / 55.3 / 54.2 %) came from this. Replace by whole test corpora (test-clean 40 spk + test-other 33 spk = 5,559 recordings, speaker-disjoint, both conditions) with per-sex and per-speaker reporting and bootstrap intervals |
| baseline behind the voice's rate / pitch-range / pause draws | measured from **≤ 3 windows of 12 s per recording**, **39 speakers, 72 windows**, **male + female pooled**, formants from the unvalidated 16 kHz estimator | **BIASED + CAPPED** — rebuild from every window of every training recording, per sex and per speaker class |
| formant measurement | 16 kHz order-12 LPC (speech_study, corpus_baseline) fails ground truth (F1 error 184 %); `Measure` at 10 kHz validated (F1 3.6 / F2 1.1 / F3 0.7 %) | `speech_study` moved to the validated path (acoustics-4, edited); every old F1–F3 baseline number is VOID until re-measured |
| Lexicon (English) | 126,052 entries, source = CMUdict only (General American); learned overlay empty; 980 unknown words captured; **alternate pronunciations are DROPPED at import** (`word(2)` skipped; WikiPron: first kept) and the front-end/aligner use the first only | **BIASED**: real speech uses variants (the → DH AH / DH IY, reductions, flaps); forced alignment to one variant forces errors into the phone statistics. Fix: keep alternates (Z6), align over variants (Z7) |
| Lexicon gap | 710 words / 916 tokens in dev-clean (693 utterances excluded); names/rare words; more arriving as new corpora resolve | real data only; names are systematically excluded ⇒ the model under-represents name-bearing utterances: capture as a known coverage bias, close with real pronunciations |
| phones | 39 ARPAbet phones, all ≥ 30 tokens in the aligned dev-clean graph; ZH has < 30 in one sex | OK after train-clean-100; **no allophones** (flap, glottal stop, syllabic consonants, nasal flap): ARPAbet is a broad inventory — context-clustered models (SPSS trees) learn allophony from data |
| transitions | 160 vowel × neighbour-place cells: 109 with ≥ 30 tokens in BOTH sexes, 4 single-sex, 37 thin | thin cells vanish with 14× the data; keep the rule "cell absent if under threshold per class" |
| training-container contamination | the 93 held-out recordings sit inside the aligned containers (containers hold everything) | not a leak while every fitter honours `OZONE_EXCLUDE_SPEAKERS` (now mandatory in `run_fit_all.sh`); audit flags it each run |
| evaluation ruler | one ASR (Whisper base.en, English-only, American-accent-favouring); only that model is on disk | add a second, different ASR model as a cross-check (download via the listing/verify path), accept only when both agree |
| fitted rules so far | durations fitted on 2,010 dev-clean utterances (40 speakers) with 10 ms quantisation | refit on all aligned data at 5 ms with ratios per sex/class |

## B. Bias register → fix (all captured; edits marked ✔ are made in this pass)
| id | bias | fix |
|---|---|---|
| Z1 | baselines capped (3 windows) + pooled sexes + biased formants | ✔ `remeasure_baselines.py`: every window of every training recording (no cap), per speaker → per sex / corpus / overall distributions, validated formants, partitions written for `baseline_apply` |
| Z2 | one pooled profile (`ozone-default`, F0 130 Hz hand value) | ✔ `make_class_profiles.py`: per-class profiles from MEASURED medians (F0, rate, pause, tilt) written as custom profiles + per-class baseline files; the engine selects by profile/speaker class |
| Z3 | 3-speaker held-out gate | ✔ `heldout_split.py --all-speakers-of <test-clean,test-other containers>`; `run_fit_all.sh` uses them; gate reports per sex / per speaker |
| Z4 | single-number WER with no uncertainty | ✔ `stage_wer.py` records speaker + sex per sentence, per-sex WER and a 1,000-resample bootstrap 95 % interval over utterances; `gate_group.py` accepts only if the whole interval of the difference is below zero by at least the minimum gain |
| Z5 | one ASR ruler | CAPTURED: second ASR model (verified download) + `--asr` selection; accept only if both improve |
| Z6 | Lexicon alternates dropped | ✔ `lexicon.rs` keeps alternates (`alternates.tsv`, `variants()`), `/lexicon/resolve` returns `variants`; re-import needed (CLI) |
| Z7 | aligner forced to the first pronunciation | CAPTURED + edit next: word-level pronunciation networks (per word choose the variant with the best likelihood during Viterbi); chosen variant recorded per token on the graph (also feeds Lexicon timing and reductions) |
| Z8 | channel / speaker effects (LibriVox microphones) | CMN in the aligner; per-speaker median removal in baselines; record the effect per recording (level, noise floor, bandwidth) as Recording properties (Measure) — CAPTURED |
| Z9 | domain: read speech, General American, adults | CAPTURED acquisitions: VCTK (accents), Common Voice (many speakers/accents/ages — verify listing + licence), FLEURS; children/elderly/conversational/emotional data later; every model's card states this limit |
| Z10 | silent pooling anywhere | rule: every fit script has `--class` and reports per-class counts; a table is installed only when each class passes its own gate |
| Z11 | provenance | every table/model records: data containers, excluded speakers, measure spec (`acoustics-4`), validation record id, code version, date |
| Z12 | `baseline_apply` partitions | ✔ `by_language_sex` / `by_corpus` / `by_class` accepted (edit in ears-mcp) |

## C. RETRAIN MATRIX — every learned/measured artifact, its real-data source, and how it is rebuilt (nothing hand-set survives without a flag)
| artifact | today | retrain from | command / script | gate |
|---|---|---|---|---|
| baselines (rate, F0 range, pause share, tilt; formants after fix) | capped, pooled, biased | all training recordings, all windows | `remeasure_baselines.py` → `baseline_apply` per class | distributions vs published ranges (`sanity_check_measures.py`) |
| class profiles | 1 hand profile | measured class medians | `make_class_profiles.py` | profile descriptors vs class baseline |
| duration rules (ratios) | 2,010 utt, 10 ms | all aligned data, 5 ms, per class | `fit_duration_rules.py --class` | held-out WER interval |
| pause model, rate/range draws | hazard written, unfit | all aligned word gaps per class | `fit_variation.py` | held-out WER interval + distance to human |
| transitions, consonants, F0 model | not fitted | all aligned tokens per class (validated formants) | `fit_trajectories.py`, `fit_consonants.py`, `fit_source.py` | per-group gate |
| reductions | not fitted | function vs content words (Lexicon class) | `fit_reductions.py` | per-group gate |
| phone formant targets (steady) | rejected tables | superseded by trajectories / SPSS | — | — |
| SPSS models (vocoder + trees) | edited, built, vocoder gate passed | ALL aligned graph tokens (train-clean-100 + dev-other + dev-clean), per speaker class | `spss Train` | vocoder round trip → held-out WER vs formant engine |
| aligner models | flat-start on dev-clean | all corpora, streaming, hop 5/10 ms, refine, pronunciation variants | `mas_align_run.py human graph:… ` | self-test gate (19.0 ms / 92.6 %) per setting |
| Lexicon timing graph, PhoneProfile graphs | extractors written | aligned graphs + fits | `graph_build` modality `lexicon_timing` / `phone_profile` | graph present/absent, counts |
| per-language Lexicons beyond English | dictionary only | learned/heard words with real recordings | `/lexicon/learn` path after LID | — |
| non-speech baselines (species, environments, instruments) | partial | all harvested clips, validated band analysis, per class | `sound_baseline` / `remeasure_baselines.py --nonspeech` | per-class sanity ranges |

## D. Wiring rule (applies to every new finding)
A finding changes code in exactly one place: the measurement (validated against ground truth), the fit script (per class, thresholded, provenance), the gate (held-out interval), the engine loader (optional section, ablation flag), and the graph record. No finding is applied by editing a constant. Nothing is applied until its group passes the interval gate. A measurement defect is reported only after ruling out the test's own artefacts (lesson: the "F1 bias" was a flat-source artefact).
