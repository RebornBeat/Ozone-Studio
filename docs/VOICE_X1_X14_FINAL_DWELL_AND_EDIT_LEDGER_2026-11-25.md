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

## E. STATUS at end of the edit pass (2026-11-25) — all EDITED, NONE built or tested (as instructed)
| id | status | files |
|---|---|---|
| X1 | EDITED | shared/align.rs (`set_hop_ms/hop_ms`, `MIN_PHONE_MS`, hop-dependent `n_states`), audio/main.rs (`Align {hop_ms}`), mas_align_run.py (`OZONE_ALIGN_HOP_MS`) |
| X2 | CAPTURED only (boundary refinement) | — |
| X3 | EDITED | audio/main.rs `Measure {track}`; fit_phone_acoustics.measure(track=) |
| X4 | EDITED | audio/main.rs `Measure {moments}` + `spectral_moments`; fit_consonants.py |
| X5 | EDITED (measures: tilt, harmonic ratio, F0 track) | fit_source.py |
| X6 | EDITED | graph-mcp/extractors/phone_profile.py (+ graph_extract.py, server.mjs registration) |
| X7 | CAPTURED (engine loads from graph route; needs host route) | — |
| X8 | EDITED | voice/avb.rs `Traj`, `parse_traj`, `place_of`, fitted in/out transition times and onset/offset deflections in the frame loop; `OZONE_AVB_OFF=fittrans`; fit_trajectories.py |
| X9 | EDITED | voice/avb.rs F0 model (`fitf0`); fit_source.py |
| X10 | EDITED | voice/avb.rs `PhoneEntry.noise_hz/burst_hz` + `apply_table` (`fitcons`); fit_consonants.py |
| X11 | CAPTURED (source tilt/breathiness into the engine after X5 data) | — |
| X12 | EDITED | ears-mcp lexicon_phones returns `classes`; fit_reductions.py; fit_duration_rules_words.py |
| X13 | EDITED | assemble_tables.py (per-group tables, `sexmap`), `--class` in fit_trajectories.py |
| X14 | CAPTURED (operator decision on the statistical-parametric renderer after the lever results) | — |
Compile risks to check at the build pass (voice/avb.rs): closures `t_in/t_out` capture `rate`, `coart`, `coart_stop`, `tj`, `fit_tr`; `labels[idx - 1]` while `labels` is also borrowed for LAST_SEGMENTS (borrow ends before the frame loop); `fit_f0.then_some(..).flatten()` typing; `PhoneEntry` literals (only in parse_tables); `apply_table` early `return` in the 2-unit arm; `pub fn place_of` visibility; main.rs adds `"trajectories"` to the render provenance. audio/main.rs: `Measure` destructure `{items, track, moments}`; `track.filter(|n| (2..=32).contains(n))`; `x10` per item; `row["track"] = …` needs `mut row`; `spectral_moments` placement before `decode_any`; `Align { …, hop_ms }` arm updated; `align::HOP_MS` references replaced by `align::hop_ms()`.

## F. RUN ORDER for the next build + test pass (when the operator says go)
1. cargo build audio + voice (+ unit tests: Measure track/moments on a synthetic vowel with a glide + a noise burst; `parse_traj`; `place_of`; `apply_table` noise/burst; hop 5 ms aligner self-test gate again).
2. Align train-clean-100 + dev-other + dev-clean (graph containers) with hop 5 ms (`OZONE_ALIGN_HOP_MS=5`); write aligned shards (`graph_build` on aligned manifests); declare held-out = test-clean + test-other + 3 dev-clean speakers (`heldout_split.py` + the two test corpora).
3. `assemble_tables.py sexmap`; fit per group (overall and `--class female|male`): fit_phone_acoustics (formants), fit_trajectories, fit_consonants, fit_source, fit_reductions, fit_variation, fit_duration_rules (ratios).
4. Gate EACH group separately on the held-out speakers (hand baseline vs +group): formants → consonants → transitions → f0 → reductions → variation; install only winners (`assemble_tables.py --groups …` → default.json); record every number; write the winners to the graph (`phone_profile` extractor) and (X7) load from it.
5. `wer_by_phone.py` on the installed state; then decision X14 with the operator.
## G. Registries
STATIC sites added (all flagged to-be-fitted or definitional): Measure track points 2–32 / 25 ms windows at 10 kHz / 40 ms F0 windows; moments above 100 Hz, head/tail 20 ms; transition convergence threshold 12 %; MIN_N 30 per cell; place classes (labial/alveolar/palatal/velar/glottal) = phonetic definition (correct static); F0 model medians; 100 ms pause threshold; hop 5/10 ms. CALL-SITE candidates: which class a word belongs to (Lexicon class, already native), whether a transition cell is trustworthy (counts, not scores), speaker class clustering (data-driven clusters instead of sex only).

## Status note 2026-11-25 (X7 / X11, reviewed, NOT edited — reason recorded)
X7: the host's `/graph/*` routes are in the GATED prefix list, so a pipeline reading a profile from the graph needs the host-issued session path; the voice pipeline has no such credential and I will not give it the internal token (doctrine: tool servers hold it). The working path stays the profile cache files (`<data_dir>/voice/profiles`, written by make_class_profiles.py from the graph) with provenance naming the container ids. To close X7 properly: a host-side pipeline-callable read (the orchestrator injects the profile into the Speak request's `profile_params`) — design captured, edit needs the orchestrator's Speak call site. X11: waits on X5 data (a measured speaker-class source tilt/breathiness) — no data, no edit.

## X7 — EDITED 2026-11-25 (uncompiled): host resolves the class profile from the graph, pipeline prefers it
Host `src/consciousness/voice_loop.rs` (speak builder): when the chosen `profile_params.speaker_class` is set and the profile ledger holds `ozone-<language>-<class>`, the HOST reads that container (`profile_params(store, id)`, its own authority) and adds `profile_params.profile_resolved = {name, container_id, params}`. Pipeline `general/voice/avb.rs::resolve_profile`: `profile_resolved` wins over the cache files; a note "profile … from the graph (container N)" rides beside the audio; absent ⇒ cache files exactly as before. No credential ever reaches the pipeline. **Open requirement:** the class profiles written by `make_class_profiles.py` are FILES; to appear in the ledger they must be registered as profile containers (`create_profile_container`, same path the consciousness uses) — a registration step (tool/script) is X7b, not yet written; until then the fallback (cache files) is what runs.

## X11 — CAPTURED IN FULL (source tilt / breathiness from measured speaker-class values)
Data already exists in the pipeline: audio `Measure` returns per-span `tilt` (spectral tilt, dB/oct), `harmonic_ratio` (HNR proxy), level and F0 (acoustics-4). So X11 does not wait on new measurement code — it waits on RUNNING it per class and on the measured values existing in the class baselines.
- X11a (data): `remeasure_baselines.py` / `fit_phone_acoustics.py` per speaker class (sex × language) already produce class medians; add `source_tilt_db` and `breathiness = 1 − harmonic_ratio` to the class baseline table (voiced vowel spans only, p10/p50/p90, n per cell; cells below the declared n floor are reported, not used).
- X11b (profile): `make_class_profiles.py` writes `source_tilt_db` and `breathiness` into `ozone-<lang>-<class>` profiles (Profile gains these two clamped fields: tilt −24..0 dB, breathiness 0..1; defaults = current engine constants so existing profiles are unchanged).
- X11c (engine): `avb.rs`/Klatt source: tilt → the source's low-pass tilt filter (Klatt TL), breathiness → aspiration noise mixed into voiced frames (Klatt AH) and open-quotient. Ablation flag `OZONE_AVB_OFF=source` restores the constants.
- X11d (gate): the same held-out WER gate + sanity ranges (published tilt/HNR ranges) + per-sex reporting; accepted only if it does not regress the pooled WER; reject is recorded like the rejected tables.
Order: needs X7b (class profiles registered) and a Measure run over the aligned shards (operator-controlled run). Engine edit (X11b/c) to follow once the class table has the two columns, so the new fields are fitted, not invented.

## Status correction (2026-11-26)
X7 is EDITED, not "CAPTURED (needs route)".
- `voice_loop.rs` (~585) has the HOST read the class profile from the graph (`profile_params`) and pass `profile_resolved` = {name, container_id, params}.
- `avb.rs::resolve_profile` prefers it over the cache files and records `profiles.profile_source = "graph: profile '<name>' (container N)"`.
- No separate route is needed: the host is the reader.
