# Final dwell — forward + backward pass; every insight; edit ledger X1–X14 (2026-11-25; operator: "forward and backward pass, nothing missed, transitions and trajectories, continue all edits, no omission, no build, no tests")

## A. Forward pass (data → engine) — what each stage must carry
1. **Acquire/graph** (done for 4 more corpora; 357 new speakers, 36,962 utterances): Recording nodes hold FileReference + transcript + speaker + sex + licence. TODO carried: language/dialect per speaker, recording conditions (LibriVox microphones vary) as Recording properties; held-out = test-clean + test-other + 3 dev-clean speakers (declared).
2. **Align** (own aligner): phone boundaries at 10 ms hop with 30 ms minimum; INSIGHTS: (a) median durations are quantised by the hop — need a 5 ms hop (X1) for durations/transitions; (b) flat-start EM is speaker-independent → add per-speaker CMN is in; per-speaker variance/mean adaptation = later; (c) words with no Lexicon entry excluded (gap, real data only); (d) inter-word SIL slot measures pauses; (e) alignment errors are largest at stop/fricative edges → boundary refinement by energy/zero-crossing snap (X2).
3. **Measure natively** (audio engine `Measure`): now 25 ms LPC at 10 kHz, central half, ≥3 resonances. INSIGHTS: steady-state centre-of-span is NOT what the ear/ASR hears — **trajectories** are (X3: N-point tracks per span); consonants need **spectral moments** + burst/aspiration windows, not formants (X4); source needs **F0 track, tilt, harmonics-to-noise** per speaker class (X5); level needs per-phone relative dB incl. transitions (X3).
4. **Fit per class** (scripts): single steady targets worsened WER (79.6 % → bias; durations from quantised medians 55.3 % vs 45.8 %) — INSIGHT: a fit must be gated per PARAMETER GROUP (formants / durations / transitions / consonants / source / prosody) and installed per group; mixed-speaker steady vowel formants are a blurred average (mixed sex, dialects): fit per speaker class (sex, then clusters) and let the profile choose; normalise (log-mean per speaker) before pooling.
5. **Write back as graph entities** (X6): PhoneProfile nodes (language, speaker class, phone) with Descriptor children (n, median, p10, p90), Transition nodes (left class → phone → right class) with trajectory medians, Source nodes (F0 model, tilt, HNR), Prosody nodes (pause hazard, rate), each with DerivedFrom edges to Corpus and the Recording count; engine loads the profile from the graph route (X7) — files only as cache.
6. **Render** (engine): INSIGHTS from reading `plan_with_dict`: every boundary is a fixed 18 ms linear blend (45 ms for stops) between steady targets, F4/F5 fixed, F0 accent bumps and phrase declination are hand constants (±3.6/2.0 st, −3.0 st·pos, −2.0 final), noise colour hand-set per consonant. Each of these is a parameter to LOAD (X8–X11).
7. **Gate + provenance**: held-out WER (Whisper base.en) AND distance to held-out human descriptors per parameter group; every render reports which groups were fitted (`tables`, `duration_rules`, + new `transitions`, `consonants`, `source`, `prosody`).

## B. Backward pass (target 10–20 % WER → what must be true → what we lack)
- ASR intelligibility depends on (in order): correct phone identity cues (formant TRAJECTORIES + burst/frication spectra), correct timing (durations, VOT, closure), natural F0/level contours, reduced function words, no unnatural artefacts. We have measured/loaded only steady vowel targets + durations.
- ⇒ missing: trajectories (transitions per context) [X3,X8], consonant spectra [X4,X10], source/F0 [X5,X9,X11], reductions [X12], finer timing [X1,X2], per-speaker-class parameters [X13], graph-resident profiles [X6,X7], and the owned statistical-parametric renderer decision [X14] (HTS-style: context-dependent phone models with decision-tree clustering of spectrum/F0/duration on the aligned graph; shares data, Lexicon, gate).
- Cross-modality: same primitive for non-speech: `Measure` spans (animal calls, music sections), PhoneProfile-style per-class Profile nodes (already used by baselines), gates per class; EEG windows link to Recording/Word nodes via OccursDuring; the Lexicon timing graph (W7) is the cross-modal anchor between text, audio and (later) EEG.

## C. Edit ledger X1–X14 (edits only this pass; no build, no test)
| id | edit | files | status |
|---|---|---|---|
| X1 | aligner hop configurable (5 ms) `hop_ms` in `Align` + driver arg; durations in ms from frames×hop | shared/align.rs, audio/main.rs, mas_align_run.py | EDIT |
| X2 | boundary refinement pass (snap stop/fricative edges to energy/ZCR minima within ±20 ms) as optional `refine` in `Align` output | shared/align.rs | CAPTURED (later) |
| X3 | `Measure` `track: N` → N-point tracks per span (F1–F3 at 10 kHz, F0, rel dB) | audio/main.rs | EDIT |
| X4 | `Measure` `moments: true` → spectral centroid/spread/skew/flatness/peak for the span, plus a burst/aspiration window (last 25 ms) | audio/main.rs | EDIT |
| X5 | source measures per span: tilt, harmonic ratio (HNR proxy), F0 track already; fitted per speaker class | audio/main.rs (Measure) + fit script | EDIT |
| X6 | graph writer for fitted profiles: `phone_profile` graph-mcp extractor (PhoneProfile/Descriptor/Transition/Source/Prosody nodes, DerivedFrom) | graph-mcp/extractors/phone_profile.py, graph_extract.py, server.mjs | EDIT |
| X7 | engine loads profile from the graph route (cache file fallback); provenance names the container ids | voice/avb.rs (+ host route to read a profile) | CAPTURED (needs route) |
| X8 | engine: fitted transition durations replace fixed 18/45 ms and per-class locus/onset deflections replace hand loci | voice/avb.rs | EDIT |
| X9 | engine: fitted F0 model (accent bump per stress, declination, final fall, question rise) replaces hand constants | voice/avb.rs | EDIT |
| X10 | engine: fitted consonant spectra (noise centre/level/bandwidth, burst centre/level, aspiration) from table | voice/avb.rs | EDIT |
| X11 | engine: source tilt / breathiness from fitted speaker-class values | voice/avb.rs | CAPTURED (after X5 data) |
| X12 | reductions: function-word vs content-word realised duration/formant centralisation ratios (class from the Lexicon) | tools/voicebox-presentation/fit_reductions.py, ears-mcp lexicon_phones returns `classes` | EDIT |
| X13 | per-speaker-class fits (sex, clusters) + log-mean normalisation before pooling | fit_* scripts (`--class`) | EDIT |
| X14 | decision record: owned statistical-parametric renderer (HTS-style) after levers X1–X13 gate results | docs | CAPTURED (operator decision) |
Fit scripts new: `fit_trajectories.py` (X3/X8/X13), `fit_consonants.py` (X4/X10), `fit_source.py` (X5/X9/X11), `fit_reductions.py` (X12). Each writes a JSON section of the per-group table and is gated and installed per group (never as one blob).

## D. Insight register (nothing dropped)
- Whisper base.en is the ruler; natural speech scores far below the engine; the acoustic model, not the lexicon, limits us. Held-out speakers + test sets are the only gate; training never sees them.
- Formant extraction depends on analysis rate/order (16 kHz order-12 merged F1/F2 of back vowels: AO F2 1890 → 1044 at 10 kHz; reference ≈ 840) — every measurement must be validated against published reference values before it drives synthesis (add a self-check in the fit scripts: reference vowel table as a sanity gate, not as training data).
- Quantisation: 10 ms hop makes medians land on multiples of 10 → use means/trimmed means or 5 ms hop for ratios.
- Duration tables replacing inherent durations hurt intelligibility even when measured from real speech (human fast read speech vs ASR-friendly engine); install durations only as RATIOS (rules) — gate says so — and keep absolute inherent durations hand/ASR-tuned until fitted jointly.
- Variation stays ON (human-likeness goal); it costs WER while rate/pause/range are unfitted; hazard model written, data fit pending (needs the graph aligned set — present).
- Everything is per language/speaker class; language rules only after LID; mammals/EEG reuse the same loop.
- Operational: after S3 resume the xHCI controller degrades (USB flaky until rebind/cold boot); a health probe/sleep hook is captured. Host restart does not unlock the vault; judgments still blocked until the operator unlocks it from an operator session.
