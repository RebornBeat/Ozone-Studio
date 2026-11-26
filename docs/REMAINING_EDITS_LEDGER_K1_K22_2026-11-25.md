# Remaining edits to capture everything (ledger K1–K22) — 2026-11-25
Source: the study (levers L1–L8), the J/H/X/Y/R ledgers, and the emission audit (293 declared-but-never-emitted relationship types outside audio/EEG/BCI). "EDIT" = code/tool still to write; "RUN" = operator-controlled run, no edit; UI last (J16/H23). Status = NOT STARTED unless noted.

## A. Voice / graph-search levers (the path toward 10–20 %)
| K | edit | lever | where |
|---|---|---|---|
| K1 | **X7b** register class profiles (`ozone-<lang>-<class>`) as profile CONTAINERS + ledger so the host can resolve them from the graph (X7 host/pipeline side is already edited) | L1/L3 | tool/script using `create_profile_container` path |
| K2 | **X11a–c** class baseline columns `source_tilt_db`, `breathiness = 1−harmonic_ratio` (remeasure_baselines/fit_phone_acoustics) → `Profile` fields (clamped, defaults = current constants) → engine source stage (Klatt TL/AH, open quotient) + `OZONE_AVB_OFF=source` | L3 | tools/voicebox-presentation, voice/avb.rs |
| K3 | **trajectory cells consumer**: per-(phone,left,right,stress,position,class) onset/mid/offset formants + duration from `context_cells` loaded by the engine (graph-resolved by the host like X7, cache fallback) with BACKOFF to coarser cells below the n floor | L1 | voice/avb.rs + fit script + host resolve |
| K4 | **graph-resolved fraction logging**: every render/Describe reports per-phone cell n, backoff level and the share of phones above the floor (so a WER change is attributable; thin cells visible) | study §5.3 | voice, spss |
| K5 | **same-word retrieval (L5)**: `graph_tokens` tool/route — Lexeme container → aligned tokens of that word across speakers (span-out over the J8 lineage), returns durations/trajectories/F0 with provenance ids | L5 | graph-mcp server + host route (or `/graph/query` preset) |
| K6 | **realised-vs-Lexicon reductions (L4)**: `fit_reductions.py` (function-word/schwa/position reductions from speech_links realisations vs Lexeme phones, with alternates) + engine front-end loader + ablation flag | L4 | tools/voicebox-presentation, voice front end |
| K7 | **ladder runner**: one script rendering the held-out set per lever (OZONE_AVB_OFF combos), WER + paired-bootstrap CI + per-sex, writes a graph Run node ValidatedBy the gate (extends stage_wer.py + run_record) | study §5.1 | tools/voicebox-presentation |
| K8 | **second ASR ruler** (a different recogniser/model size than Whisper base.en) behind the same gate; operator picks the model | study §5.2 | stage_wer.py |
| K9 | SPSS: cell backoff/coverage in `Describe`; wire K3/K4 into `Speak` so the SPSS and rule engine share one cell source | L8 | shared/spss.rs, general/spss |
| K10 | Y13 reference voices (Piper/others) as graph Recording entities through the same Measure pipeline (reference only, never training) | comparison | graph_corpus.py + docs |
| K11 | L6 pause/rate hazard FIT (model written; fit script `fit_variation` run + loader check) | L6 | tools + voice/variation.rs |

## B. EEG / cross-modal
| K | edit |
|---|---|
| K12 | **EEG feature builder**: `build_eeg_features.py` — turns KaraOne windows (via the eeg `Measure` action on the raw .set/.fdt samples) and the Sentdex `eeg_band_features.npz`/session arrays into the `X,y,group` npz that `fit_eeg_trials.py` reads (missing today) |
| K13 | write the Measure results back onto the `Window` nodes of the `eeg_trials` graph (band power per channel as node properties) — the extractor currently records sample indices only |
| K14 | span `Measure` for the other signal modalities named in H17: IMU, radar (band/Doppler descriptors), plus video shot/scene, hyperspectral — same shape as the EEG/audio Measure |
| K15 | KaraOne EEGLAB `.set` event reader inside the pairing verifier if `scipy` cannot read the file's event struct (J7 fallback), and recorded as a Validation record into the graph |

## C. All-modality relationship emission (audit: 293 declared types never emitted outside audio/EEG/BCI)
| K | edit |
|---|---|
| K16 | triage ledger per modality (3D 19, CAD 14, IMU 4, biology 24, chemistry 10, code 9, control 9, depth 9, dna 14, electromagnetic 9, geospatial 16, haptic 8, hyperspectral 8, image 6, kinematics 13, math 12, network 15, proteomics 16, radar 25, sonar 14, sound 8, thermal 10, video 10): each type → derivable-from-the-data (emit) / needs another modality (cross-modal pass) / reserved with reason; extend `reserved_edge_types.json` |
| K17 | the emission edits themselves, modality by modality, J2-style (time/containment/order from measured data), re-ratcheting `emission_baseline.json` after each |
| K18 | J12: one REAL recorded graph per modality from the real-data set (RUN + recorder), starting with the 14 fixture dirs that have none |

## D. Wiring, tools, hygiene
| K | edit |
|---|---|
| K19 | R7 consumer: the tool-creation path reads re-mcp findings with `graduate_as` (provenance `discovered_via: reverse-engineering`, citations = probe trail) |
| K20 | start/supervise the tool servers that are down (re 3260, android 3277, browser 3280, farm 3281, document 3282) — autostart after host restart (Y14 finding) |
| K21 | `build_guard` call wired into the e2e/build scripts so builds refuse under memory pressure (OOM finding) |
| K22 | UI LAST: J16 + H23 (all captured in the audit doc §8 and the G ledger) |

## Parked with the phone (operator: later): R8, R9, R10, USB data path. Not edits (RUN, operator-controlled): Lexicon resolve of new corpora; align dev-other/train-clean-100 streaming; re-measure baselines at 10 kHz; `run_fit_all.sh`; SPSS Train; whole-corpus held-out.

## STATUS 2026-11-25 (edits only — NO build, NO test run on these; correction of the table above: several K items already had partial code, found and extended, not duplicated)
| K | status | what was edited |
|---|---|---|
| K1 | EDITED | finding: the host ALREADY registers every profile the voice pipeline's `GetProfiles` returns (builtin + custom files) in `ensure_profiles`, so class profiles register themselves at the next voice-loop tick; added `check_class_profile_registration.py` (read-only: registered / NOT registered / STALE). **Recorded gap:** a re-fit does not refresh an existing container (the host only creates) — remove the ledger entry to re-register. |
| K2 | EDITED | finding: the engine's `Profile` ALREADY has `brightness` (tilt) and `breathiness` driving the source (`avb.rs` ~855–880) — no new fields; `make_class_profiles.py --calibration source_calibration.json` INVERTS the class's measured tilt / harmonic ratio through the engine's own calibration (no extrapolation; out-of-range ⇒ left at default and listed in `source_notes`); `--no-source` is the ablation; `harmonic_ratio` added to the baseline `keep` list. |
| K3 | EDITED | engine: trajectory lookups now back off context cell `V\|own\|other` → place cell `V\|own` → hand value (`cell_lookup`, thread-local counts); fit: `fit_trajectories.py` writes both cell levels, context cells under MIN_N are absent. |
| K4 | EDITED | engine reports `profiles.cell_coverage` {full_cell, place_cell, no_fitted_cell, fitted_share} and `profile_source`; ears-mcp keeps `<render>.meta.json`; `stage_wer.py` aggregates `cell_coverage` over a run. **X7 fix:** the graph-provenance note no longer goes into the `error` field (the harness requires it empty). |
| K5 | EDITED | `graph_tokens` tool in graph-mcp (+ registered): same-word retrieval via `/graph/query` — per phone position count, duration p10/p50/p90, 1 ms histogram; optional per speaker. |
| K6 | EDITED | `fit_reductions.py --install` → `zsei_data/voice/reductions.json`; engine `function_word_shift()` pulls function-word vowels toward the engine's own schwa target by the measured ratio; `OZONE_AVB_OFF=reduce`. (Position reductions beyond function words remain a later fit.) |
| K7 | EDITED | `ladder.py` — one lever at a time, same held-out sentences, WER + bootstrap CI + per-sex + coverage per rung, `rejected` when a rung regresses beyond the previous interval, run record into the graph. |
| K8 | EDITED | `stage_wer.py --model <ggml> [--ruler name]`: a second recogniser on the SAME renders (the model must come through quarantine/download_check — only `ggml-base.en.bin` is installed now). |
| K9 | EDITED | `spss::coverage` (leaf token counts, thin states below `OZONE_SPSS_CELL_FLOOR`, default 30) reported in every SPSS `Speak` as `cell_coverage`. Sharing one cell *source* with the rule engine remains: the SPSS trees are trained from the same aligned graph rows (same context vocabulary), a literal shared file is not needed. |
| K10 | EDITED | `reference_voices_manifest.py` (Piper/other voices → corpus manifest rows with `split: reference`); the readers `fit_phone_acoustics`, `build_context_cells`, `fit_variation`, `mas_align_run.rows_from_graph` SKIP `split == reference`; training only ever gets explicit container ids. |
| K11 | EDITED | `fit_variation.py --class … --sexmap …` (per-class pause hazard/rate; `--profile ozone-en-female --install` merges into that class's baseline). The engine loader already existed. |
| K12 | EDITED | `build_eeg_features.py` (KaraOne native via the eeg `Measure`; Sentdex from `eeg_band_features.npz`, labelled not-native). |
| K13 | EDITED | `eeg_trials` extractor reads the windows jsonl and writes band power onto Window nodes; windows without a measurement stay featureless and are counted. |
| K14 | EDITED | native `Measure` in IMU (rate, dt CV, dynamic accel RMS/peak, gyro, jerk, dominant freq/centroid), radar (quantiles per span), hyperspectral (centroid, slope, peak, continuum-removed absorption), video (raw-RGB frames: luma, histogram distance, data-derived shot-boundary threshold). |
| K15 | EDITED | `verify_karaone_pairing.py` h5py fallback for v7.3 `.set` + `--record` (Validation run record). |
| K16 | EDITED + RUN | `tools/relationship_audit/triage.py` → `docs/EMISSION_TRIAGE_K16_2026-11-25.md`: every remaining never-emitted type listed per modality, classed DERIVE / CROSS / ANALYSIS (first-pass by name, confirmed at each call site). |
| K17 | PARTIAL (edited) | emitted now: audio, EEG, BCI (J2–J4) + **video** (Follows, ContainedBy, Overlaps), **radar** (Precedes + TemporalFollows; TemporalPrecedes/PartOf reserved with reasons), **sonar** (Precedes), **DNA** (ContainedBy, Overlaps, AdjacentTo); ratchet baseline re-written, no regression. **Remaining DERIVE** (listed in the triage doc): geospatial 7 (Borders, Overlaps, Intersects, Adjacent, NeighborOf, Within, Encloses — need geometry predicates), chemistry 3, thermal 4, hyperspectral 3, image 1, kinematics 1, electromagnetic 1, depth 1, network 1, 3D 1; plus the ANALYSIS class (needs analysis products — K14-style measurements first) and CROSS class (link passes). |
| K18 | RUN step | one REAL recorded graph per modality from the real-data set (14 fixture dirs have none) — recorder run, operator-controlled. |
| K19 | EDITED | host `POST /capability/gap` (graduation consumer: kind tool, source `reverse-engineering`, finding + probe containers in the detail; deduped by `record_capability_gaps`); re-mcp `re_finding_add` calls it with its own token when a verified finding has `graduate_as`. |
| K20 | EDITED | finding: tool servers not auto-starting is BY DESIGN — `McpTool::auto_start` is a per-tool operator opt-in (`POST /mcp/tools/<name>/autostart {"enabled":true}`), never pre-decided; security-mcp `tool_servers` reports up/down + opt-in state (report only). |
| K21 | EDITED | `tools/build_guarded.sh` — `build_guard` then `cargo <sub> -j1` under `systemd-run MemoryMax` (swap off). |
| K22 | CAPTURED (UI last) | J16 + H23. |
**State right now:** after the crash/reboot the host and ALL tool servers are down (`tool_servers` could not reach them) — nothing live until the operator starts them.

## K17 UPDATE (2026-11-25, edits only): the DERIVE class is DONE
Also emitted now: **thermal** (TemporallyPrecedes by timestamp), **electromagnetic** (FrequencyAdjacentTo by measured frequency), **depth** (AdjacentCluster by 3D box touch/overlap), **geospatial** (Within/Encloses/Overlaps/Borders on bounding boxes, `basis: bbox`), **image** (ContainedBy by box containment), **chemistry** (Pathway nodes from `analysis.pathways` matched exactly to Reaction nodes, PrecedesIn/FollowsIn, unmatched reactions listed not invented; PartOf = inverse of Contains), **hyperspectral** (PartOf inverse). Types that cannot be derived from what the analysis carries were moved to `reserved_edge_types.json` with the reason (hyperspectral Precedes/SpatiallyAdjacentTo, kinematics GaitPhaseContainsEvent, 3D VertexGroupWeights, network AuthenticatedBy, geospatial Intersects/Adjacent/NeighborOf, thermal AdjacentColdRegion/GradientBetween/IsothermEncloses). Ratchet: 12 more types detected, no regression, baseline re-written. Triage now: DERIVE 0 · CROSS 17 · ANALYSIS 230.
**What is left of K17 is NOT derivable by a post-pass:** the 230 ANALYSIS types need a product in the analysis; `docs/EMISSION_CANDIDATES_K17_2026-11-25.md` (tools/relationship_audit/product_candidates.py) maps each to same-word fields — 119 have a possible carrier to check at the call site, 128 have none (a measurement gap: K14-style `Measure` first); the 17 CROSS types are written by the link passes (graph_crosslink / speech_links / eeg_trials / lineage).

## K17 UPDATE 2 (2026-11-25, edits only): ANALYSIS class started — exact-identifier relations + one product step
Emitted now (14 more types, ratchet re-written, no regression): **DNA** UpstreamOf/DownstreamOf (consecutive genes per strand in transcription direction) and SplicedTo (consecutive exons inside a gene); **kinematics** LinkConnects, ParentJoint, ChildJoint (from the joints' own parent/child link ids); **network** InVLAN (Subnet.vlan_id), ConnectedViaRouter + TopologicallyConnected (exact CIDR match against Router.connected_subnets); **CAD** — PRODUCT STEP: the analysis carried `bodies/faces/edges/vertices` that the builder never graphed, so SolidBody/Face/Edge/Vertex nodes are now created (all of them, no cap) with AdjacentFace, BoundsFace, ConnectsVertex, FeatureCreatesFace, FeatureCreatesBody, FeatureConsumesBody from the ids (unresolved ids skipped, never invented). `ParametricDrivesFeature` is NOT a sketch→feature relation (it is an equation driving a parameter) and stays in the triage.
Worklists regenerated: triage DERIVE 0 · CROSS 17 · ANALYSIS **216**; candidates doc: 108 of 233 types have a same-word field in their modality's source, 125 have none (measurement gap → a K14-style Measure / analysis product must exist first). Remaining candidate-rich modalities to work next, in order of carrier strength: proteomics, haptic, hyperspectral, control, biology, depth, kinematics (segments/gait/GRF), 3D, math, code, geospatial, radar.

## K17 UPDATE 3 (2026-11-25, edits only): proteomics
Annotations the analysis carried but the builder never graphed are now nodes with their relations, all by exact protein ids: StructuralMotifNode (HasMotif), new `SecondaryStructureNode` (HasSecondaryStructure), DisulfideBondNode (DisulfideBridged, also bond → partner protein when intermolecular), CleavageSiteNode per signal peptide (HasSignalPeptide, CleavedAt), LigandNode per distinct ligand (BindsLigand, interaction type on the edge), OrthologTo (identity + type on the edge), ParalogTo (every pair in a cluster). Examined and deliberately NOT emitted: hyperspectral VegetationIndexOf / StressIndicatorOf (the analysis gives no explicit id linking an index or a stress indicator to the health assessment — linking them would assert a derivation the data does not state). Next candidate-rich modalities: haptic (contact phase ↔ force profile / vibration by time), control, depth, biology, 3D, math, code, geospatial, radar.

## K17 UPDATE 4 (2026-11-25, edits only) — after the accidental restart
Repo repair first: the restart truncated the last commit object (f9859cf) and three related objects to empty files; `.git` backed up, the empty objects removed, `main` pointed back at f28860d, the lost master-status doc and the haptic edit recommitted (6ccea0d); `git fsck` clean.
Emitted now (11 more types): **haptic** FeelsForce (contact phase ↔ force profile by time overlap); **kinematics** StepEvent nodes (PRODUCT STEP: `step_events` were never graphed) + StepEventOccursIn + GaitPhaseContainsEvent (same cycle + limb, % of cycle inside the phase) — this corrects the earlier reservation; SegmentProximal/SegmentDistal between segments that share a joint; KinematicallyLinked joint N → N+1 in each chain. **Meaning corrections made in this pass:** LinkConnects is link → attached joints (was link → link), KinematicallyLinked is joint → next joint (not segment adjacency), SegmentProximal/Distal are segment ↔ segment (not segment → joint). **control** CascadeOuter (stored inverse of CascadeInner) and MeasuredBy (plant → the loop's sensors). **electromagnetic** SameEmitterAs (signal pairs sharing an emitter id). **3D** PRODUCT STEP: Modifier / ShapeKey / Texture nodes + HasModifier and ShapeKeyAffects (shape key → the object's mesh). Newly reserved with reasons: depth AbovePlane/BelowPlane (no declared up-axis), 3D TextureUses (needs shader-node ids), radar AssociatedWeather/FormsImageOf (no carrier ids), hyperspectral VegetationIndexOf/StressIndicatorOf (no carrier ids).
Geospatial: PRODUCT STEP elevation profiles graphed + HasElevationProfile (route → profile by route_id). (K17 update 4b, 2026-11-25)
Math (K17 update 5, 2026-11-25): BindsVariable (variables introduced with a quantifier, by the introducing step), UsesVariable (step statement contains the variable name as an exact identifier token; defining step excluded).
Code (K17 update 6, 2026-11-25): PRODUCT STEP Variable + Type nodes (were never graphed); TypeOf (exact declared-type name), Exports (exact exported-symbol name).
Biology (K17 update 7, 2026-11-25): PRODUCT STEP DrugNode (new node type) + DrugTargetedBy; Pollination → PolllinatesOrDispurses (the analysis' own class); InhabitedBy habitat → keystone species (exact scientific name); AssociatedWith disease → drug target (exact gene symbol).
Chemistry (K17 update 8, 2026-11-25): Produces / ReactsWith / CatalyzedBy from each reaction's own SMILES (reactants>agents>products), exact SMILES match to Molecule nodes; misses listed as unmatched_components (no canonicalisation).

**State capture 2026-11-25:** the open items of this ledger are consolidated, with every gap, in docs/FULL_STATE_CAPTURE_AND_ALL_GAPS_2026-11-25.md (identity §5.2 · CAD §5.4 · feedback §4 + §5.3 · parsers §5.5 · relationships §3 + §5.8 · runs §6).

## K1 gap closed (2026-11-26, EDITED)
Profile REFRESH on re-fit: `voice_loop::ensure_profiles` compares each Voice Box definition (clamped) with the stored container's parameters.
- On a difference it creates a NEW container ("supersedes container N") and repoints the ledger.
- The old container is kept as history; equal parameters cause no write.
- `check_class_profile_registration.py` "STALE" rows now resolve on the next voice-loop tick.

## L5 consumer (2026-11-26, EDITED)
`install_same_word.py` turns saved `graph_tokens` outputs into `zsei_data/voice/same_word.json`.
- The engine (`avb.rs::same_word_ms`) scales a phone's units to the measured p50 ONLY on an exact (word, position, phone) match.
- `OZONE_AVB_OFF=sameword` is the ladder ablation.
- Position = the phone's index in the front-end word. Check at the run that it matches `graph_tokens`' `step0.index` base (0-based assumed), and that tone marks (non-segments) do not shift positions for tonal languages.
**L5 correction (2026-11-26, operator):** stress is TRANSLATED, not stripped.
- The installer keeps the graph's phone label exactly (`AH1` ≠ `AH0`).
- The engine looks up `<SYM><stress>` from its own (symbol, stress).
- A bare `<SYM>` is used only where the graph has no stress marking at that position (consonants; unmarked alignments).
- A different stress's measurement is never used. The first version merged stressed and unstressed durations; that was wrong and is fixed.

**Stress through the whole speech graph (2026-11-26, EDITED; found from the operator's "translate, don't strip" question):**
- **Root cause:** `mas_align_run.py` aligned stress-free symbols (shared acoustic models, a fair alignment choice) but kept the stress NOWHERE. So the graph's Phone nodes had no stress, and `graph_tokens` / L5 merged stressed and unstressed vowels. The fits were not affected: `fit_phone_acoustics` splits by stress through its own lexicon lookup.
- **Fixed:**
  - `mas_align_run` writes the lexicon stress per aligned slot (sidecar `stress`).
  - `build_aligned_manifest` adds a `stress` field per aligned phone. `--lexicon <phones_cache.json>` rebuilds it for earlier runs; a slot mismatch is counted, never guessed. Labels stay stress-free.
  - `speech_corpus` Phone nodes get `stress` and `pos_in_word` (the old `index` is the position in the RECORDING, which was the wrong field for same-word position).
  - `graph_tokens` groups by (phone, pos_in_word, stress); the installer and engine key on `<SYM><stress>`.
- **RUN (after the build):** rebuild the aligned manifests with `--lexicon`, then re-record the speech-corpus graphs, so existing graphs gain stress + pos_in_word.
- **Same class checked:** `align_phones.py` and `wer_by_phone.py` keep stress. `export_recognizer_lexicon.py` strips it for the recogniser lexicon (stress-independent acoustic models: a choice, recorded).
