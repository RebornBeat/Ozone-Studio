# Static/Mechanical Logic Registry — every regex, keyword-match, threshold, and extension-lookup decision site

> Companion to `docs/ZERO_SHOT_CALL_REGISTRY.md` (the judgment-call side) and
> `docs/ZERO_SHOT_EXPANSION_GUIDE.md` (where mechanical logic should become a
> real call). This doc catalogs the OTHER side of that doctrine's mechanical-
> vs-judgment classifier: every site that decides something via regex,
> `.contains`/keyword matching, a fixed arithmetic threshold, or an
> extension/suffix lookup — not to upgrade them (most should stay mechanical,
> per the doctrine: mechanical is the efficiency), but so each one's actual
> correctness can be tracked and checked, not assumed from the fact that it
> exists. Built 2026-10-08 per direct operator request, after a correction
> that review work was inventing ad-hoc structure instead of grounding in
> this project's own documented methodology.

**Methodology**: two independent read-only sweep forks (orchestrator-layer;
modality-pipeline + graph layer), cross-checked against the two existing
docs to avoid re-cataloging what's already there, then spot-verified against
the real source directly (not trusted as self-report) — every entry below
marked **[verified]** was independently re-read by CC against the live file;
entries without that marker came from a fork's report and were not
individually re-read line-by-line, though the fork's track record on this
pass was 6-for-6 on direct spot checks, including exact line numbers.

## 1. Headline findings (ranked by consequence)

1. **A better implementation is dead; a worse one is live — the clearest
   concrete case of the operator's "different paths" concern.** Pipeline 18
   (`assets/pipelines/general/code_analysis/main.rs`) has a real tree-sitter
   AST-based `extract_function_calls` (per-language dispatch:
   `tree_sitter_rust`/`_python`/`_javascript`/`_go`, regex only as a parse-
   failure fallback) — genuinely more capable than pipeline 101's live,
   same-file-only, bare-regex version (`(\w+)\s*\(` + a same-file name
   lookup), which is exactly the implementation `ZERO_SHOT_EXPANSION_GUIDE.md`
   E6 documents as structurally unable to resolve cross-file calls. **[verified]**
   pipeline 18 is registered (`zsei_data/pipelines/index.json:263`,
   `"pipeline_id": 18`) but has **zero dispatch call sites** anywhere in
   `src/orchestrator/*.rs` or `src/pipeline/*.rs` (grepped, confirmed empty) —
   orphaned since whenever it was built. Neither registry doc mentions
   pipeline 18 exists at all. This is not hypothetical redundancy-risk; it's
   a real, better, already-built solution sitting unreachable while the
   worse one runs in production.
   **[verified 2026-10-08, operator-directed re-check]**: confirmed pipeline
   18 is NOT secretly feeding the UI's real "Code Call Graph" feature
   (`ui/src/views/engines/CodeCallGraph.tsx`) either — that component's own
   sourcing comment names pipeline 101's `Calls` edges directly
   (`assets/pipelines/modalities/code/main.rs` ~2748-2765), not pipeline 18.
   So pipeline 18 isn't duplicating a live "native graph events" path; it's
   simply unreached by anything. Found a related, separate piece of dead
   code while checking this (see §1.9 below).
9. **A third, richer call-graph shape exists, fully dead, independent of
   pipeline 18.** `src/types/container.rs:1035-1055` defines a `CallGraph`
   struct (`nodes: Vec<CallGraphNode>` with `call_depth`/`fan_in`/`fan_out`,
   `edges: Vec<CallGraphEdge>` with `call_count`/`is_recursive`) — richer
   than the plain `Calls` relationship edges pipeline 101 actually produces
   (which carry none of depth/fan-in/fan-out/recursion). **[verified]**
   grepped every `.call_graph` read/write site in `src/`: zero matches
   outside the struct's own definition — nothing populates it, nothing reads
   it. **[verified]** the UI doesn't reference `fan_in`/`fan_out`/`call_depth`/
   `recursive` anywhere in `CodeCallGraph.tsx` or `EnginesPanel.tsx` either —
   this isn't a known-missing feature the UI is blocked on, just unconnected
   scaffolding. Plausible (not confirmed) relationship to finding #1: this
   struct's shape is exactly what a whole-program AST-based call analysis
   (pipeline 18) could populate but pipeline 101's same-file regex can't —
   three pieces (pipeline 18, this struct, a richer call-graph UI) look like
   an abandoned, partially-scaffolded feature, not three unrelated gaps.
2. **627 lines of dead regex classifier.** `src/orchestrator/modality_detector.rs`
   — a complete, tested, 9-modality `ModalityDetector` (extension map + 24
   `Regex::new()` text patterns + 6 task-type patterns). **[verified]** file
   exists, exactly 627 lines, zero references anywhere in the repo
   (case-insensitive grep across every `.rs` file), not declared as a
   `mod`/`pub mod` in `src/orchestrator/mod.rs` or `src/lib.rs` — does not
   even compile into the binary. Pre-dates the live 27-modality system (only
   knows 9) and isn't mentioned in either zero-shot doc. Should be deleted or
   consciously revived — currently neither.
3. **`link_related_containers` is copy-pasted across 3 of 4 modality
   binaries, and has already drifted once.** Defined independently (not
   shared) in `text/main.rs:237`, `code/main.rs:385`, `math/main.rs:2696`;
   absent entirely from `image/main.rs`. **[verified]** diffed all three
   function bodies directly: code and math are byte-identical to each other;
   text carries an extra 11-line comment (an E2 architectural note — "pipelines
   can't call pipeline 9, no auth... confirmation belongs at the orchestrator
   level") that was never backported to code/math's copies. This is not a
   theoretical risk — it's already-observed drift, caught in the act: a
   documentation fix landed in one copy and silently never reached the other
   two. The `(0.3 + 0.15×shared_count).min(0.9)` confidence formula itself
   (already cataloged as a single conceptual site in both zero-shot docs) is
   actually 3 separately-maintained copies of that formula, not one.
4. **The most safety-relevant deterministic logic in the codebase has no
   word-boundary protection.** `jurisdiction.rs:469`,
   `categorize_jurisdiction_matches`: **[verified]**
   `haystack.contains(&rule.condition.to_lowercase())` — a raw substring
   match gating `Block`/`Warn`/`RequireConfirmation` jurisdiction actions.
   A condition string that's a substring of an unrelated word (e.g. a short
   condition matching inside a longer unrelated token) would false-positive
   with no guard. This is the one deterministic site in the registry whose
   failure mode is a policy miss, not just a quality/attribution miss.
5. **An already-admitted bug pattern, reused unfixed two lines away from its
   own warning.** `amt.rs:2873-2880`: **[verified]**
   `mname.to_lowercase().contains(&n.to_lowercase()) || n.to_lowercase().contains(&mname.to_lowercase())`
   — bidirectional substring match, used to attribute a branch's methodology
   string back to a known methodology ID. The very next lines (2881-2882,
   a comment on a *different* dedup check right below) say: "was two-way
   substring, which dropped branches silently" — i.e. this exact pattern was
   already found to silently lose data at a sibling site in the same
   function and fixed there (switched to normalized-equality), but the
   attribution site above it still runs the risky version.
6. **An unverified 5-keyword classifier is the sole basis for an operational
   conclusion already being cited.** `model_ledger.rs:434-480`,
   `cause_of_with_cap`: **[verified]** first-match-wins chain ending in
   `t.contains("pipeline") || t.contains("executor") || t.contains("watchdog")
   || t.contains("missing") || (t.contains("parse") && !t.contains("response"))`
   to attribute a failure to `Cause::OzoneStudio`. This chain is the entire
   basis for CHECKLIST's "provider almost never the cause (2/83)" conclusion
   — never systematically tested against the actual corpus of captured error
   strings it classifies. A false match (a model's own response text happens
   to contain "missing") silently misattributes blame.
7. **E4 (web-search-need gate) was open in the guide but is actually
   resolved** — traced and confirmed (now corrected in
   `ZERO_SHOT_EXPANSION_GUIDE.md` directly): no deterministic gate exists;
   pipeline 56 routing is decided by the #10 blueprint-assignment zero-shot
   call itself. Nothing to fold, nothing to build.
8. **Two independent, unrelated error-text classifiers exist with no shared
   vocabulary.** `model_ledger.rs::cause_of_with_cap` (above) and
   `amt_loop.rs:376-378`'s permanent-vs-transient retry gate
   (`e.contains("has no object_store_path") || e.contains("No such file or
   directory") || e.contains("EOF while parsing")`) each reinvent
   "classify this error string by substring," independently, for different
   purposes, with no shared helper or vocabulary between them.

## 2. Full table

| file:line | function | mechanism | what it decides | exact logic | already cataloged elsewhere? | correctness concern |
|---|---|---|---|---|---|---|
| `orchestrator/modality_detector.rs:1-627` | `ModalityDetector` | regex (24 patterns) + extension-lookup | modality classification (text/file/task-type) | `Regex::new(r"\b(theorem\|lemma\|...)\b")` etc. | NOT CATALOGED | **[verified]** dead code — uncompiled, unreferenced, 9-of-27 modality coverage |
| `orchestrator/graphs.rs:706-726` | `detect_file_modality` | path-keyword hints, then extension-lookup | file → modality pipeline routing | 5 `path_lower.contains("radar"\|"sar"\|...)` hints, then extension `match` | ZERO_SHOT_EXPANSION_GUIDE E1 (describes as "pure extension-lookup" — incomplete; doesn't mention the keyword-hint layer) | E1's proposed fix (content classification) doesn't address the path-hint layer |
| `orchestrator/graphs.rs:752-772` | `modality_name_to_pipeline_id` | fixed string→id match table | modality string → pipeline_id | `match modality { "text"=>100, ... _=>0 }` | NOT CATALOGED | checked downstream-safe: `pipeline_id > 0` gated before use; cross-checked against `index.json`, no mapping bugs |
| `assets/pipelines/modalities/{text,code,math}/main.rs` (237/385/2696) | `link_related_containers` ×3 | keyword search + fixed arithmetic confidence | container relationship edge creation | `(0.3 + 0.15 * shared_count as f32).min(0.9)` | ZERO_SHOT_EXPANSION_GUIDE E2 / ZERO_SHOT_CALL_REGISTRY §3.2 (as ONE site) | **[verified]** actually 3 maintained copies (code≡math byte-identical; text has an un-backported comment) — real, already-occurred drift risk; `image` has no copy at all |
| `code/main.rs:1945-1973` | `extract_function_calls` (pipeline 101, live) | regex `(\w+)\s*\(` + same-file lookup | `Calls` edge extraction | callee must be in same-file `function_names`; `is_method` via `line.contains(&format!(".{}", callee))` | ZERO_SHOT_EXPANSION_GUIDE E6 | `is_method` substring-contains can false-positive (e.g. a string literal containing `.{callee}`) — not previously flagged |
| `assets/pipelines/general/code_analysis/main.rs:490-540+` | `extract_function_calls` (pipeline 18, **orphaned**) | tree-sitter AST (real per-language parse) + regex fallback | same job as above, better | `collect_calls_recursive` over real ASTs (`tree_sitter_rust/_python/_javascript/_go`) | NOT CATALOGED ANYWHERE — pipeline 18 isn't mentioned in either zero-shot doc | **[verified]** registered, zero dispatch sites — see §1.1 |
| `math/main.rs:1641-1673` | `extract_step_references` | regex (2 patterns) + implicit-phrase keyword list | proof-step citation resolution | `r"(?i)\b(?:steps?\|eqs?\.?\|...)\s*#?\s*(\d+)\b"`, `r"\((\d+)\)"`, `IMPLICIT_MARKERS` contains-check | ZERO_SHOT_EXPANSION_GUIDE E7 | none beyond E7's documented gap; bounds check (`n < current_step_number`) confirmed correct, never fabricates a forward ref |
| `stages.rs` blueprint-generation prompt (~560-650) + coercion at `stages.rs:829` | — (E4, resolved) | — | whether a step gets pipeline_id 56 (WebSearch) | no separate gate; decided entirely inside the #10 zero-shot call | now marked RESOLVED in ZERO_SHOT_EXPANSION_GUIDE E4 | n/a |
| `mod.rs:2740-2774` | `classify_attempt` | keyword (`.contains("timed out")`, `.starts_with("watchdog")`) | raw result → `Outcome` enum | `None if e.contains("timed out") && !e.starts_with("watchdog") => Outcome::Timeout` | NOT CATALOGED | **[verified]** exact-prefix dependency on the literal string `"watchdog"` — any upstream error-text rewording silently reclassifies as Timeout |
| `mod.rs:1558-1565` | `http_status_of` | strict string-prefix parse | HTTP status extraction from error text | `error.strip_prefix("HTTP ")?` then take digits | NOT CATALOGED | **[verified]** requires the exact literal prefix `"HTTP "`; any differently-formatted error string silently returns `None` |
| `model_ledger.rs:409-411` | `is_local_model_id` | prefix-keyword (4 literals) | local vs. remote model classification | `["bitnet","gguf","onnx","local"].iter().any(\|p\| model.starts_with(p))` | NOT CATALOGED | **[verified]** any local model id not starting with one of these 4 exact prefixes is silently misattributed as remote |
| `model_ledger.rs:434-480` | `cause_of_with_cap` | HTTP-status buckets + 5-keyword chain | `Cause` attribution for every ledger failure | see §1.6 | NOT CATALOGED | **[verified]** untested keyword list underlies a cited operational stat — see §1.6 |
| `jurisdiction.rs:462-483` | `categorize_jurisdiction_matches` | raw substring match | jurisdiction rule routing (Block/Warn/RequireConfirmation/Log) | `haystack.contains(&rule.condition.to_lowercase())` | prose-level only (ZERO_SHOT_CALL_REGISTRY §7/§12: "pure deterministic string/keyword logic"), never at this exact mechanism | **[verified]** no word-boundary guard — see §1.4 |
| `stages.rs:1949-1956` | web-search date/time fast-path | keyword + word-count guard | bypasses search+decompose, routes straight to pipeline 56 `CurrentDateTime` | `lower.contains("current date")\|\|...` guarded by `< 12 words` | NOT CATALOGED | narrow, reasonable; word-count bound limits false-positive blast radius |
| `amt.rs:2873-2880` | branch methodology attribution | bidirectional substring | attribute a branch's `methodology` string to a known ID | `mname.contains(&n) \|\| n.contains(&mname)` (lowercased) | NOT CATALOGED | **[verified]** reuses a pattern the adjacent comment admits already dropped data silently elsewhere in this same file — see §1.5 |
| `amt_loop.rs:376-378` | re-expansion retry gate | keyword (`.contains`, 3 literals) | permanent- vs. transient-failure classification for retry budget | `e.contains("has no object_store_path")\|\|"No such file or directory"\|\|"EOF while parsing"` | NOT CATALOGED | independent, unrelated error-classifier #2 — see §1.8 |
| `amt.rs:2423`, `amt.rs:2493` | keyword-overlap scoring | raw keyword count | methodology/intent relevance scoring | `sorted_keywords.contains(k)` / `text.contains(t)` counts | related to the already-cataloged `link_related_containers` formula, different site | same class of risk: untested, arbitrary count-based scoring |
| `response.rs:266-276` | response-graph render check | keyword | verifies rendered prose mentions the frame's subject | `!lower.contains(&frame.subject.to_lowercase())` | NOT CATALOGED | quality gate, not a routing decision — low risk |
| `decision_review.rs:217` | decision normalization | string normalize | matches "decline" after trim+lowercase | — | NOT CATALOGED | trivial, no concern |
| `src/types/container.rs:1035-1055` | `CallGraph`/`CallGraphNode`/`CallGraphEdge` | n/a — struct, not logic | would hold depth/fan-in/fan-out/recursion call-graph metrics | fields only, never populated | NOT CATALOGED | **[verified]** dead — zero read/write sites anywhere in `src/`; UI doesn't reference these fields either — see §1.9 |
| `stages.rs:2493-2499` | loop-continuation check (name unconfirmed) | keyword | appears to gate a loop-continue/complete decision from model output text | `output_text.to_lowercase().contains("complete"\|"done"\|"continue")` | NOT CATALOGED | **not independently re-read** — flagged by the sweep fork as unread/out-of-budget; needs a follow-up read before trusting this row |

## 3. Not re-litigated (already correctly cataloged, confirmed unchanged)

Both sweeps re-checked these against the existing docs' "currently" claims
and found them accurate as written, no drift: `detect_file_modality`'s
extension-lookup (E1's core claim), `link_related_containers`'s formula
value itself (0.3/0.15/0.9 unchanged), `extract_function_calls`'s same-file-
only limitation (E6), `extract_step_references`'s explicit-citation-only
limitation (E7), `is_unusable_pipeline9_result`'s confetti/empty-response
detection (not re-described here, see ZERO_SHOT_CALL_REGISTRY §13).

## 3b. Review-first classification pass (2026-10-08), per the new Review-before-judge rule

Applied `ZERO_SHOT_EXPANSION_GUIDE.md` §1's new rule to the 4 headline findings above via an independent review fork, each finding spot-verified directly before acting.

1. **`jurisdiction.rs:469` substring match — real false positives confirmed, FIX NOT APPLIED, awaiting operator sign-off.** Pulled all 24 unique real conditions from `assets/jurisdiction/**/*.json`: short ones exist (`"abuse"`, `"child"`, `"minor"`, `"exploit"`). Demonstrated real false positives directly: `"abuse" in "disabuse".lower()` → `true`; `"child" in "childish".lower()` → `true` — an ordinary English word containing one of these as a substring currently triggers the same jurisdiction match as the real condition. Exact fix available (a word-boundary check; the `regex` crate is already a dependency but unused here — a manual boundary check avoids even adding that import), verified against all 24 real conditions including multi-word phrases. **Deliberately not applied**: this gates real Block/Warn/RequireConfirmation production behavior — changing match semantics, even to fix a real bug, changes what gets blocked, which needs operator approval first, same discipline as every other production-behavior change this session.
2. **`amt.rs:2873-2880` — FIXED.** Replaced the raw bidirectional-substring scan with a call to `match_label` (same file, line ~29) — an existing, already-correct helper (normalised-equality first, then normalised containment ONLY when exactly one candidate matches, ambiguous → `None` rather than a guess) that was sitting one function away the whole time. Pure internal-quality fix, no judgment-call or safety angle; verified via `cargo check --release`.
3. **`model_ledger.rs:434-480` `cause_of_with_cap`'s keyword chain — still genuinely untested (no real data fired it either way)**, but investigating it surfaced a MUCH bigger, separate, confirmed bug one layer upstream: **`http_status_of`** (`mod.rs:1558`, already separately flagged in this registry) required a literal string-start prefix `"HTTP "`, but a real upstream JSON-wrapping step (`{"error":"HTTP <code>: ...","success":false}`) means the literal prefix check never matched. **Verified directly against the live ledger: 54 of 55 real `cause=unknown` rows were genuine HTTP errors** — 22×403, 19×502, 11×400, 2×429 — silently misclassified as Unknown instead of Provider (502/429) or OzoneStudio (403). **FIXED**: `http_status_of` now searches for `"HTTP "` anywhere in the string instead of requiring it at position 0 — backward compatible (a bare `"HTTP 429: ..."` string parses identically), verified via `cargo check --release`. This directly affects the accuracy of the "provider almost never the cause" stat cited repeatedly this session — Provider's and OzoneStudio's real counts were understated, Unknown's was wildly overstated (55 → should be ~11 going forward).
4. **The dead trio — `modality_detector.rs` REMOVED; pipeline 18 and the `CallGraph` struct flagged for an architecture decision, not touched.** `modality_detector.rs` (627 lines) deleted outright — re-confirmed zero references anywhere (case-insensitive, whole repo) immediately before deletion, and superseded by `ZERO_SHOT_EXPANSION_GUIDE.md`'s already-planned E1 (real content-based modality classification) rather than worth reviving a weaker 9-modality regex version of the same idea. Pipeline 18 (the orphaned tree-sitter AST call-resolver) and the `CallGraph` struct are a bigger, genuinely open architecture question — see the E6 correction note in `ZERO_SHOT_EXPANSION_GUIDE.md` below, not resolved here.

**Real, actionable doctrine-level insight surfaced by this pass**: pipeline 18's real tree-sitter AST analysis can likely resolve cross-file function calls *deterministically* — no model judgment needed — which means `ZERO_SHOT_EXPANSION_GUIDE.md`'s **E6** (proposing a NEW zero-shot call for exactly this) may itself be a case of building judgment-call infrastructure before reviewing whether mechanical analysis already solves it. Corrected in that doc directly, not just noted here.

## 4. Open follow-ups from this pass

- `stages.rs:2493-2499` needs an actual read (table row above is sweep-fork-
  reported, not independently verified) — do this before relying on it.
- §1's 8 headline findings are each independently actionable; none have been
  fixed in this pass except E4 (doc correction only, no code) and C6's
  adjacent bug (`src/consciousness/review.rs`, fixed same day — see
  `ZERO_SHOT_EXPANSION_GUIDE.md`'s C6 resolution note). The rest (dead
  pipeline 18, dead `modality_detector.rs`, triplicated `link_related_
  containers`, jurisdiction's substring match, `cause_of_with_cap`'s
  unverified keyword list, `amt.rs:2873`'s reused risky pattern, the two
  independent error-classifiers) are flagged for operator decision, same
  discipline as C6 was before it was built — not unilaterally fixed here.

## Files

- `src/orchestrator/modality_detector.rs` — dead regex classifier (§1.2)
- `src/orchestrator/graphs.rs` — `detect_file_modality`, `modality_name_to_pipeline_id`
- `assets/pipelines/modalities/{text,code,math,image}/main.rs` — triplicated `link_related_containers`, live `extract_function_calls`/`extract_step_references`
- `assets/pipelines/general/code_analysis/main.rs` — orphaned pipeline 18 (§1.1)
- `src/orchestrator/mod.rs` — `classify_attempt`, `http_status_of`
- `src/model_ledger.rs` — `is_local_model_id`, `cause_of_with_cap`
- `src/orchestrator/jurisdiction.rs` — `categorize_jurisdiction_matches`
- `src/orchestrator/amt.rs`, `src/orchestrator/amt_loop.rs` — branch attribution, retry-gate classifier

## Decision recorded 2026-10-09 (operator, via ZCode): pipeline 18 — REVIVE

The dormant `extract_function_calls` AST implementation in pipeline 18
(`assets/pipelines/modalities/code_analysis/main.rs`, tree-sitter-based) is
the deterministic answer to E6's cross-file-call problem — strictly better
than live pipeline 101's same-file regex version, and it avoids building
E6's originally-proposed zero-shot judgment call for a decision regex
handles by construction. **The call is REVIVE**: wire pipeline 18's dispatch
(the registry entry exists; the binary just needs the analysis plumbed to a
real dispatch site — code modality's cross-file-call lookups route to it
instead of regex). Same review-before-judge lesson as E2/E8, one level
removed: the deterministic tool existed all along.

## Decisions recorded 2026-10-09 (operator, via ZCode): keep-warm OPTIONAL

D3 (keep-warm default-ON) is downgraded by operator direction: keep-warm
with llama-server is an OPTIONAL path, not a subsystem to build. The
shipped single-flight gate on local-model calls is the fix for the
confirmed contention bug; keep-warm remains available for operators who
want it (the reach-only code path exists) but nothing defaults it on and
nothing will. Local-model cold-spawn cost (~25-40s) is accepted as the
price of the optional configuration.


## Update 2026-11-04 — step types
`execute_step` now dispatches on the STEP TYPE first: `provider` (MCP provider step, `execute_provider_step`) → `pipeline_id == 56` (web search, `execute_web_search_step`) → generic pipeline-9 step. Provider steps are exempt from the pipeline-id coercion (pipeline_id 0); the pipeline-56 exception is unchanged.


## Update 2026-11-07 (uncompiled) — deterministic request hygiene
`request_terms.rs`: stopword list (static), `sanitize_keywords` (≥3 usable terms guaranteed, >4-word items expanded), `floor_selection` (relevant → "base orchestration" → all). Deterministic, no model call; runs BEFORE Stage 3 search. Intent: static hygiene precedes any zero-shot judgement; the model-based relevance filter is backlog E13 (ZERO_SHOT_EXPANSION_GUIDE). Walk completion metric (13 core stages) is a static definition in `scorecard.mjs`/`WALK_COMPLETION_GUIDE.md`.

## Update 2026-11-08 (later) — keyword search and ranking (static logic)
**Strategies** (`zsei/search.rs`, selectable per query via `strategy`, global default `OZONE_SEARCH_DEFAULT`, default `scan`): `scan` (substring + stoplist + min length 3 — baseline), `scan-legacy` (pre-fix substring), `exact` (whole-term equality), `token` (whole-term / whole-token on name + keywords + topics; markers meet only markers; ranked), `all` (enumeration, keywords ignored). **Match classes** (best first): `ExactName`, `ExactTerm`, `WholeToken`, `Substring`. **Deterministic v0 rank key** (`keyword_model::cmp_v0`, lexicographic, best first): in-scope → match class → distinct terms matched → validated → applied → kept → fewer dropped → **observed hotness (packed ÷ returned)** → packed → returned → graph hops → recency → input order. **Shape rules** (no word lists): `is_marker` (`ns:value`, namespace `[a-z][a-z0-9_-]*`, value not starting `:` or `//`), `is_sentence_like` (> 4 words). **Fusion**: reciprocal rank fusion (constant 60) over v0 + each runnable encoder + the learned ranker; non-runnable backends are skipped. **Promotion**: held-out R-precision of the fused system vs v0, exact one-sided sign test, wins > losses and p < 0.05. **Stoplist**: baseline only, off unless `OZONE_KEYWORD_STOPLIST=1`. **Edge weights**: stored edge weight = 1.0 (present); `span_out::relation_weight` class priors order expansion only; observed relation use accumulates in `edge_use_stats.json`.

## Update 2026-11-10 — static lists, literals and rules added by the validation gate / rule gate / P2P work (so none is invisible)
* `keyword_program::GATED_TYPES` = Methodology, Project, Workspace, ModalityGraph, Blueprint, Pipeline, FileReference, Category, McpEntity (the types whose keywords are MEANING). **Deliberately absent:** `JurisdictionRuleSet` (its keywords are routing keys: region / ISO codes `global`, `eu`, `us-ca`, `is`, `no`, `do`, `it` …) and the bookkeeping types. Settlement's order is this list.
* `keyword_settle::expandable()` = Methodology, Blueprint, Pipeline, McpEntity — expansion only where keyword hits have been OBSERVED (Project / Workspace / ModalityGraph expansion terms never produced a hit).
* `shared/contracts/keyword_model.rs::KEYWORD_RULES` — the ONE definition of a keyword given to every model call that creates or judges keywords (≤ 3 words, never a sentence / filler / id / markup / the system's own bookkeeping labels; real tool / technology names ARE keywords).
* `keyword_program::gate_keywords_on_write` shape rules (static, deterministic): empty, sentence-like (> 4 words), case-insensitive duplicates never enter; markers pass untouched.
* `tools/keyword-measure/backlog_cleanup.mjs` FILLER list (16 English function words, whole-term match; ONE-TIME data patch, NOT runtime logic) — collided with ISO country codes (is / no / do / it) on JurisdictionRuleSet and removed them; the tool now excludes that type. Never apply a word list to routing keys.
* Strength-N rounds: `configured_strength()` (the shared preset) — no private constant; round rotation = `round * len / strength`.
* Rule gate (`stages.rs::rule_gate_rounds`, after the blueprint draft): a rule is left out only if EVERY round says "clearly not", and a citation is removed only if EVERY round says "does not carry"; a failed / empty / unparsable reply drops nothing. Steps are addressed by POSITION in `blueprint_steps`. Coverage (`audit_rule_refs`): applicable rules no step cites (declared provider rules excluded — `reconcile_tool_bindings` attaches them next) are recorded, never added.
* Rule key scheme: `r<i>` = decision rule i, `h<j>` = heuristic j (the body's own array positions; same `i` as `m<id>:r<i>` refs).
* Jurisdiction (`categorize_jurisdiction_matches`): Warn AND Log both surface as a cited warning; identical warnings collapse; Block / RequireConfirmation unchanged. Web-derived rules never exceed Warn (jurisdiction_search.rs).
* P2P: shared topic `ozone/marketplace`; identity = NAME + `network::body_hash` (FNV-1a 64); allowed announce kinds = methodology, jurisdiction_rule_set, pipeline, tool (blueprints never); the push names nothing; the listing is pulled by PAIRED peers only.
* Kill switches / opt-ins (all default OFF except where stated): `OZONE_KEYWORD_SETTLE=off` (pauses settlement), `OZONE_KEYWORD_REQUIRE_VALIDATED` (strict search), `OZONE_KEYWORD_IGNORE_EXPANSION` (ablation), `network.marketplace_publish` (announce own methodologies / jurisdiction sets / pipelines; manifests only, ONE push per batch) and `network.marketplace_accept_offers` (pull peers' offers, advisory review, operator-approved downloads only) — `auto_broadcast_sync` is the deprecated alias for both; deterministic offer labels `have`/`conflict`/`same_name`/`new`/`not_checked` and `matches_wanted` live in `orchestrator/peer_import.rs` (`classify_offer`, `matches_wanted`).
* P2P marketplace (2026-11-10): `FETCH_CHUNK_BYTES` = 30,000 is TRANSPORT FRAGMENTATION (under half of gossipsub's 64 KiB maximum message, leaving room for the JSON envelope) — not a model-window chunk and not a size limit: a body of any size is split into as many fragments as it needs and re-joined, never refused; fetch request timeout 15 min; loops poll every 30 s; marketplace message kinds = marketplace_notify, catalog_request, catalog, fetch_request, fetch_chunk, fetch_error (accepted from any CONNECTED peer; everything else needs an approved peer). Importable kinds: methodology (imported), jurisdiction_rule_set (staged only), tool / pipeline (approval only).
* The network DOOR (2026-11-10): `ALLOWED_ITEM_TYPES` = methodology, jurisdiction_rule_set, pipeline, tool (nothing else is ever accepted — blueprints, user data, events, chat, unknown); **shape checks only since 2026-11-11 (the fixed size guards — name <= 512 chars, <= 500 keywords per item, a chunk <= 2 x `FETCH_CHUNK_BYTES` — were REMOVED by the operator's no-fixed-limits ruling; one message is bounded by the transport's own maximum, `GOSSIPSUB_MAX_TRANSMIT_BYTES` = 65,536, now set explicitly in the gossipsub config)**: a name with no control characters, listing versions alphanumeric <= 64 (a shape rule); body hash = exactly 16 hex digits (or absent); scope markers are stripped from every peer keyword list; unknown fields are dropped (a fresh message is built, never the peer's bytes). Refusals are logged (who + why, never content) to `peer_marketplace_rejected.jsonl`.
* Offer review (2026-11-10): similarity = Jaccard of alphanumeric tokens (>= 2 chars, no word list) of name + keywords, top 8 shown to the reviewer; verdicts `useful` / `not_useful` / `unsure`; recommendation by unanimity over `configured_strength()` rounds; loop every 120 s; `OZONE_OFFER_REVIEW=off`.
- **Tool creation on need (2026-11-10, `orchestrator/tool_creation.rs`):** tool-name slug = lower-case ASCII `[a-z0-9_-]`, any other run → one `-`, 2..=80 chars, must start alphanumeric (shape validation of a folder name / registry key, not a content limit); artifact root `created_tools/<name>/` (files `tool.json`, `implementation.mjs`, `origin.json`), body format tag `ozone-created-tool/1`; language fixed to `javascript`; registry row = transport `stdio`, `auto_start=false`, endpoint = the name, `server_version = "created-0.1"`; placeholder strings `""`, `...`, `…`; kill switch `OZONE_TOOL_CREATION=off|0|false`; created-tool channel = UNBOUNDED single-consumer queue (2026-11-11: the 1024-slot lag buffer is gone, a lagging bridge can no longer drop a finding; queued only while a bridge holds the receiver).

- 2026-11-11 (fork X): the kill-switch line above ("all default OFF except where stated") is SUPERSEDED by the operator ruling "all switches default ON in code; EU leaves on; off = local config only" (CHECKLIST L81). Current CODE still defaults `marketplace_publish`, `marketplace_accept_offers` and `OZONE_KEYWORD_REQUIRE_VALIDATED` to off — the flip is a pending edit, not made.


## 2026-11-11 — fixed caps REMOVED (operator: no fixed limits; chunking sized to the reading model's window is the only size notion)

| Was | Now |
|---|---|
| `amt_loop.rs` `MAX_CANDIDATES_PER_PASS = 12`; `meta_loop.rs` `MAX_GAPS_PER_PASS = 12` | removed — a pass drains every candidate/gap; the guard is `crate::wait_for_memory_floor` before each attempt (a pause, never a skip). Failure isolation (per-container fail count, parked backoff) stays: a retry policy for broken candidates, deferred + logged, never dropped |
| `task/mod.rs` work-order tree `depth > 64` | removed — a visited-set cycle check (a task is visited once) |
| `keyword_settle.rs` `graph_terms_max` 256 / `rollup_terms_max` 512 (`OZONE_GRAPH_TERMS_MAX`, `OZONE_ROLLUP_TERMS_MAX`) | removed — every identifier / roll-up term is folded |
| `span_out.rs` `DEFAULT_FETCH_CAP = 400` floor | removed — `fetch_cap` = reading-model token budget / 50 (at least 1); `OZONE_SPAN_OUT_MAX_FETCH` operator override kept |
| `network/mod.rs` `MAX_NAME_CHARS` 512, `MAX_KEYWORDS` 500, chunk <= 2 x `FETCH_CHUNK_BYTES` | removed (see the P2P door line above) |
| `network/mod.rs` created-tool broadcast buffer 1024 | unbounded single-consumer queue |
| interactive `/orchestrate` walk had no memory floor | `wait_for_memory_floor` at walk start and before every step (OZONE_MIN_AVAIL_MB, default 1536): PAUSE then resume, never skip / stop / fail; an unreadable `/proc/meminfo` = nothing to wait for |
| `stages.rs` step loop `max_iterations = steps.len() * 2` | UNCHANGED (each iteration finishes at least one step, so it cannot be reached; listed for review) |

- 2026-11-11 final capture (CHECKLIST L88, L120, L130, L131): the kill-switch line "all default OFF except where stated" and the earlier fork-X note are SUPERSEDED — all feature switches default ON in code (EU settlement paused by the operator's drop-in; `KEYWORD_IGNORE_EXPANSION` / `KEYWORD_STOPLIST` stay OFF as measurement toggles). The fixed numbers recorded above (name <= 512 chars, <= 500 keywords per item, chunk <= 2 x `FETCH_CHUNK_BYTES`, created-tool channel buffer 1024, term caps 256/512, span-out 400 floor, depth 64, `MAX_CANDIDATES_PER_PASS`, `MAX_GAPS_PER_PASS`) were REMOVED as caps (parse-only); only `FETCH_CHUNK_BYTES` = 30,000 (gossipsub fragmentation) stays as a protocol constant. Step index = position (`normalize_step_indices`); acceptance == readability (`modality_ext::accept`, sensor extensions rejected at link).

- 2026-11-12 (CHECKLIST L211–L219, parse-only): constants introduced or touched. `src/history/mod.rs` CHUNK_MIN 2 KiB / mask ~8 KiB average / CHUNK_MAX 64 KiB = CHUNKING parameters (system's only size notion; any input is split, never refused); no version cap, no pruning (`IntegrityConfig.max_versions` is IGNORED). `policy::held_backoff` 250 ms doubling to 30 s = PACING of a hold, never a timeout that allows. `tools/git-mcp` TRACE_INT_GUARD 60M ints = host-memory guard (coarse diff past it), not a content cap. `UsageLedger` = metering only (daily limit removed). Erasure retention: `older_than_days` is an operator-supplied filter, never a timer.

- 2026-11-24 (voice V1-V11, built, tuning pending): STATIC sites added — `assets/pipelines/general/voice/duration.rs` (rule constants, flagged to-be-fitted; fitted table replaces them), `variation.rs` (p10-p90 clamp = correct static), `avb.rs` pause rule (>=3 content words / before function word), `ipa.rs` tone-level table + modifier approximations, `src/lexicon.rs::segment` (greedy longest match, max 8 chars), `shared/align.rs` (self-loop prob from mean duration, 13 mel-cepstra, flat start), aligner gate (mean<=30 ms, >=80 % within 50 ms) and WER gate = correct statics (acceptance definitions). Call-site candidates: CALL_SITE_EXPANSION_REVIEW rows 26-32.

- 2026-11-24 (W1-W9, edited uncompiled): STATIC sites — audio `Measure` (central half of span, 25 ms / 10 ms LPC frames, F-values only when >=3 resonances; level relative to recording RMS); `fit_phone_acoustics.py` (MIN_N 30, MIN_FORMANT_TOKENS 30, primary-stress medians, CHUNK 40 recordings); `fit_variation.py` (hazard bins K=12, PAUSE_MS 100); `heldout_split.py` (sha256(speaker)%10==0 — evaluation design, declared, not a training cap); `fetch_corpora.py` (md5 vs publisher, tar member safety). Call-site candidates: CALL_SITE_EXPANSION_REVIEW rows 26-32 (pause placement, tone contours, approximations, segmentation ambiguity).

- 2026-11-25 (Y1–Y12, edited uncompiled): STATIC sites — vocoder (5 ms hop, 32 ms window, NFFT 1024, 64 mel points, 30 mel-cepstra, 5 aperiodicity bands, cepstral lifter 60, min-phase IR length 384) = definitional, validated by the round-trip gate; SPSS (3 sub-states, MIN_OCC 30 frames, MDL penalty 0.5·D·ln N, delta window ±0.5, voiced threshold 0.5) = standard HTS-style parameters, gated by held-out WER; `refine_boundaries` (±3 frames, obstruent/silence boundaries only); `sanity_check_measures.py` reference ranges (Peterson & Barney ±25 %, F0 by sex, centroid ranges) = CHECK only, never training; held-out hash split (sha256(speaker)%10) + whole test corpora. CALL-SITE candidates: question set for tree clustering (learned/pruned from data), speaker classes (clusters, not sex), voiced/unvoiced decision (model), pause placement (hazard model, W4).

- 2026-11-25 (H1–H24, edited uncompiled): STATIC sites — graph index byte budget (`OZONE_GRAPH_INDEX_MB`, 1024) and the 3× file-size estimate; `row_limit` default 0; histogram sketch ranges/bins per feature in the fitters (duration 0–800 ms @1 ms, level −60…30 dB, tilt −40…30 dB/oct, F1 0–1500, F2 0–4000, F3 0–5500 Hz @1 Hz–2 Hz, onset deflections ±2500 Hz, transition 0–400 ms) = measurement ranges, values outside are counted in under/over, never dropped; cell key composition (phone, left/right class, stress, word position, phrase-final, speaker class) = the context features used by every fit; cell files ≤ 20 000 cells; MIN_N 30; fan-out workers 4 (cores). CALL-SITE candidates: which context features define a cell (learned from tree clustering gains in SPSS), sketch ranges (derive from data), the thin-cell threshold, speaker-class definition (clusters, not sex).

> **2026-11-26 REVERSAL (operator):** "acceptance == readability" (reject a file at link time when no reader exists, or when it is malformed) is REVERTED. It was recorded as the operator's rule; the operator states it was not. The new model: the **file linker and the graph extractor are two different things**.
> - Any existing regular file LINKS.
> - One routing table (`modality_ext::route`) sends its content to a host pipeline or a graph-mcp extractor, or records a visible `awaiting_extractor` gap.
> - A malformed file is a visible `malformed` row, re-run when the file changes.
> - The `m3-link-modalities` checks R1–R3 now assert that such files LINK.
