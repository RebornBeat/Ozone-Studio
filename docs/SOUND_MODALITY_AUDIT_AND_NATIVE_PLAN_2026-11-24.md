# Sound modality audit — where we are, what is native, what is not, and the per-class rules plan (2026-11-24)
Operator question: "are we looking at this from scratch … in what format … do we have an engine for this modality like the others … file handling natively and on the graph … identify the rules per species / mammals / etc."

## 1. Why the learned tables were rejected (and what that does NOT mean)
Only ONE thing was dropped: adopting phone tables fitted from a bad alignment (gate: WER 98.7 % vs 52.6 % without). The approach (measure real sound → record → baseline → graph; rule stages checked against real data) is kept. Nothing measured was discarded.

## 2. The modality engines — what actually exists (read from the code, 2026-11-24)
| Engine | What it really does | Gaps found |
|---|---|---|
| **Audio (103)** `modalities/audio` | WAV decode (PCM 8–32, float, EXTENSIBLE; other formats → ffmpeg tool), FFT, spectrogram grid, features (ZCR, centroid …), graph output | no pitch tracker (declares `melody` absent), no formants, no baseline/class record |
| **Sound reconstruction (110)** `modalities/sound` (bioacoustics: species/calls) | rich type model (SoundScene, Vocalization, Species, Echolocation …), graph + persistence | `Analyze` is an honest stub (fails: "not implemented"). Its helpers are WRONG: `compute_spectral_features`/`compute_mfcc_simple` index the TIME-domain waveform as if it were a spectrum (no FFT); `detect_events_energy` fills freq_min/max/peak with Nyquist/fs÷4 placeholders (not measured); species ID is an LLM guess from those numbers (`identify_species_llm`) — no native rules |
| **Sonar (125)** | active ranging (not for species) | — |
| **Voice (general/voice)** | SYNTHESIS only (Klatt-style engine, Lexicon, Piper/espeak chain) | not a modality engine; measuring was never its job |
| **ears-mcp Python tools** | the REAL measurement so far: F0 (continuity-corrected), LPC formants, centroid/flatness/tilt/onset/harmonic ratio, baselines, WER ruler | lives outside the engines (off-graph, Python), so the engines could not produce the same records |

So: the measurement we trust lived in tools, while the engines that should own it were stubs or wrong. That is the structural gap the question points at.

## 3. The format (end to end, reproducible)
file (any container) → **ffmpeg tool call → WAV** (the engines accept only WAV; nothing guessed) → mono f32 + sample rate → windows (default 6 s, spread over the file) → **descriptor record** (the taxonomy's `record_fields`: domain, class, profile, language, source, licence, category_path, descriptors, audio_pointer, speaker/individual proxy) → **Baseline per (class, profile, language)** (distributions p10/p50/p90, counts, provenance) → graph (modality `baseline`, `study_record`); audio bytes are NEVER stored in the graph (pointer + licence only). Every descriptor row now carries the measurement spec id (`acoustics-1 (2026-11-24)`) so a baseline built with an older definition is recognisable.

## 4. What was built today (native, on the engine, on the same definitions)
- `assets/pipelines/shared/acoustics.rs` — shared WAV decode + descriptors (level, centroid, flatness, tilt, onset rate, harmonic ratio, F0 median/range; absent where not measurable). 4 unit tests (tone: F0/centroid/flatness right; noise: flat, no F0; short window: level only; non-WAV is an error).
- Sound engine 110 action **`Describe {file_path, window_s, max_windows}`** → windows with descriptors + a MEASURED `descriptor_domain_hint` (speech_like / tonal_non_speech / noise_like / undetermined). It claims NO species/class.
- **Parity check with the Python reference on the same file** (LibriSpeech clip, 5.86 s): level −24.16, centroid 1188.6, flatness 0.114, tilt −2.69, onset 5.98, harmonic ratio 0.493, F0 117.2 Hz, range 28.5 st — identical to the displayed precision in both. (Raw F0 range is inflated by octave jumps; the speech baseline applies the continuity correction — to be ported next, a rule listed in §6.)

## 5. Rules per species / mammal / etc. — what they are and where they come from
Not hand-written constants and not an LLM guess. A "rule" for a class = **its measured baseline** (per descriptor p10–p90 over many real recordings, per profile) plus **structure rules** from taxonomy `rules`: no identity beyond the corpus's anonymous id; absent if unmeasured; licence per item; no audio in graph. Native identification = a detector trained on labelled clips (labels from the category graph and confirmed by judgments 21–22) validated on held-out data (train_detector.py; first language-ID model 46.7 % vs 33 % chance on 15 clips — far from deployable). Per-class biology that is KNOWN (e.g. bat echolocation 20–120 kHz, whale calls tens of Hz) is recorded as a documented range WITH a source, used only to sanity-check a baseline, never to label.
Current real coverage: speech (LibriSpeech 40 speakers; 9 languages one reader each); non-speech classes harvested so far are few (Commons harvest stalled). Mammals/instruments/environments have the pipeline but little data — honest status: **not yet baselined**.

## 6. Plan (all captured; order)
1. DONE: shared descriptors + Describe + parity.
2. Port the F0 continuity correction and the speech descriptors (F1–F3, tilt, rate, pauses) into `acoustics.rs`; parity test against speech_study on the same clips.
3. Fix 110's wrong helpers (FFT-based spectral features; measured event band edges and peak frequency) or delete them; keep `identify_species_llm` only as a call site AFTER native detection says "unknown", with review-before-judge.
4. Sound `Describe` → baseline ingestion on the host (graph `baseline` records written by the engine, not a script), ears-mcp `baseline_study` calling the engine rather than Python.
5. Harvest + baseline mammal / bird / environment / instrument classes with the category-graph judgments (`/judge/yes_no`, needs host restart), then train the native detector.
6. Voice: engine improvement stays rule-based + gate until a real forced aligner is approved.
