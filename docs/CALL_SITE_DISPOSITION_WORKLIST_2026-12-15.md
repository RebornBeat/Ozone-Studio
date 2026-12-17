# CALL-SITE DISPOSITION WORKLIST (2026-12-15)
PURPOSE: the statics-versus-call-sites review (docs/CALL_SITE_EXPANSION_REVIEW_2026-11-17.md) has 145 numbered rows; this lists, from the document itself, every row whose disposition is not recorded or is still open, so pass 2 decides each one: a JUDGE call site (nominator + strength-N yes/no that sees the real evidence, registered in ZERO_SHOT_CALL_REGISTRY, with a known-answer set) or a STATIC rule kept for a stated reason (a specification, a physical law, an operator decision, a measured definition). Nothing is switched or dropped by this file; it only makes the open work visible. Supersedes nothing; read by the passes (master prompt 3b) and the register.

COUNTS (parsed 2026-12-15): rows 145 | KEEP STATIC 35 | NEEDS SITE rows 25 (18 marked BUILT by the 2026-12-01 state note, 7 OPEN) | built / edited / call site added 13 | NOT BUILT 1 | NO RECORDED DISPOSITION 79

## A. NEEDS SITE and still open (decide and build)
| row | subject | current rule |
|---|---|---|
| 127 | sonar `ClassifySignature` | placeholder species / material |
| 133 | hyperspectral `UnmixPixel` `preprocessing` | the caller picks; on real mixtures the derivative ranked the right plastic first |
| 136 | electromagnetic P.528 / P.1546 wiring | rural, 50% time and locations, horizontal polarisation, default receiver height  |
| 138 | `shared/source_graph.rs` affected parts | whole-word mention |
| 142 | dashboard I-loop question | fixed "What can I learn…" (removed) |
| 143 | dashboard current emotion / attention / metrics | canned (removed) |
| 156 | IMU step threshold 10.5 m/s²; steps gap 0.3 s | constants |

## B. No disposition recorded IN THE ROW (decide: judge, or keep static with the reason)
CAUTION: this means no status word in the row itself. Rows 1-30 are the Section A candidate table and the review's later sections (C 'already call sites', the BUILT addenda of 2026-12-01 and after) may record what became of them; the pass-2 job is to read each row against those sections and WRITE the disposition into the row, so a row never again needs a search to be understood. The count of 79 is therefore an upper bound on what is undecided.
| row | subject | current rule |
|---|---|---|
| 1 | `zsei/search.rs:57`, `orchestrator/request_terms.rs:11`, `modalities/text/main.rs:4229`, `modal | FOUR separate English STOPWORD lists |
| 2 | `consciousness/store.rs:~760-812` (documented in code as a HEURISTIC scorer, separate from the  | fallback ethics "score": start 1.0, −0.1 per sensitive substring, `>= 0.7` ⇒ pro |
| 3 | `orchestrator/graph_fanout.rs:46-53`, `orchestrator/span_out.rs:109-112` | relation/edge-class weights 0.95 … 0.35 as constants |
| 4 | `orchestrator/amt.rs:3963` vs `orchestrator/mod.rs:546` | prune threshold `total_score < 0.15` (comment said `< 0.2` — COMMENT RECONCILED  |
| 5 | `orchestrator/stages.rs:1565` | blueprint reuse only when match score `>= 0.95` |
| 6 | `orchestrator/actors.rs:261-267` | tool-failure detection by static message prefixes/markers (`MCP_FAILURE_PREFIXES |
| 7 | `model_windows.rs:143` and `assets/pipelines/general/prompt/main.rs:519` | duplicated `NON_CHAT_ID_MARKERS` (name-fragment based: embed/rerank/whisper/tts… |
| 8 | `consciousness/assistant.rs:50,78`, `consciousness/review.rs:199,288,338`, `orchestrator/awaiti | fixed intervals / minima (1800 s, cascade 3, aging 3600 s, sample 3, 24 h window |
| 9 | `orchestrator/ripple_class.rs:66-150` | the ripple CLASSIFICATION table (type lists → category/meta) |
| 10 | `orchestrator/method_graph.rs:37` | `MIN_NAME_CHARS = 12` for a methodology name to count as a reference |
| 11 | `consciousness/voice_loop.rs` (mine) | profile keywords from numeric thresholds (`rate < 0.9` ⇒ "slow" …), state words  |
| 12 | `assets/pipelines/general/voice/avb.rs`, `frontend.rs` (mine) | letter-to-sound table, function-word list, accent/declination constants, emotion |
| 13 | `orchestrator/*` — 86 `.contains("…")` substring heuristics | unreviewed |
| 14 | `tools/graph-mcp/crosslink.mjs` (2026-11-22) | exact normalised-name match between two graphs (+ a generic-word list) |
| 15 | `tools/security-mcp/download_check.mjs` (2026-11-22) | active-content byte patterns (script/JS/macro markers), extension→type table, ra |
| 16 | `tools/graph-mcp/extractors/mathdoc.py` `latex_to_py` subset (2026-11-22) | a fixed subset converter; everything else → `Unparsed` |
| 17 | `ui/src/viewers/geom/gerber.ts` `layerNameFor` (2026-11-22) | extension table + %TF.FileFunction |
| 18 | `src/lexicon.rs` `is_function_word` fallback list (2026-11-22) | static English list when no shard |
| 19 | reviewer description for binary payloads | size+hash marker only |
| 20 | `src/grpc/mod.rs` review-verdict cache (2026-11-22) | TTL + exact-key cache of CLEAN allows |
| 21 | corpus discovery by keyword search of category names (2026-11-23) | keyword match on names (seal → Seattle, bat → alarm clocks) |
| 22 | assigning a clip to a taxonomy class | the category it was found in |
| 23 | finding corpora for a class with none known | a hand-made search term list |
| 24 | baseline outliers (octave-error ranges, music under speech) | fixed deviation thresholds in the continuity filter |
| 25 | how a prompt in another language is handled | none yet |
| 26 | `voice/duration.rs` rule constants (MIN_FRAC_VOWEL 0.45, R_PHRASE_FINAL_VOWEL 1.40 …) (2026-11- | initial values from rule STRUCTURE (Klatt), never fitted |
| 27 | `voice/avb.rs` pause placement (after >=3 content words / before a function word) (2026-11-24) | fixed word-count rule |
| 28 | `voice/ipa.rs` unknown-symbol approximations (`note_approx`) (2026-11-24) | hand mapping of modifiers/unknown IPA to nearest rendered unit |
| 29 | `src/lexicon.rs::segment` longest-match CJK segmentation (2026-11-24) | greedy longest match, max 8 chars |
| 30 | `voice/ipa.rs` tone letters / digits -> pitch contour (2026-11-24) | fixed level table (1-5) |
| 52 | decision_gate canned ethics (binary path) | constant scores |
| 54 | sigseries sampling rate | invented default (removed) |
| 69 | non-walk graph jobs' nested call sites (graph_on_link → modality pipeline → pipeline 9 spawned  | ROUTING, not a rule |
| 75 | rejected text candidates → review rows (T2) | capture |
| 78 | no time-based kill (T1) | removal of a static limit |
| 80 | PromptInput `exclude_models` carried (T5b) | data plumbing |
| 81 | keyword_validate missing-key behaviour (S17, open) | failure handling |
| 82 | card_number detector on utterance IDs (S18, open) | deterministic detector |
| 83 | voice confirmation votes captured as site `voice_profile_confirm` (T6) | capture |
| 84 | T4 failed vote re-asked with backoff, never counted as no (shared primitive) | failure handling |
| 85 | S20 concurrent votes on a LOCAL voter (BitNet) | dispatch policy |
| 86 | S21 tool-call-only model served by openrouter/free | model eligibility |
| 122 | math `VerifyStep` assumptions | every one "Valid" |
| 123 | code `SuggestMethodologies` | substring rules decided, fixed scores |
| 124 | text `CreateChunkGraph` sentence type | always Declarative |
| 125 | 18 typed pipelines `OnGraphCreated` | state set, nothing inferred |
| 126 | sound `biotic` | false |
| 128 | haptic `DetectSlip` kind | always translational |
| 132 | CAD `iges_skin.rs` closed or open | tolerance = 0.2% of the diagonal; up to 1% unpaired segments still counts as clo |
| 134 | kinematics synthetic gait phases | textbook boundaries, now labelled |
| 135 | kinematics de Leva table, Winter lengths | generated table file; sex not stated = mean |
| 137 | `shared/source_graph.rs` cuts | sentences, lines, `#` headings, record starts |
| 139 | source graph storage | JSON files under `graphs/`, not ZSEI containers |
| 140 | dashboard thought stream | two fixed sentences (removed) |
| 141 | dashboard emotional history | two invented entries (removed) |
| 144 | self-awareness level | fixed weights (0.3 / 0.4 / 0.7 + 0.05 per pattern) over a 0.75 self-confidence |
| 145 | SelfModelUpdate::UpdateConfidence | self-reported confidence (removed, operator rule) |
| 146 | decision gate 0.95 / 0.90 / 0.92 principle literals (pipeline 39 standalone) | constants |
| 147 | decision gate emotional response / experience retrieval / identity alignment | fixed "neutral/engaged", empty retrieval, 0.9 / 0.95 / 0.88 |
| 148 | pre_task_gate substring penalties | substring DECLINE and made-up score |
| 149 | decision gate / records confidence fields | numbers restating yes/no |
| 150 | loop stop | silent spin or pause |
| 151 | context left out | silent budget stop |
| 152 | text document type / language / abstract / contents | fixed or first-match |
| 153 | sonar sea state / bearing / depth | defaulted `Calm`, 0 |
| 154 | 3D bone tail / length / roll | required, filled |
| 155 | blueprint search cut 0.3; spatial nearest-4 | constants |
| 157 | radar 0.25 m leakage floor; 0.1–0.6 / 0.8–2.5 Hz bands | physiology constants |
| 158 | whistle tracker thresholds (sound/tonal.rs) | constants, unproven |
| 159 | video shot threshold (median + 4 MAD), transition grouping | rule |
| 160 | code complexity for Java / Go / Kotlin; nominators (email, URL, phone, date) | rules |
| 161 | kinematics link length with several child joints / a mesh or box shape | left empty, candidates recorded |
| 162 | DNA GC-skew window size and k-mer k when none is supplied | field left empty |
| 163 | network host identity behind a shared MAC / a gateway | rule: MAC with one IP is the host's, shared is tagged |
| 164 | geospatial feature-level value (population) on a multi-part feature | rule: largest part |
| 165 | thermal region typing (what a hot component is) | untyped region |
| 166 | radar: "is this one body?" (moving echoes within 1 m of each other) and window movement gate (2 | rules, measured on 10 recordings |
| 175 | Crippen atom that no table pattern types (metals, charged, hypervalent) | the table |
| 179 | graph_crosslink GENERIC stoplist (body, part, mesh, ...) | static word list that skips a handle as too generic |

## C. How a row is decided (the doctrine, so the decision is the same every time)
- JUDGE when the rule stands in for a judgement about meaning, identity, relevance, similarity or reading of ambiguous content: the rule NOMINATES, a strength-N yes/no vote that SEES the real evidence decides (asymmetric: unanimity to remove, no evidence = no removal), no confidence number, the verdict goes in a ledger, and the site gets a known-answer set measured on the real chain (tools/graph-mcp `judge_measure`; the weakest model too).
- KEEP STATIC when the rule IS the definition: a file-format specification, a physical or mathematical law, a stated operator decision, a measured quantity's formula. The reason is written in the row. A threshold that is a guess about meaning is NOT such a rule: it nominates and a judge decides.
- Never decided by a filename, a date, a count or a word list alone (the stoplist doctrine). Never dropped: a row stays in the worklist until it has a recorded disposition.

## D. UPDATE 2026-12-17: dispositions recorded (edited, not compiled; each checked in the code that day)
Section A is closed: 127 `sonar:signature_match` | 133 `hyperspectral:unmix_preprocessing` | 136 stated environment read, `em:propagation_environment` for words | 138 `<modality>:affected_part` | 142 `reflection:i_loop_question` | 143 attention MEASURED from running / queued tasks, no level | 156 calibrated on the recording (`step_peaks`).
From section B: 52, 146, 147, 149 BUILT (decision gate voted per principle, `decision_gate:violates` / `:respects`; emotion and identity scores absent) | 124 BUILT earlier (`sentence_type` is optional and classified by the `text_sentence_type` call) | 140, 141, 145 DONE (removed; absent) | 144 DONE (awareness level absent) | 153 DONE (`SeaState` defaults to Unknown).

## E. UPDATE 2026-12-17 (evening): every remaining section B row has a disposition
BASIS. "read" = the code was read on 2026-12-17 for this decision. "row" = the decision is taken from what the row and the review document already record; the code was not re-read for it. Nothing here is compiled or run.

| rows | disposition | basis |
|---|---|---|
| 2 | DONE: substrings only nominate, no score (2026-12-14) | read |
| 4 | BUILT: `amt:branch_prune`, the score nominates, unanimous YES to remove | read |
| 5 | BUILT: `blueprint:reuse`, keyword overlap orders candidates, a judge confirms the plan fits the request | read |
| 6 | BUILT: refusal-looking wording no longer drops a failure; raised for review with the match named; only a declared `refused: true` is skipped | read |
| 7, 86 | BUILT: output modality READ from the provider catalog; name fragments only for guard / classifier kinds and ids the catalog does not know | read |
| 10 | BUILT: `methodology:short_name_reference` | read |
| 14 | DONE: handle match nominates, host judge decides (call site 174) | read |
| 179 | BUILT: the generic-word list no longer filters handles | read |
| 161 | BUILT: `kinematics:link_length` | read |
| 139 | BUILT: source graphs registered as containers, linked to their file's graph (a source graph whose file has no completed graph yet waits for it) | read |
| 164 | BUILT: `FeatureNode` owning the parts of a multi-part feature | read |
| 132 | STATED in the failure message; the 0.2% tolerance itself needs calibration | read |
| 81 | DONE: a missing key / unreachable model pauses the pass (keyword_settle) | read |
| 163 | KEEP STATIC: a MAC with several IPs is tagged as the carrier of those frames; no host is asserted to be the gateway, so there is no claim to judge | read |
| 165 | COVERED: what an anomaly is = `thermal:anomaly_type`; what the physical component is comes from a judged cross-modal link to an image or CAD graph | row |
| 1, 18 | PARTLY: search reads function words from the Lexicon and falls back to the list without one; request terms have the list off by default; the text and math keyword-measurement floors remain and are named in their output. Cross-modal linking no longer depends on any of them | read |
| 3, 24, 29, 157, 158, 159, 166 | CALIBRATE: measured-quantity or ordering constants; the value is set against known answers after the rebuild (calibration plan), not by editing now | row |
| 8, 20, 85 | KEEP STATIC: operator policy (intervals, cache TTL on an exact key, dispatch) | row |
| 9, 69, 80, 137 | KEEP STATIC: routing, plumbing, or the definition of a cut | row |
| 15, 16, 17, 82, 160 | KEEP STATIC: format specification or deterministic detector; output is a flag or a nomination and unparsed input is kept | row |
| 134, 135, 162 | KEEP STATIC: published table labelled as such, or absent unless supplied | row |
| 125, 148, 150, 151, 152, 154, 155 | DONE as recorded in the review rows (relation call, stage-8 review, `loop_pause_judge`, `context_left_needed`, judged text fields, absent bone values, cuts removed); no live run | row |
| 122, 123 | DONE: `math:assumption_introduction`, `code:methodology_applies` | row |
| 54, 75, 78, 83, 84, 140, 141, 144, 145, 149, 153 | DONE: removed, captured, or absent | row |
| 52, 124, 146, 147 | DONE (section D) | read |
| 126, 128 | NOT A CALL SITE: 126 needs a sound-event detector that hears audio; 128 needs two shear axes or torque in the data | row |
| 175 | NEEDS THE OPERATOR: the Crippen paper | row |
| 11, 12, 26, 27, 28, 30 | VOICE TRACK: rule constants of the from-scratch voice, fitted against the living baseline; decided with that work, not as general call sites | row |
| 21, 22, 23 | CORPORA TRACK: judged when corpus discovery resumes; needs downloads, which need the operator | row |
| 25 | DECIDED BY SETTINGS: language handling is an installation setting (default English), operator decision 2026-11-23 | row |
| 19 | BUILT in part: base64 that decodes to text is shown to the reviewer as text, other payloads are named by their file signature. Still open: showing a media payload's modality-graph digest | read |
| 13 | SWEPT for `src/orchestrator` (45 non-test word checks, not 86): three were deciding by wording and are fixed (official-source by `.gov` anywhere in a URL -> host labels; "retired" anywhere in a methodology name -> the `[retired]` marker only; clock-instead-of-search on the words "current date" -> `web_search:clock_only`). The rest match our own messages, error strings or declared type names. Kept: the guardrail that keeps consciousness-tagged tools out of walks (operator rule). Code outside `src/orchestrator` was not part of this row | read |
