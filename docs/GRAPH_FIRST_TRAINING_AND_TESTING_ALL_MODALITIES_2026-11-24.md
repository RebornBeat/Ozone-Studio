# Graph-first training and testing — how it works across every modality (2026-11-24)

Operator doctrine (this session): work on the GRAPHED data, uncapped, nothing omitted; own from-scratch handling of every signal; all prior training redone on the full graph once captured; real data only (no engine-made substitutes); everything recorded with relationships so the next pass can fan out from it.

## 1. The loop (identical for every modality)
1. **Acquire** real data (download → quarantine → `download_check`, licence line verified, no guessed URLs). Raw files are never copied into the graph: a node holds a FileReference (`audio_path`) and measured values.
2. **Graph first.** A graph-mcp extractor turns the corpus into nodes + typed relationships BEFORE any training reads it. A corpus larger than the recorder's per-graph limit is recorded as SHARDS (whole speakers / whole subjects per shard, same Corpus name so shards relate) — never refused, never sampled (doctrine: chunk, never refuse by size). Speech: `tools/graph-mcp/extractors/speech_corpus.py` (Corpus › Speaker › Recording › Word › Phone; edges Contains / Precedes / OccursDuring). Containers recorded 2026-11-24: 51847–51849 (all 2,703 dev-clean recordings, 40 speakers, 54,402 words), 51852–51859 (2,010 aligned recordings with 125,305 phone tokens).
3. **Measure natively.** The modality engine (shared/acoustics.rs for audio/sound; the engine of each other modality) decodes any format and measures; Python tools are parity references only. Own aligner (`shared/align.rs`, audio `Align` action, driver `tools/voicebox-presentation/mas_align_run.py`) produces boundaries.
4. **Write results back as graph relationships** (alignment phones, pauses, per-phone durations, baselines, detections) so later passes read from the graph (`mas_align_run.py human graph:<id,…>`, `fit_duration_rules.py <cache> <out> <ids…>`) and the span-out/fan-out machinery (docs/SPAN_OUT_AND_RESUME_2026-11-02.md, PER_MODALITY_FANOUT_GUIDE_2026-11-03.md) can reach every recording, phone and baseline from any seed. This closes the earlier capture gap "audio graphs have ZERO edges".
5. **Fit** rules/models from graph rows (per language after LID; per species/class from measured baselines), **gate** (WER + distance-to-baseline + aligner self-test; a candidate replaces the incumbent only if it wins on held-out data; a declared held-out split is never a cap), **record** every run (spec version, counts, date; no number without a measurement).
6. **Test** against real held-out data and through the real path (host token, Lexicon, no silent fallback; a render that used a fallback fails the run).

## 2. Ground rules that came out of this session (all captured as memory + docs)
- **No caps / no subsampling** (memory: never-cap-training-data). A 6-per-speaker cap and a 300 limit were found and removed; the aligner now takes the whole corpus on stdin (argv limit was another hidden cap); graph-mcp shards instead of refusing; the 104-window baseline seed is to be re-measured on every window.
- **No engine-made data in training** (memory: no-letter-to-sound-in-training). Utterances with words lacking a real Lexicon entry are left out and recorded as a gap; the Lexicon natively captures every unknown word ("not in the lexicon", `zsei_data/lexicon/<lang>/captures.jsonl`) and they resolve when real data arrives. DTW-derived learned tables (engine timing leaked in) are superseded; Piper/engine renders are references/tests only; `self_heard` is excluded.
- **No stage dropped on an unfitted ablation.** dur/pause/range/vary/tone/nasal stay ON; ablations guide fitting. Sampled variation (the human spread) costs WER by design while it is unfitted; the goal is more human sound, so it is fitted, not removed.
- **Statics vs call sites** registered: CALL_SITE_EXPANSION_REVIEW rows 26–32, STATIC_LOGIC_REGISTRY 2026-11-24 entry.
- Review gate: each tool call through `/mcp/call` waits for the agent's jurisdiction decision (ozone_agent_report). Orphaned requests from cancelled jobs are answered Block.

## 3. Findings to date (voice; real LibriSpeech dev-clean, 2,010 aligned utterances, 125,305 phone tokens)
| finding | value |
|---|---|
| aligner self-test (engine renders, exact boundaries) | v1 25.7 ms mean / 82.1 % ≤50 ms → with 30 ms minimum duration (3 tied sub-states) **19.0 ms / 92.6 %**; likelihood non-decreasing |
| human alignment | all 2,703 attempted; 2,010 aligned (real Lexicon words only), 693 excluded (710 words, mostly names) = named gap; 0 skipped |
| pauses in read speech | 10.6 % of word gaps ≥100 ms; length p10/p50/p90 110/290/610 ms; pause share ≈10.5 % |
| fitted duration ratios (median ratio to the phone's own median) | phrase-final vowel **1.6** (n 1,300), phrase-final coda **1.5**, word-final vowel (not phrase-final) 0.8, unstressed vowel 0.9, stressed ≈1.0, before voiced/voiceless obstruent ≈1.0/1.1, cluster and word-initial consonant ≈1.0. Initial constants (stress 1.15/0.75, voicing 1.20/0.92) were wrong in size/direction; phrase-final guess 1.40/1.15 too small. 10 ms frames and the 30 ms floor quantise medians — use finer resolution/means next |
| WER (Whisper base.en, 61 sentences, 918 words) | base 52.6 % · rules on 49.5 % · dur off 48.3 % · human baseline active 55.8 % (vary off 49.5, pause off 51.0, range off 52.9) · **fitted durations + baseline 53.6 %** · **fitted + variation off 48.0 %** (best so far: the fitted durations alone are worth −1.5 points vs 49.5 %; −4.6 vs the 52.6 % base) |
| reading | the gap to 10–20 % is the acoustic/prosodic model, not the duration ratios: per-phone inherent durations/spectra are still hand-set; sampled variation unfitted; 5.4 h of one corpus only |

## 4. Modalities and cross-modality
Same loop for every modality; what differs is the extractor, the native measurement and the training target (full table: ALL_MODALITIES_GAP_ANALYSIS_AND_TRAINING_PLAN_2026-11-24.md §2).
- **audio/sound (103/110):** native decode + Describe/Analyze; speech_corpus graphs; call-level events for animals (BatDetect2-style boxes, two bands); baselines per class; detectors trained on graph rows, gated.
- **text (Lexicon):** per-language shards; words resolve through `/lexicon/resolve`; unknown words captured natively; timing/pause/boundary facts attach to Lexeme entries as relationships (Entry —measured_in→ Recording, Phone —realised_as→ duration distribution, Boundary —before→ Entry) — writer still to build.
- **video/image/3D/CAD/EEG/IMU/radar/thermal/…:** each needs its extractor to emit relationships (graphs with zero edges listed in PER_MODALITY_FANOUT_GUIDE §3 are the capture gaps) and a generic signal core for engine-native measurement; EEG gets language-linked labels from the aligned speech graph (KaraOne imagined speech, Sentdex).
- **Cross-modal:** Recording —References→ File; Word —Mentions→ Lexeme; Recording —RelatedTo→ SoundClass/Species; speech Recording —OccursDuring→ EEG window (when the pairing exists); `graph_crosslink` and the stage-4b cross-modal passes link them; baselines (Profile/Descriptor nodes) hang off Corpus nodes via DerivedFrom. Training reads across these edges (e.g. language ID labels a Recording, then its language's Lexicon and baseline apply).
- **Species/mammals:** rules = measured per-class baselines (human is the template); per-language rules only after language identification.

## 5. What is left (ordered; status)
1. **Acoustic fit** — per-phone formants/tilt/spectra measured from the aligned human audio on the graph, fitted into the engine's tables; per-phone inherent durations from human medians at finer resolution. *Next; biggest lever on WER.*
2. **Per-phone/word error analysis** (`wer_by_phone.py`) on the latest renders.
3. **Rate/pause/range draws fitted** from all word gaps and every window, conditioned on the sentence (draws currently from the 40-speaker/104-window seed).
4. **More real human data** (LibriSpeech train sets, VCTK, Common Voice, FLEURS, VoxLingua107) through quarantine + download_check; real pronunciations for the 710 gap words (or recordings of them); then align everything.
5. **Lexicon timing/pause relationships writer**; re-measure baseline on every window; redo the Piper comparison from graphed rows (reference only).
6. **LID** (VoxLingua107 + FLEURS, held-out gate) → per-language rules; nine Commons languages aligned and fitted; mammals/EEG links; animal harvest → per-species baselines.
7. **Generic signal core** for EEG/IMU/radar/thermal etc.; extractors with relationships for the zero-edge graphs.
8. **Ops:** ears-mcp/graph-mcp autostart after host restart (needed a manual enable); OpenRouter key into the vault so judgments run (operator: `! ./target/debug/ozone-studio vault set ApiKey OPENROUTER_API_KEY`); host restart without sweep switches and the other end-of-campaign reverts; release claims on avb.rs, main.rs, frontend.rs, ipa.rs, align.rs, lexicon.rs, grpc/mod.rs; v3 presentation (keep v1+v2 content, add v2.3 progression: file at `tools/voicebox-presentation/baseline-voice-v2.3.html`).
