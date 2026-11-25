# Graph-native FAN-OUT / SPAN-OUT / SEARCH for ALL training and testing — full review, state, checklist, to-do (2026-11-25)
Operator question: "are we fanning out, spanning out, on all, doing graph-based search and optimising for it? … per profile, and per modality … ensure fully, with full graph-based search of all … capture all first, full review, no edits, no omissions; provide a full checklist, state capture and to-do list."
This document is the capture. NO code was edited for it.

## 1. Direct answer
**No — not yet.** The training/testing work so far (voice, baselines, fits, gates) uses the graph as a STORE of files: scripts open `zsei_data/graphs/structured_<id>.json`, scan every node linearly, in one process, one container after another. It does not use the host's graph search, span-out, fan-out rule, cross-modal pairs, traversal modes, ML-guided traversal, hit/usage learning, or the orchestrator's blueprint path. It writes some results back as graphs (corpora, alignments) but not the fits, gates, profiles, or context cells. Below: what exists (verified in code), how my work uses it, every gap, then the checklist and the to-do list.

## 2. What the host provides today (verified in the code, 2026-11-25)
| capability | where | what it does | used by training work? |
|---|---|---|---|
| **Edge classification / fan-out rule** | `src/orchestrator/graph_fanout.rs` (`classify`, `EdgeClass` weights Order .95 · Structure .90 · Flow .88 · CrossModal .85 · Spatial .75 · Similarity .70 · Other .60 · Provenance .35; prefix families so new edge types classify) | ranks every modality's edges; entries = explicit or structural roots; sequence = BFS over Flow/Order | no — `speech_corpus` edges (`Contains`, `Precedes`, `OccursDuring`) classify correctly, but nothing fans out over them for training |
| **`digest_graph`** | same file | LLM-oriented digest of a graph FILE (`ENTRIES` → Flow/Order lines → node facts → Structure → CrossModal → …) packed to a TOKEN BUDGET | not suitable as the training reader (budgeted summary, 3 M nodes) — but it is how an LLM step would see a corpus graph |
| **Span-out** | `src/orchestrator/span_out.rs` (`span_out`, `span_out_scoped`, `span_out_for_step`) | best-first expansion from seeds (score 1.0 literal / 0.5 keyword rediscovery), relation weight × edge confidence, structural children .85 / parent .6, token budget, score floor .02, runaway guard `OZONE_SPAN_OUT_MAX_FETCH` | no — no training step is an orchestrator step; no seeds are created for corpora/profiles |
| **Keyword/semantic search** | `ZSEIQuery::SearchContainersByKeywords`, `SemanticSearch`, `GetMethodologiesByKeywords/Topics`, `SearchBlueprints*`; `src/zsei/search.rs` strategies `KeywordScan`, `LooseScan`, `TokenAware`, `ListAll`, `ExactMatch` | find CONTAINERS by keywords/topics | only incidentally (graph_build links sibling graphs by subject) — container-level, NOT node-level |
| **Traversal** | `ZSEIQuery::Traverse(TraversalRequest{start_container, mode: Structural/Semantic/Contextual/Hybrid/MLGuided/BruteForce, filters, max_depth, max_results, budget, use_ml, keyword_filter, topic_filter})`, `src/zsei/traversal.rs`, pipeline `traversal_ml` | walks the CONTAINER graph | no |
| **Cross-modal** | `GetCrossModalPairs`, stage-4b passes (`RelatedTo`, CrossModalIndex), `graph_crosslink` tool | links modality graphs | not for speech↔text↔Lexicon↔EEG |
| **Hits → ML** | keyword program (`edge_use_stats.json`, `keyword_program.rs`, rolling warm-started candidate; "training (continuous)" in `keyword_loops`) | usage hits feed models; the system learns which keywords/edges matter | no — no hits are recorded when a token/cell is used in a fit |
| **Tool-output graphs** | `McpResult` / `McpEntity` with `CalledFrom` (provider, tool, site, task/step/rule) | every MCP call is a graph with provenance | partly (graph-mcp records corpus graphs; fit scripts do not record their runs) |
| **Ripple / events** | every `ZSEI::query` write → `graph_events::emit` → actors → findings → AMT re-expansion candidates | creation of a graph wakes the system | corpus graph builds ripple; fits/gates produce no graph writes, hence no ripple |
| **Tool/MCP gap loop** | `tool_binding.rs`, `capability_gaps.json`, created tools | a needed-but-missing capability becomes a methodology gap and a created tool | RE/phone and `phone_profile_export` are hand-registered, not discovered through the loop |
| **Lexeme containers** | `src/lexicon.rs` (`resolve_words` materialises `Lexeme` containers + `lexeme_use` hit; unknown words captured) | the Lexicon IS graph-native per word | corpora words are not linked to Lexemes; no `Word —Mentions→ Lexeme` edges |

## 3. How my training/testing work actually reads and writes (the honest table)
| step | read path | access pattern | parallel? | graph query used? | result written to graph? | run via orchestrator? |
|---|---|---|---|---|---|---|
| corpus graphing | manifest → `graph_build` (speech_corpus, speaker-sharded) | build | sequential per chunk | — | YES (Corpus›Speaker›Recording›Word›Phone) | no (host_call from script) |
| alignment | graph rows via `rows_from_graph` (file scan) or manifest | linear | engine single process, streamed features | no | alignments as aligned manifests → graph shards | no |
| measure | `Measure` through the audio binary, chunks of 40 recordings | linear | 1 process | no | no | no |
| fits (acoustics, trajectories, consonants, source, reductions, durations, variation) | open each shard JSON, scan all nodes, build tokens in Python | linear full scan per fit, per container | **no** (1 of 4 cores); measurements recomputed per fit (no cache) | **no** | no (tables → JSON files) | no |
| gates | held-out rows from graph files | linear | 1 | no | no (JSON records) | no |
| baselines | `corpus_baseline` over manifest rows | linear, windows capped (being fixed) | threadpool (new script) | no | `baseline_graph` extractor (summary only) | no |
| SPSS training | graph files → tokens → disk records → trees | linear per container (now streamed) | single | no | no | no |
| Lexicon | `/lexicon/resolve` per batch (graph-native) | per word | batch | yes (Lexicon is native) | captures + Lexeme hits | via host |

## 4. Gaps (G1–G24), each with the capture of what is needed
**Graph query / search**
- **G1 No node-level query primitive.** `SearchContainersByKeywords`/`Traverse` find and walk CONTAINERS; nothing queries INSIDE a modality graph file ("all `Phone` nodes label=AA within `Word`s whose stress digit=1 and left phone place=alveolar, speaker class=female"). Needed: a typed pattern query (node type + property predicates + edge-pattern, with aggregation: count / sum / histogram / quantile) over graph files, exposed as a ZSEIQuery variant (`GraphQuery`) and a graph-mcp tool.
- **G2 No index over graph-file nodes.** Every query is a linear scan of up to 15 MB JSON per shard. Needed: a per-container sidecar index (node_type → ids, (type, name) → ids, property-value inverted index, edge adjacency lists, per-edge-class CSR) written at record time and invalidated on update; mmap/columnar form for large containers.
- **G3 Context cells are implicit.** The vowel × neighbour-place × stress × sex cells live only inside my scripts. Needed: materialised `ContextCell` nodes (phone, left class, right class, stress, word position, phrase position, speaker class) with `InContext` edges from tokens and cached aggregate Descriptors (n, mean/var, histogram) — so a fit is a graph aggregation and the cells are inspectable, rankable, and hit-counted.
- **G4 Graph file format.** 38 + 8 shards of JSON arrays (15–60 MB each) are parsed in full per query. Needed: columnar/binary node + edge stores per container (or the host's mmap store) with lazy loading; keep JSON as the interchange.
**Fan-out / span-out**
- **G5 No parallel fan-out for fits.** All fitters run on one core, serially, recomputing measurements. Needed: map–reduce over containers/shards on all cores with MERGEABLE summaries (sufficient statistics, fixed-bin histograms or t-digest-style sketches instead of raw value lists, so medians/quantiles merge exactly), resumable per shard, a measurement CACHE (measure once per token, reuse for every fitter: store Measure results as graph properties/Descriptors, keyed by measure spec version).
- **G6 Training is not an orchestrator step.** Doctrine: "Ozone does the work natively — drive mini-projects through /orchestrate; methodologies list PROVIDERS per rule; blueprint steps; failure pauses and resumes". Needed: a `voice-training` methodology (rules: acquire → graph → align → measure → fit per group → gate → install → graph record), each rule requiring providers (graph-mcp, ears-mcp, audio/spss pipelines), executed as a blueprint with step-level span-out context and pause/resume checkpoints.
- **G7 Span-out has no training seeds.** Needed: seeds for a step = the corpus Corpus nodes, the profile node, the previous gate records; span-out then brings (by relation weight) the relevant speakers, recent measurements, held-out declarations, known gaps — as DIGEST context for the LLM steps; the numeric work itself uses the analytic reader (G1/G2).
- **G8 Two readers, one graph.** `digest_graph` (LLM context, budgeted) and the training reader (analytic, complete) must be separate, named, and both fed by the same index. Capture the rule: LLM steps see digests; numeric steps see aggregates; neither samples silently.
- **G9 New edge types must be classified.** `InContext`, `Realises`, `MeasuredIn`, `DerivedFrom`, `HeldOut`, `Variant` need entries (prefix families cover some; verify each in `classify`).
**Per profile**
- **G10 Profiles are scattered.** Voice profiles (`zsei_data/voice/profiles`, `profile_containers.json`), class baselines (`baseline_graph.py` Profile/Descriptor), RE target profiles (RETarget), language profiles (`/lexicon/profile`), species/category profiles (sound taxonomy), speaker classes — five unrelated shapes. Needed: ONE Profile node type (kind: voice | speaker-class | language | species | instrument | environment | device/RE-target | reader), with edges `DerivedFrom → Corpus/Speaker set`, `HasDescriptor → Descriptor`, `HasTable → fitted group tables`, `GatedBy → Gate`, `Uses → Lexicon`, `Selects → Profile` (reply picks human profile), and profile-scoped queries ("everything measured for profile X") by traversal.
- **G11 Gates/results not graph entities.** Gate records, WER intervals, sanity reports, validation records live as JSON in `~/ozone-data/voicebox/`. Needed: `Gate`, `Validation`, `Measurement` (with measure spec), `Run` nodes linked to Profile/Table/containers; provenance chain table → containers → recordings.
- **G12 Held-out and exclusion as graph facts.** `split: heldout|train` as node property / `HeldOut` edge on Speaker/Recording; fitters query `split=train` instead of reading exclusion lists from env files.
- **G13 Per-class selection at render time.** The engine reads a baseline by profile NAME; class selection (sex/cluster) must be a profile relation (`Selects`) resolved through the graph; no pooled baseline used for synthesis.
**Per modality / cross-modal**
- **G14 Audio/sound have real extractors; 20 of 27 modalities have honest-stub `Analyze`** and several graphs have ZERO edges (control, electromagnetic, haptic, hyperspectral, network, proteomics, radar, video). Each needs: extractor with typed relationships, native measurement, per-class baselines/profiles, index, aggregate descriptors — the same loop. (PER_MODALITY_FANOUT_GUIDE §3 lists the capture state.)
- **G15 Cross-modal links for speech:** `Recording —Contains→ Word —Mentions→ Lexeme`; `Phone —Realises→ Lexeme phone position`; `Recording —References→ File`; `Recording —OccursDuring→ EEG window` (KaraOne/Sentdex pairs); `Recording —RelatedTo→ SoundClass/Species` (non-speech); `Word —Mentions→ Concept` from the text modality. None exist except Contains/Precedes inside the corpus graph.
- **G16 Non-speech training (species, environments, instruments) needs the same machinery:** call-level `Measure` spans, per-class baselines, per-class profiles, index/aggregates, gates; the animal harvest is paused/partial.
- **G17 EEG/IMU/radar etc.:** generic signal core + span `Measure` + extractors; link to speech/word windows where pairings exist.
**Learning from use (hits)**
- **G18 No hit recording for training cells/tokens.** Needed: when a fit or gate uses a cell/profile/table, record a hit (the keyword/edge-use mechanism) so the graph learns which cells and relations matter; feed `traversal_ml` (MLGuided traversal) with them.
- **G19 ML-guided traversal for training queries:** use `Traverse` `MLGuided` to prioritise cells with most evidence/least coverage (active data acquisition: which context cells are thin → which corpus to fetch next).
**Operational**
- **G20 Pause/resume and checkpoints for long steps** (alignment of 100 h, SPSS training): step-level checkpoints, resumable shards, failure pauses (doctrine) — scripts have partial resume (`remeasure_baselines`, `run_fit_all.sh` skip-if-exists).
- **G21 Review gate throughput:** each tool call waits for an agent decision; long campaigns issue hundreds. Needed: a standing, auditable decision scope for a declared campaign (operator-approved scope, per-call logging) — operator decision.
- **G22 Scoping:** doctrine says graphs are project/workspace-scoped; corpora/profiles must be created under the right scope and their visibility to fan-out limited accordingly (global vs project).
- **G23 UI/graph visualisation at scale:** show cells/aggregates, never 3 M raw nodes.
- **G24 The doc ↔ code contract:** a test that proves a training reader and `digest_graph` see the same graph (counts per type/edge), run per container at record time.

## 5. STATE CHECKLIST (everything, as of 2026-11-25) — ✔ done+verified · ✎ edited, not exercised · ◻ captured, not started · ✘ rejected/superseded
### Data & graph
✔ LibriSpeech dev-clean, dev-other, test-clean, test-other, train-clean-100 on disk (md5-verified from the OpenSLR listing); 36,962 + 2,703 utterances, 397 speakers, sex-balanced.
✔ All five corpora graphed (speech_corpus, speaker-sharded, no cap): containers 51847–51849, 51945–51946, 51949–51950, 51968–51969, 51972–52011 (38 shards, 28,539 recordings, 251 speakers).
✔ dev-clean aligned (own aligner, 2,010 utterances with real Lexicon words) and recorded as 8 aligned shards (51852–51859): 125,305 phone tokens.
◻ dev-other / train-clean-100 / test sets: Lexicon resolve → align → aligned graph (resolve loop was interrupted by the crash).
◻ train-clean-360 / other-500 (disk), VCTK, Common Voice, FLEURS, VoxLingua107; real pronunciations for gap words; non-speech corpora (harvest paused).
### Measurement
✔ `Measure` (audio engine): spans, trajectories (`track`), spectral moments; formants at 10 kHz validated on synthetic ground truth with a realistic glottal source (F1 3.6 %, F2 1.1 %, F3 0.7 %; residual 8–10 % for low-F1 at female pitch); standing check `validate_measure_synth.py`.
✔ Sanity check of measures against published ranges on real aligned speech (`sanity_check_measures.py`): 78/88 in range; findings explained (back-vowel F2 fronting = real; TH span contaminated).
✎ `speech_study` formants moved to the validated path (acoustics-4) — needs rebuild/test; old 16 kHz F1–F3 baselines VOID until re-measured.
### Alignment
✔ own aligner: flat-start EM, tied sub-states (30 ms floor), SIL slot between words; self-test gate 19.0 ms mean / 92.6 % ≤ 50 ms.
✔ STREAMING aligner (features on disk f32, EM streams utterances, items streamed to JSONL): unit-test equivalence with in-memory training; real run on dev-clean: **peak 63 MB resident, identical alignments (2,010/2,010 utterances within one frame, same final log-likelihood −50.1594)**.
✎ hop 5 ms, boundary refinement (`refine`), pronunciation variants (Z7 not started).
### Fits and gates
✔ duration rules fitted from the graph (10 rules); hand table 45.8 % vs fitted tables 79.6 / 55.3 / 54.2 % on a 3-speaker held-out set — all fitted tables REJECTED (and that gate was itself too small: see audit).
✔ group assembly, gate with paired-bootstrap interval and per-sex reporting (edited), whole-test-corpus held-out declared (✎ command in `run_fit_all.sh`, not yet run).
✎ fitters (trajectories, consonants, source, reductions, variation, speaker classes) on the streaming driver; `gate_group.py`; `run_fit_all.sh`; `calibrate_source.py`.
◻ run any of the above on all data.
### Engine / renderers
✔ voice pipeline (formant engine): builds, 20 tests; V1–V4 stages ON; loaders for fitted tables / transitions / F0 model / consonants (✎ not exercised); hand parameters remain the default.
✔ own vocoder (`shared/vocoder.rs`) + SPSS core (`shared/spss.rs`) + `general/spss` pipeline: build, 22 tests incl. vocoder round-trip gate (synthetic) and banded MLPG/tree tests.
◻ SPSS Train on aligned graphs; vocoder round-trip on REAL speech; held-out WER vs formant engine.
### Lexicon
✔ per-language graph-native Lexicon; English CMUdict; unknown words captured natively; gap record (710 words).
✔ (edited, builds) alternates kept (`alternates.tsv`, `variants()`, `/lexicon/resolve` returns `variants`) — re-import needed to populate.
◻ aligner over pronunciation variants; Lexicon timing graph (`lexicon_timing` extractor exists); Word→Lexeme links.
### Tools / host
✔ graph-mcp (+ shard/no-cap, `speech_corpus`, `lexicon_timing`, `phone_profile`, `phone_profile_export`), ears-mcp (`voice_render` with `avb_off`, `Measure`-based tools, `lexicon_phones` + classes), android-mcp OTG tools, host supervisor OTG-aware; USB xHCI resume fault diagnosed (rebind/cold boot).
◻ re-mcp R1–R10 (profiles/probes/findings) not edited; phone USB data path not detected (cable/phone).
◻ vault unlock path for the host (operator session) — judgments blocked; key stored by operator.
### Docs
✔ ledgers: V1–V11, W1–W10, X1–X14, Y1–Y17, Z (bias), this document; registries; CHECKLIST entries; memory notes (never-cap, no letter-to-sound).

## 6. TO-DO LIST (ordered by dependency; every item is captured; none is dropped)
**A. Foundations for graph-native work**
1. Specify and add the node-level graph query primitive (G1) and the per-container index sidecar (G2) with aggregation (count/sum/histogram/quantile); expose as `ZSEIQuery::GraphQuery` + graph-mcp `graph_query`; classify new edge types (G9).
2. Materialise context cells (G3) and cached aggregate Descriptors for the aligned corpora; record hits when used (G18).
3. Introduce the unified Profile node (G10), Gate/Validation/Measurement/Run nodes (G11), `split` marking (G12) and the profile `Selects` relation (G13); migrate existing profiles/baselines/RETargets into it without losing data.
4. Measurement cache: store `Measure` outputs (spec-versioned) as Descriptors on tokens/cells so measurements run once.
**B. Fan-out**
5. Map–reduce runner over containers with mergeable sketches on all cores, resumable, checkpointed (G5, G20); port every fitter to it.
6. `voice-training` methodology + blueprint steps through the orchestrator with span-out seeds (G6, G7); decide the standing review scope for the campaign (G21).
**C. Data and alignment (unblocked now)**
7. Resolve Lexicon words for dev-other, train-clean-100, test sets (reviews); record gap words; re-import Lexicons to populate alternates; restart host.
8. Align dev-other + train-clean-100 + dev-clean (streaming, hop 10 then 5, refine), pronunciation variants (Z7); graph the aligned shards; keep held-out = test-clean + test-other + 3 dev speakers.
9. Re-measure baselines (all windows, per speaker/sex/corpus, validated formants) → class profiles → baseline files; void the old F1–F3 baselines.
10. Run `bias_audit.py` and `sanity_check_measures.py` on every corpus; archive reports as graph Validation nodes.
**D. Fits, gates, renderers**
11. `run_fit_all.sh` per class; per-group gates with intervals; install winners; write profiles/tables to the graph; `wer_by_phone.py`.
12. SPSS `Train` on all aligned graphs per speaker class; vocoder real-speech round trip; held-out WER vs formant engine; operator decision on default.
13. Second ASR ruler (verified model download); report both.
**E. All modalities and cross-modal**
14. Same loop for non-speech: harvest resume, call-level Measure, per-class baselines/profiles, gates (G16); species/instrument/environment profiles under the unified Profile type.
15. Cross-modal edges for speech (G15): Word→Lexeme, Phone→Lexeme position, Recording↔EEG windows (KaraOne/Sentdex), text-modality concepts; run stage-4b style passes and `graph_crosslink`.
16. Extractors with relationships for the zero-edge graphs and the 20 stub-Analyze modalities (G14); generic signal core (G17).
**F. Ops and the rest**
17. RE/phone: re-mcp R1–R10, profile for the phone, access path (cable/phone), USB health probe (Y14), sleep hook for the xHCI fault.
18. Vault unlock path for the host; judgments; reverts at end of campaign (sweep switches, backups, `attach_tmp`); release file claims; v3 presentation; Piper comparison from graph rows (Y13).
19. UI aggregate views (G23); scoping review (G22); doc↔code consistency test (G24).
