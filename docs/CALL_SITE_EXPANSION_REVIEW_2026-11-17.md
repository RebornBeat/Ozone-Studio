# Call-site expansion review — where static logic can become judgment (or learned), where it must stay static (2026-11-17)

> **STATE NOTE 2026-12-01 (later):** the "NEEDS SITE" rows 39, 40, 41, 42, 43, 45, 46, 47, 48, 51, 53, 55, 57, 59, 60, 62, 63, 64 are BUILT (see the §A BUILT section at the end; rows 87–117 continue the numbering). Rows that say text / audio / chemistry / EEG have "no model-call site" are stale: audio, chemistry, EEG, hyperspectral, haptic, thermal, IMU, CAD, BCI, biology now have judgement sites.

Operator: "review if call-site expansions identify where it is applicable and where call-site intelligence can expand and improve vs static". METHOD: grep inventory of static classification tables, numeric thresholds, word lists and substring heuristics in `src/` and `assets/pipelines/`, each triaged against the doctrines (judgments are yes/no via strength-N; no self-reported confidence; graph first, keyword on top; hits feed ML; review-before-judge; no stoplist reliance). This is inventory v1 — re-run the greps to extend it; every adopted expansion follows ZERO_SHOT_EXPANSION_GUIDE §6 (registry row, drift test, methodology, fan-out check).

## A. Strong candidates (evidence)
| # | Where | What is static today | Why it should change | Proposed |
|---|---|---|---|---|
| 1 | `zsei/search.rs:57`, `orchestrator/request_terms.rs:11`, `modalities/text/main.rs:4229`, `modalities/math/main.rs:1601` | FOUR separate English STOPWORD lists | keyword doctrine says no stoplist reliance; English-only; four copies drift | word class + frequency from the native Lexicon (graph data, per language) |
| 2 | `consciousness/store.rs:~760-812` (documented in code as a HEURISTIC scorer, separate from the jurisdiction gate and the meta decision review; toggle `ethical_system_enabled`) | fallback ethics "score": start 1.0, −0.1 per sensitive substring, `>= 0.7` ⇒ proceed | a NUMERIC score decides proceed/decline from keyword substrings — contradicts "no self-reported confidence / yes-no via strength-N" | verify when this path runs; replace with the decision-review call site (it exists for the model path) — static only as an explicitly labelled floor |
| 3 | `orchestrator/graph_fanout.rs:46-53`, `orchestrator/span_out.rs:109-112` | relation/edge-class weights 0.95 … 0.35 as constants | `zsei_data/edge_use_stats.json` already COUNTS real edge use (`keyword_program.rs:558`) | derive priors from observed use (hits), keep constants only as the cold-start prior |
| 4 | `orchestrator/amt.rs:3963` vs `orchestrator/mod.rs:546` | prune threshold `total_score < 0.15` (comment said `< 0.2` — COMMENT RECONCILED 2026-11-17) | two numbers for one rule; score components are model-free constants | reconcile now; then judge "should this branch be pruned?" yes/no with evidence, hits-tuned |
| 5 | `orchestrator/stages.rs:1565` | blueprint reuse only when match score `>= 0.95` | a similarity constant gates plan reuse | judge "is this plan the right one for this request?" over the candidate + its fit evidence (strength-N), keep 0.95 as pre-filter |
| 6 | `orchestrator/actors.rs:261-267` | tool-failure detection by static message prefixes/markers (`MCP_FAILURE_PREFIXES`, `MCP_EXPECTED_REFUSAL_MARKERS`) | string matching of error text; every new tool message style breaks it | classify a tool outcome by judgment with the recorded outcome as evidence; hits learn the new styles |
| 7 | `model_windows.rs:143` and `assets/pipelines/general/prompt/main.rs:519` | duplicated `NON_CHAT_ID_MARKERS` (name-fragment based: embed/rerank/whisper/tts…) | two copies drift (already noted in REVIEW_ALIGNMENT B4); catalogue carries an architecture/modality field | use the catalogue's own `architecture` data; judgment only for unknown ids |
| 8 | `consciousness/assistant.rs:50,78`, `consciousness/review.rs:199,288,338`, `orchestrator/awaiting.rs:30-31`, `ripple_class.rs:194` | fixed intervals / minima (1800 s, cascade 3, aging 3600 s, sample 3, 24 h window, backoff 15 s–30 min, catch-up 60 s) | operational constants chosen once | keep as safety floors; let the loops' own change detection + hits tune the effective values; expose as config |
| 9 | `orchestrator/ripple_class.rs:66-150` | the ripple CLASSIFICATION table (type lists → category/meta) | static table decides which events wake the loops | keep (deterministic routing, echo safety) but make the table data in the graph so new container types classify by their relationships; judgment only for types not in the table |
| 10 | `orchestrator/method_graph.rs:37` | `MIN_NAME_CHARS = 12` for a methodology name to count as a reference | one constant gates graph wiring | evidence-based (the wiring evidence report) rather than fixed |
| 11 | `consciousness/voice_loop.rs` (mine) | profile keywords from numeric thresholds (`rate < 0.9` ⇒ "slow" …), state words from valence/arousal thresholds, 120 s gap | I added static logic where the doctrine wants intelligence | keywords for a profile: generated through the keyword program (validated one by one); state words: from the Lexicon/emotion graph; gap: config + hits |
| 12 | `assets/pipelines/general/voice/avb.rs`, `frontend.rs` (mine) | letter-to-sound table, function-word list, accent/declination constants, emotion→parameter mapping | static prosody and pronunciation | Lexicon (graph) + `phrase_prosody` / `lexeme_pronunciation` call sites; mapping becomes a tool whose result is evidence for the existing selection call |
| 13 | `orchestrator/*` — 86 `.contains("…")` substring heuristics | unreviewed | each is a spelling/phrase match standing in for a judgment | triage list to be produced file by file (inventory v2) |
| 14 | `tools/graph-mcp/crosslink.mjs` (2026-11-22) | exact normalised-name match between two graphs (+ a generic-word list) | a shared name is neither necessary nor sufficient: "U1" vs "IC1", "MH1" vs "mounting hole 1", and a handle shared by several nodes gives a cross-product (observed live: 100 links over 82 handles) | `crosslink_pair` call site: given the two nodes WITH their graph context (type, neighbours, properties), is this the same real thing? yes/no, strength-N; exact match stays the pre-filter and the evidence shown; no score |
| 15 | `tools/security-mcp/download_check.mjs` (2026-11-22) | active-content byte patterns (script/JS/macro markers), extension→type table, ratio/size caps | markers fire on benign docs (a PDF with a form script) and miss obfuscated ones; "is this nested archive expected for this dataset?" is context (the manifest/source says so) | `download_active_content` call site: a yes/no over the flagged excerpt + the declared source/licence record; verdict is only ever ADDITIVE to a block (asymmetric gate: no evidence = no removal; the model can raise a finding, never wave through a failed hard check) |
| 16 | `tools/graph-mcp/extractors/mathdoc.py` `latex_to_py` subset (2026-11-22) | a fixed subset converter; everything else → `Unparsed` | sums/integrals/inequalities are common in real LaTeX | `latex_statement_parse` call site proposes a sympy form for an Unparsed line; accepted only when a CHECK passes (sympy round-trips and the symbols match the original), confirmed by strength-N; failures stay `Unparsed` with the reason |
| 17 | `ui/src/viewers/geom/gerber.ts` `layerNameFor` (2026-11-22) | extension table + %TF.FileFunction | vendor-specific extensions (.gbr with no attribute) become "Unknown" | `gerber_layer_function` judgment over the file's own content (apertures used, polarity, extents vs the other layers) — low value, record only |
| 18 | `src/lexicon.rs` `is_function_word` fallback list (2026-11-22) | static English list when no shard | only a fallback; the shard is the intended source | no call site: install the language shard (data) instead |
| 19 | reviewer description for binary payloads | size+hash marker only | a reviewer cannot judge "what is this image" | NOT a call site: run the image modality's own art_study/zones first and describe from its graph (decision pending: the review runs before the graph exists) |
| 20 | `src/grpc/mod.rs` review-verdict cache (2026-11-22) | TTL + exact-key cache of CLEAN allows | none: caching is mechanical efficiency, and only clean allows are cached | keep mechanical (§B) |
| 21 | corpus discovery by keyword search of category names (2026-11-23) | keyword match on names (seal → Seattle, bat → alarm clocks) | wrong collections; speech ABOUT animals mistaken for animal sounds | `corpus_category_relevance`: traverse the category GRAPH from known roots; yes/no strength-N on (path + sample members): real recordings of class X? |
| 22 | assigning a clip to a taxonomy class | the category it was found in | the category is provenance, not identity | `sound_class_assignment` (yes/no per candidate class; unknown allowed) and later the native detector |
| 23 | finding corpora for a class with none known | a hand-made search term list | misses differently named collections | `corpus_discovery_assist`: propose roots, a listing confirms existence |
| 24 | baseline outliers (octave-error ranges, music under speech) | fixed deviation thresholds in the continuity filter | a threshold cannot tell a different sound from natural variation | `baseline_outlier_review` (unanimity + evidence to remove; keep+flag when unsure) |
| 25 | how a prompt in another language is handled | none yet | native / pivot / both is a judgment per prompt and a setting | `prompt_language_handling` (see BASELINE_V2_LANGUAGE_REPLY...) |
| 26 | `voice/duration.rs` rule constants (MIN_FRAC_VOWEL 0.45, R_PHRASE_FINAL_VOWEL 1.40 …) (2026-11-24) | initial values from rule STRUCTURE (Klatt), never fitted | they are a measurement, not a judgment: FIT per rule from human aligned durations (own aligner, V5) per language; statics stay only as cold start and are replaced by the fitted table through the WER+distance gate. Which rule APPLIES to a boundary (is this a phrase end? a cluster?) is a judgment only where punctuation/structure is absent |
| 27 | `voice/avb.rs` pause placement (after >=3 content words / before a function word) (2026-11-24) | fixed word-count rule | "is there a phrase boundary between these two words?" over the text span (yes/no, strength-N, zero-shot) for unpunctuated text; the SHARE and LENGTH come from the baseline distribution (already data) |
| 28 | `voice/ipa.rs` unknown-symbol approximations (`note_approx`) (2026-11-24) | hand mapping of modifiers/unknown IPA to nearest rendered unit | "which rendered unit is nearest in articulatory terms and is the approximation acceptable?" yes/no per unknown symbol (reported, never silent); the answer is recorded in the Lexicon, not recomputed |
| 29 | `src/lexicon.rs::segment` longest-match CJK segmentation (2026-11-24) | greedy longest match, max 8 chars | when two parses are both in the Lexicon the greedy one wins silently: ambiguous parses go to a yes/no judgment ("is this word boundary right in context?") with both parses shown; unmatched spans reported (already) |
| 30 | `voice/ipa.rs` tone letters / digits -> pitch contour (2026-11-24) | fixed level table (1-5) | language-specific realisation: learn the contour per tone class from LID-identified, aligned human audio of that language (rules per language only after identification); static table = cold start |
| 31 | `voice/variation.rs` quantile clamp p10-p90 (2026-11-24) | fixed clamp | KEEP static (statistical definition of the spread); the profile/partition chosen for the baseline is the judgment (which speaker class? which language?) |
| 32 | stage switches `OZONE_AVB_OFF` (dur/pause/range/vary/tone/nasal) (2026-11-24) | operator test flags | KEEP static (ablation only). RULING 2026-11-24: an ablation showing no effect on 61 sentences with unfitted constants is NOT grounds to drop a stage; stages stay ON until fitted and tested on human data |

## B. Where static is CORRECT (do not replace)
Security and policy surfaces: the strict-session `PROTECTED` route list (`grpc/mod.rs:701`), vault constants (`vault.rs`), `JURISDICTION_EU_MEMBER_CODES`, `PAID_PROVIDERS`/`PAID_ENDPOINT_HOSTS`, schema/relationship vocabularies (`semantic_relations.rs`, `graph_fanout_edge_names.rs` — names, not decisions), file-size/protocol limits (`network/mod.rs`, `history/mod.rs` chunk sizes), PAIRING_TTL. A judgment must never decide an access-control list.

## C. Already call sites (keep, and extend with the context they lack)
rule gate, methodology relevance, capability necessity, `capability_provider_match` (#22), `voice_profile_select` (#23), `resume_resimulation` (#24), consciousness/jurisdiction reviews, keyword validation, AMT branch discovery, blueprint, simulation. Context gaps found: `voice_profile_select` lacked the linguistic Voice Identity (fixed 2026-11-17); the loops' prompts include their own transport events (I-Loop input inflation — open); the Stage 3 gather pulls unrelated security methodologies (open).

## D. Next
1. Fix #4 (comment/threshold mismatch) and verify #2's reachability immediately. 2. Lexicon → replace the four STOPWORD lists (#1). 3. Edge priors from `edge_use_stats` (#3). 4. Inventory v2 for #13. 5. Each adopted expansion: registry §, drift test, methodology draft, fan-out check, live observation.

## §A addendum 2026-11-25 (CC) — exact-match identity rules found in the K17 emission pass
Static string equality was standing in for IDENTITY judgements (SMILES, gene symbols, species names, drug names, CIDR, code symbols). Deterministic identity replaces it where one exists (molecular-graph isomorphism — done; canonical CIDR — done); where equivalence is a JUDGEMENT (synonyms, tautomers/salts, ambiguous names) a yes/no strength-N review call site writes the equivalence edge. Full design + per-rule verdicts: docs/IDENTITY_HUBS_AND_EXACT_MATCH_REVIEW_2026-11-25.md (I1–I8).

## §A addendum 2026-11-26 (CC): every edit of 2026-11-26 reviewed for "is a static rule standing in for a judgement?"
Rows continue the table numbering. Verdicts:
- **CALL SITE ADDED:** a yes/no strength-N site now exists.
- **NEEDS SITE:** a site is to be added; it is an EDIT.
- **KEEP STATIC:** a definition or measurement, not a judgement.

| # | edit (file) | static rule | verdict |
|---|---|---|---|
| 33 | E1 review_evidence_flags.py | F5 IQR fence, F10 3 × median gate, F13 motif difference, F8 imbalance, isomer undecided | CALL SITE ADDED: 6 judge sites. The fences only NOMINATE |
| 34 | judge_relationships.py | SimilarTo nomination by k nearest | CALL SITE ADDED: `relationship_judgement`. KEEP STATIC: k (search breadth, stated) |
| 35 | similarity.rs (Tanimoto / Jaccard of fingerprints, k-mers, shingles) | set similarity | KEEP STATIC: a measurement; the judge decides |
| 36 | identity I8b (name without id) | equal normalized name → candidate | CALL SITE ADDED: `identity_equivalence` (YES only merges) |
| 37 | I2b cis/trans; a mark on a ring closure → undecided | — | KEEP STATIC: the SMILES specification. Undecided goes to `isomer_review` + a capability gap |
| 38 | Cinema `closer_than_chance` (95 % order-statistic interval) | interval vs chance median | KEEP STATIC: a statistical decision with a stated level (it replaced the 0.7 constant) |
| 39 | IMU tie handling (exact tie → all axes; ratio reported) | — | NEEDS SITE (low priority): "is this window's dominant axis meaningful?" for near-ties, using the ratio as evidence |
| 40 | `.pdb` → proteomics (operator 2026-11-26) | routing by extension | KEEP STATIC: an operator decision. **NEEDS SITE:** a content sniff (protein vs small molecule) with a yes/no only when the content is ambiguous (ligand-only PDB files) |
| 41 | `.cif` read as text (collision) | routing | NEEDS SITE: an `_atom_site` content sniff; a yes/no only if ambiguous |
| 42 | route table `awaiting_extractor` | no extractor → gap | KEEP STATIC (fact). The tool-creation closure takes the gap: **NEEDS SITE** "is creating an extractor for format X needed now?" (capability necessity, an existing site family) |
| 43 | CAD weld tolerance 1e-7 × diagonal; closedness | numeric tolerance | KEEP STATIC (stated numeric tolerance). An open shell is a fact; "is this an intended open surface or a modelling error?" **NEEDS SITE** |
| 44 | contact cutoff 8 Å, sequence separation ≥ 3 | definition | KEEP STATIC: the standard contact definition, stated |
| 45 | chemistry bond inference 1.2 × covalent radii (chem.py) | heuristic bond | KEEP STATIC (stated heuristic), with **NEEDS SITE** for borderline distances (1.1–1.3 ×): "is this a bond?" |
| 46 | BCI published indices only | — | KEEP STATIC (published formulas). Cognitive-state CLAIMS (fatigue, flow) need a site **plus** labelled data: NEEDS SITE + DATA |
| 47 | haptic KNN material = nearest Ra | nearest by one measure | **NEEDS SITE:** "is this surface the reference material?", with |ΔRa| and the spectra as evidence |
| 48 | hyperspectral RX threshold mean + σ·k (k = rx_sigma default 3) | fixed σ multiple | NEEDS SITE (anomaly → review); the threshold only nominates |
| 49 | radar CFAR pfa, thermal region min_pixels | detector parameters | KEEP STATIC (detection definitions, caller-settable); detections → `track_association` once CAP-track exists |
| 50 | geo GPX / KML → GeoJSON; geodesic fallback (haversine when Vincenty fails) | numeric method | KEEP STATIC (method stated, fallbacks counted) |
| 51 | EDF annotations as events (Custom type) | — | KEEP STATIC (file facts). "What event type is this annotation text?" **NEEDS SITE** (annotation → EventType classification) |
| 52 | decision_gate canned ethics (binary path) | constant scores | Already replaced host-side by `decision_review` (a model). **EDIT:** the binary should refuse and name the host path |
| 53 | grn `hub` top-5 (removed) | fixed count | REMOVED. "Is this gene a regulatory hub?" **NEEDS SITE**, with degree distribution evidence |
| 54 | sigseries sampling rate | invented default (removed) | REMOVED. A missing rate is an error, never a judgement |
| 55 | text co-occurrence ≥ 2 sentences → RelatesTo | count threshold | **NEEDS SITE** (an entity relation is a judgement); the count only nominates → `relationship_judgement` |
| 56 | KML Placemark geometry choice / GPX segments | parse rules | KEEP STATIC (format specification) |
| 57 | pcb.py / kicad.rs decoupling candidates (100 nF-class C* → nearest U* pad on the same non-ground net, distance_mm) | name / value / nearest rule | the distance is a MEASUREMENT (KEEP); "does this capacitor decouple this IC?" is a judgement: **NEEDS SITE**; until then the `Supports{decoupling}` edge is a NOMINATION and must say so (2026-11-30 review) |
| 58 | phylo_graph.py / newick.rs genus = first token of a tip label; monophyly by the one-cut rule | naming convention; tree fact | KEEP STATIC: the convention is stated, monophyly is a fact of the tree. Single-tip genera kept (flagged singleton), never dropped |
| 59 | grn_graph.py / grn.rs sign from a value or a sign word (activation / repression lexicon); other labels → sign unknown | lexicon | KEEP STATIC for numeric signs and exact sign words (file facts); a free-text label → sign is a judgement: **NEEDS SITE** (unknown stays unknown, never guessed) |
| 60 | sigseries.py / signal_windows.rs CorrelatesWith when |r| ≥ 0.5 of per-window power | threshold | r is a MEASUREMENT (KEEP); the 0.5 cut only NOMINATES: **NEEDS SITE** "are these channels functionally related?" (the legacy rule, stated) |
| 61 | `.npz` routed by its members (`data` member → graph tool signal; other layouts → awaiting_extractor with the member list) | content check | KEEP STATIC: a file fact (member names). Decided 2026-11-30 under the operator's "you decide on all open": prevents a failing extractor retried forever |
| 62 | audio chords_from_chroma: the best triad template when Pearson r > 0.6, else "N" (ported from music_study.py) | template threshold | r is a MEASUREMENT (KEEP); the 0.6 cut is a JUDGEMENT on scale-free evidence: a pitchless click train gave "B" (2026-11-30 test). **NEEDS SITE** "is this segment a chord, and which?" with the chroma, its contrast and the key evidence; plus a measurement check of the chroma bin-density bias. The test is left failing until decided |
| 63 | thermal ComputeTileZones (11-27 port, d78982d): tile class = tercile of the tile means of THIS field; 4-connected same-class zones; a detail < 0.5 % of tiles (min 2) is PartOf its most-shared neighbour | relative classes; size cut | terciles and connectivity are MEASUREMENTS (KEEP, stated as relative). The 0.5 % detail merge is a judgement ("is this zone a detail of that one?"): **NEEDS SITE** |
| 64 | audio sections_from_chroma (11-27 port, 185af3e): boundary = local peak of chroma novelty (1 − Pearson r of the 4 s windows either side) > 0.25, peaks more than one window apart | threshold | novelty is a MEASUREMENT (KEEP); the 0.25 cut and peak choice NOMINATE: **NEEDS SITE** "is this a section boundary?" (same scale-free caveat as row 62) |
| 65 | text cue lexicon (Contrasts / Causes / Elaborates / Supports / Follows / Conditions by an opening connective), definition patterns, citation patterns (structure.rs 11-27 = LEGACY comparison only; text.py legacy) | English lexicon + regexes | NOT on the designed path: the text graph's relations come from the CALL SITES (text_sentence_relationships). KEEP only as the recorded legacy comparison; citations / doi / URLs are format patterns (KEEP STATIC) |
| 66 | geospatial NearTo: every location / region to its NEAREST other one (geodesic) | nearest-1 | the distance is a MEASUREMENT; "nearest" is a stated structural relation (KEEP STATIC, like row 34's k). Whether two places are RELATED is the judgement: via `relationship_judgement` (row 34), not this edge |
| 67 | geospatial OSM reader (7e5b7d2): a closed way is a Polygon when AREA-tagged (the OSM area convention list) | format convention | KEEP STATIC (OSM's own documented convention, listed in osm.rs) |
| 68 | expression study (2d19b66): complete-probe analysis (probes with missing values excluded, counted and listed; median fill removed) | inclusion rule | KEEP STATIC (no invented data). Gap: imputation, if ever wanted, is a method choice for the operator, not a default |
| 69 | non-walk graph jobs' nested call sites (graph_on_link → modality pipeline → pipeline 9 spawned directly): use the base [models] config, NOT the meta_fallback chain (claude-code → bitnet → openrouter/free). Found live 2026-11-30: text_sentence_list on a linked note went to OpenRouter with no key in env | ROUTING, not a rule | **OPEN DECISION (operator).** The failure now pauses and retries (failed_analyze, no null analysis, no fallback model). The designed hook exists (OZONE_MODEL_OVERRIDE_JSON, edit #561, walks only) — whether host jobs get the chain's model is the decision. REVIEW_WATCHDOG §10 |
| 69-D | **DECIDED 2026-11-30 (operator: "you decide on all open")** | — | **Scope (wider than first written):** EVERY modality pipeline's internal call site (walk or not) runs pipeline 9 with the base [models] config, unless the walk names a model (edit #561 sets an override only when model_config is given). Only the host's own call sites walk the user-defined meta_fallback chain (claude-code → bitnet-i2_s → openrouter/free). **Decision:** pipeline call sites go through the SAME chain, by the existing precedent `/judge/yes_no` (a tool server asks the host to run its judgement through the chain, internal token). Pipeline 9, with no per-call and no per-walk override, sends the call to a host route that runs `metered_execute_resilient` for the call site (its name passed, which also closes L13's missing site label). **No-recursion rule (corrected after reading metered_execute_resilient_inner: the primary attempt may carry NO override):** the host sets `OZONE_PROMPT_DIRECT=1` only on its own pipeline-9 spawns; a nested spawn (modality pipeline → pipeline 9) inherits the modality process env, which never has it. Pipeline 9 routes to the host chain only when that marker is absent AND no per-call / per-walk override exists. **Which chain (from lib.rs:1228, the existing rule "detached meta work uses meta_fallback; live request-answering uses the user-facing chain"):** a call with a walk trace → the walk's chain (or its named model); a background host job (graph_on_link, loops) → `[models.meta_fallback]` (claude-code → bitnet-i2_s → openrouter/free). Also found: the strength-N vote path (confirm_yes_no_tokens) calls pipeline 9 with a same-call retry only, no chain; its model comes from the per-call / per-site override. Failures pause and retry; no defaults. **Status:** DESIGNED; to be BUILT next (host route + prompt routing + tests), after the on-call start verification. |

## §A addendum 2026-12-01 (CC): every edit of 2026-12-01 reviewed for "is a static rule standing in for a judgement?"
| # | Edit | Rule kind | Verdict |
|---|---|---|---|
| 70 | vault: an ApiKey label must be an env-var name; label == secret refused (S1) | input validation (security) | KEEP STATIC (a format check, no judgement involved) |
| 71 | BitNet chat template + `<\|im_sep\|>` stop (S11 / S11b / S11c) | model wire format | KEEP STATIC (the model's own template from its GGUF; the marker is its end of turn, not a cap) |
| 72 | `parse_yes_no` reads every answer object; disagreement = no vote | parse rule | KEEP STATIC (never pick-first; the judgement stays the model's) |
| 73 | file_link coarse container modality (S5) | type mapping | KEEP STATIC (the host's own enum; the fine name is kept in keywords) |
| 74 | `.gml` → graph tool `network` (T3) | route table | KEEP STATIC (the route table is the designed static nominator; the reader measures) |
| 75 | rejected text candidates → review rows (T2) | capture | NOT A RULE: captures a judgement's NO for review (operator: keep for review) |
| 76 | exclusion label matching `excluded_chain_id` (T5) | identity match | KEEP STATIC (identity, not judgement) |
| 77 | task executor skips amt-loop records (T7) | dispatch rule | KEEP STATIC (a record of inline work is not a prompt) |
| 78 | no time-based kill (T1) | removal of a static limit | REMOVED a static limit (operator ruling); stalls are reported, never judged by a timer |
| 79 | privacy indicator destination classes (S13, captured) | classification | KEEP STATIC (classify_destination + declared provider rows; the operator declares custom endpoints) |
| 80 | PromptInput `exclude_models` carried (T5b) | data plumbing | NOT A RULE: carries the vote's exclusion to the chain |
| 81 | keyword_validate missing-key behaviour (S17, open) | failure handling | DESIGN: pause on a missing key (doctrine), never a static retry loop |
| 82 | card_number detector on utterance IDs (S18, open) | deterministic detector | NOMINATE ONLY: the detector nominates; a false positive is a detector refinement (Luhn / format), the judgement stays with the review |
| 83 | voice confirmation votes captured as site `voice_profile_confirm` (T6) | capture | NOT A RULE: records each vote (prompt, model, raw reply); LIVE-OK 14:15:34 UTC |
| 84 | T4 failed vote re-asked with backoff, never counted as no (shared primitive) | failure handling | NOT A RULE: removes a static "failure = no"; fail-closed kept (no confirmation without real answers) |
| 85 | S20 concurrent votes on a LOCAL voter (BitNet) | dispatch policy | OPERATOR DECISION (high_end profile): sequential for a local voter, or the keep-warm server |
| 86 | S21 tool-call-only model served by openrouter/free | model eligibility | DESIGN: a catalog capability check (plain chat) before a model enters a text chain; not a judgement |

## §A NEEDS SITE rows — BUILT (2026-12-01, E10; EDITED, not compiled)
Rows 39, 40, 41, 42, 43, 45, 46, 47, 48, 51, 53, 55, 57, 59, 60, 62, 63, 64.
- Each is a yes/no strength-N site via `assets/pipelines/shared/judge.rs` (the one vote primitive, T4 backoff), with the measured evidence in the question and a verdict record on the output.
- 55 is labelled on the graph-tool path (its judged form is the text pipeline's own relation sites); 42 joins the existing capability closure.
- Details: NOT_BUILT_REGISTER E10.

## §A rows 87–117 (2026-12-01, EDITED) — see WINDOWS_PER_MODALITY_AND_CALL_SITE_EXPANSION_METHOD_2026-12-01.md §6
87 host span judgements · 88 tool selection + proposal · 89 blueprint branch coverage · 90 graph-first methodology gather · 91 step-time capability identification · 92 text paragraph boundary (Path 3) · 93 sentence correction on meaning · 94 cross-sentence relation validation · 95 coreference mention check · 96 hyperspectral absorption measured · 97 enrichment yes/no · 98 network resilience measured · 99 invented failure labels removed · 100–117 the 18 §Q sites.

## §A rows 122–130 (2026-12-13, CC; EDITED, not compiled, not run on any data)
| # | where | static rule | now |
|---|---|---|---|
| 122 | math `VerifyStep` assumptions | every one "Valid" | scope coverage MEASURED; introduction judged `math:assumption_introduction`; unconfirmed = Uncertain |
| 123 | code `SuggestMethodologies` | substring rules decided, fixed scores | rules NOMINATE; `code:methodology_applies` judges each offered id; no score |
| 124 | text `CreateChunkGraph` sentence type | always Declarative | `text_sentence_type`, offered labels only, absent otherwise |
| 125 | 18 typed pipelines `OnGraphCreated` | state set, nothing inferred | the validated relation call |
| 126 | sound `biotic` | false | absent. NEEDS A TOOL PATH: the EARS sound-event detector hears the audio; a text model cannot. Capability gap, not a call site |
| 127 | sonar `ClassifySignature` | placeholder species / material | absent. NEEDS SITE + DATA: the uncalled `identify_species_from_signatures` needs a measured spectrum (sample rate) and a reference library |
| 128 | haptic `DetectSlip` kind | always translational | Unknown. NEEDS DATA: two shear axes or torque |
| 129 | sonar, radar relation edges | self-loops accepted | KEEP STATIC: a self-loop is rejected |
| 130 | haptic friction, thermal emissivity / background / flux, sonar physics | assumed constants | KEEP STATIC as MEASUREMENTS from the input or graph, absent with the reason otherwise |

Still to do for rows 122–124 (guide §6): drift tests; a live observation of each; rows 126–128 stay open.

## §A rows 131–139 (2026-12-13, today's edits and real-file findings). Recorded only; nothing changed.
| # | where | what is static | verdict | graph-native meaning |
|---|---|---|---|---|
| 131 | CAD `iges.rs` solid loop convention | chosen by "every shared edge walked both ways" | KEEP STATIC (a fact of the file) | faces, loops and edges are not yet graph nodes: they should be, so editing and this check run on the graph |
| 132 | CAD `iges_skin.rs` closed or open | tolerance = 0.2% of the diagonal; up to 1% unpaired segments still counts as closed; neither calibrated nor stated in the output | STATIC, needs calibration and stating | the pairing is an edge relationship that belongs on the graph |
| 133 | hyperspectral `UnmixPixel` `preprocessing` | the caller picks; on real mixtures the derivative ranked the right plastic first far more often | NEEDS SITE or a recorded method per kind of data | the choice and its measured result belong on the graph, found by search for the next spectrum of that kind |
| 134 | kinematics synthetic gait phases | textbook boundaries, now labelled | KNOWLEDGE → graph with source | measured strides (StrideIntervals) should extend it |
| 135 | kinematics de Leva table, Winter lengths | generated table file; sex not stated = mean | KNOWLEDGE → graph with source | same |
| 136 | electromagnetic P.528 / P.1546 wiring | rural, 50% time and locations, horizontal polarisation, default receiver height (stated) | NEEDS SITE: the environment is a judgment from context | P.1546 and de Leva tables are generated source files: flat-to-graph candidates |
| 137 | `shared/source_graph.rs` cuts | sentences, lines, `#` headings, record starts | rules NOMINATE only | this is a second, shallower graph beside each modality's own graph: editing should run on the modality graph |
| 138 | `shared/source_graph.rs` affected parts | whole-word mention | NEEDS SITE: judge which mentions are really affected | affected parts should come from the graph's relationships |
| 139 | source graph storage | JSON files under `graphs/`, not ZSEI containers | NOT graph native | must move into the store so span-out and search reach it |

## §A rows 140–160 (2026-12-14, CC): every static or removed value of this work, reviewed for "make it real". Nothing here is dropped without a row.
| # | where | what was static / removed | made real how | state |
|---|---|---|---|---|
| 140 | dashboard thought stream | two fixed sentences (removed) | the model's insight records | DONE 2026-12-14 |
| 141 | dashboard emotional history | two invented entries (removed) | the recorded emotional history | DONE |
| 142 | dashboard I-loop question | fixed "What can I learn…" (removed) | CORRECTED: the reflection pipeline has the bank (118 questions) and takes them in order; it now records the question asked and the dashboard shows it. NEEDS SITE: pick the question by context rather than in order. The unused five-question list in the host store is a duplicate to reconcile | DONE (display); site OPEN |
| 143 | dashboard current emotion / attention / metrics | canned (removed) | measured store values or absent; "attention" NEEDS SITE | part OPEN |
| 144 | self-awareness level | fixed weights (0.3 / 0.4 / 0.7 + 0.05 per pattern) over a 0.75 self-confidence | report the measured parts (age of last observation, pattern count); any judgment of awareness = yes/no questions, no score | OPEN |
| 145 | SelfModelUpdate::UpdateConfidence | self-reported confidence (removed, operator rule) | none: the rule forbids it | closed |
| 146 | decision gate 0.95 / 0.90 / 0.92 principle literals (pipeline 39 standalone) | constants | the host intercepts 39 with a model review; standalone run still returns literals: make it per-principle strength-N yes/no or refuse standalone | OPEN |
| 147 | decision gate emotional response / experience retrieval / identity alignment | fixed "neutral/engaged", empty retrieval, 0.9 / 0.95 / 0.88 | emotion from emotional_state; experiences by store search; values judged yes/no | OPEN |
| 148 | pre_task_gate substring penalties | substring DECLINE and made-up score | whole-word nomination recorded not_judged; judged by the stage-8 review | DONE; a site for the nominated terms OPEN |
| 149 | decision gate / records confidence fields | numbers restating yes/no | removed (operator rule) | closed |
| 150 | loop stop | silent spin or pause | `loop_pause_judge` site | DONE, no live run |
| 151 | context left out | silent budget stop | read back, `context_left_needed` | DONE, no live run |
| 152 | text document type / language / abstract / contents | fixed or first-match | judged sites | DONE, no live run |
| 153 | sonar sea state / bearing / depth | defaulted `Calm`, 0 | absent; NEEDS source in the file or a site | OPEN |
| 154 | 3D bone tail / length / roll | required, filled | absent when the file states none | closed |
| 155 | blueprint search cut 0.3; spatial nearest-4 | constants | removed (all kept) | closed |
| 156 | IMU step threshold 10.5 m/s²; steps gap 0.3 s | constants | NEEDS SITE or calibration from the recording | OPEN |
| 157 | radar 0.25 m leakage floor; 0.1–0.6 / 0.8–2.5 Hz bands | physiology constants | stated in output; subject-dependent band = site | OPEN |
| 158 | whistle tracker thresholds (sound/tonal.rs) | constants, unproven | calibrate on whole annotated minutes | OPEN |
| 159 | video shot threshold (median + 4 MAD), transition grouping | rule | rule NOMINATES; judge "is this a cut / transition?" | OPEN |
| 160 | code complexity for Java / Go / Kotlin; nominators (email, URL, phone, date) | rules | exact counts stay rules; nominations need a judge before entity edges | OPEN |
| 161 | kinematics link length with several child joints / a mesh or box shape | left empty, candidates recorded | candidates NOMINATED (child distances, shape dimensions); judge "is this link's length X?" | OPEN |
| 162 | DNA GC-skew window size and k-mer k when none is supplied | field left empty | nominate windows / k from the sequence length and type; judge which to compute (several may pass) | OPEN |
| 163 | network host identity behind a shared MAC / a gateway | rule: MAC with one IP is the host's, shared is tagged | judge "is this address the gateway?" with the capture's evidence | OPEN |
| 164 | geospatial feature-level value (population) on a multi-part feature | rule: largest part | judge or a feature node owning its parts (preferred: graph) | OPEN |
| 165 | thermal region typing (what a hot component is) | untyped region | nominate from shape / temperature; judge | OPEN |
| 166 | radar: "is this one body?" (moving echoes within 1 m of each other) and window movement gate (25 mm excursion) | rules, measured on 10 recordings | rule NOMINATES; judge confirms body count and movement per window | OPEN (rule stands until the host judge runs) |
| 167 | math: a fragment the structure parser did not read (unknown command, unreadable character) | parser keeps it (Undefined node / node with the command's arguments) and lists the gap | rule NOMINATES readings by shape (function / decoration / symbol / relation / operator); strength-N judge confirms each, first yes wins; built in judge_fragments (math:unread_fragment), runs when `judge` is set | BUILT; host judge not yet run |
| 168 | math: `\to` / `\rightarrow` (implication, map, tends-to) and a single `|` (divides, absolute-value bar, set-builder) | the rule nominates (implication; divides) and MARKS the node `ambiguous: arrow / bar`; inside a limit bound and after `f :` the arrow is already a map / tends-to | judge_fragments asks the strength-N judge (math:ambiguous_reading) and keeps the rule's reading or takes the other; not judged = rule's reading kept and marked | EDITED, not compiled (needs the host to run) |
