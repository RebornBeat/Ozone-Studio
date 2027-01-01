# Zero-Shot Call Registry — every real intelligence call in this system

> Companion to `docs/CONTRACTS.md` §4 (the pipeline-9 model-call contract
> shape and wire protocols). This document does not re-explain the contract
> — it catalogs every real **call site** that uses it: who calls, why, what
> shape they ask for, and whether the call is protected by this system's
> fallback machinery. See `docs/CONTRACTS.md` for the contract itself.

Pipeline 9 (`Prompt`, `assets/pipelines/general/prompt/main.rs`) is the ONE
place a model backend (Anthropic / OpenRouter-via-chat_completions / BitNet)
is ever actually called. Every call to it is, by construction, a **zero-shot
intelligence call**: no task-specific fine-tuning, no learned weights beyond
whatever general-purpose model is configured — the entire "intelligence" of
the call is the prompt template plus whichever backend answers it. Nothing
else in this codebase produces model-generated judgment; everything else is
deterministic Rust (parsing, keyword matching, thresholds, graph walks).

That makes this registry the map of **where this system currently exercises
real judgment** — and, by the same logic, where fixed/deterministic logic
elsewhere might be a candidate to upgrade to real judgment (§3).

**Real per-call metrics (2026-09-22, user directive: track every model's
real behavior, don't guess)**: every call through `metered_execute_resilient`
now writes one line to `{data_dir}/model_calls/zero_shot_calls.jsonl` —
timestamp, `call_site` (the stable label identifying which row of §1's
table the call came from — every real call site below now passes its own
real label, not a placeholder), `model_used`, `tokens_used`, `retry_count`,
`used_fallback`, `success`, and a truncated `response_preview`. This is the
same proven append-only-JSONL pattern `decision_review.jsonl` already used
to catch the BitNet "confetti" bug (§3.6 of `docs/TOP_DOWN_REVIEW_GUIDE.md`)
— extended broadly rather than building a separate subsystem. It answers
real, measurable questions this registry couldn't before: how often does
call site X actually need a retry or fallback, and does that rate differ
between BitNet and OpenRouter (or any other configured model) — evidence,
not assumption, per methodology 38.

## 1. Direct call sites (18)

All routes go through `self.executor.execute(pipeline_id, input)` or the
`PROMPT_PIPELINE_ID = 9` constant (amt_loop.rs / meta_loop.rs). "Fallback"
below means: on failure OR an `Ok`-but-empty response (`is_unusable_
pipeline9_result`, `src/orchestrator/mod.rs:2282` — a real, named check
because a technically-successful-but-empty response is a confirmed live
OpenRouter behavior, not hypothetical), the caller walks the user's
configured multi-provider chain (`try_fallback_chain` / `try_meta_fallback_
chain` / `walk_fallback_chain_standalone`) rather than accepting the empty
result. (Line re-verified 2026-09-22, drifted from 2272 → 2282.)

**Line numbers and fallback-wired status re-verified 2026-09-22** (line numbers
had drifted after two later implementation passes inserted code earlier in
`stages.rs`/`amt.rs`/`mod.rs`; the fallback-wired column had drifted much
more substantially — the systemic empty-response fix (§10) turned out to
have reached every row below except #15, not just the originally-documented
16 sites).

| # | File:line | Stage / function | What it asks the model | Output shape | Fallback-chain wired? |
|---|---|---|---|---|---|
| 1 | `graphs.rs:497` | `classify_file_graphs_post_creation` (Stage 4a, File Role Classification) | Classify each attached-file graph as primary/supplementary/raw_data relative to prompt intent | JSON array `[{file_path, graph_id, role, reasoning}]` | **✅ Yes** (`metered_execute_resilient`) — §2's gap is RESOLVED |
| 2 | `amt.rs:932` | `build_amt_from_graphs` | Suggest AMT branches per methodology (graph-native path) | JSON branches | **✅ Yes** (`metered_execute_resilient`) |
| 3 | `amt.rs:1246` | `build_amt_layer_by_layer` — intent extraction | Extract new intents not already listed in this AMT layer | JSON | **✅ Yes** |
| 4 | `amt.rs:1409` | `build_amt_layer_by_layer` — branch generation | Suggest branches per methodology (legacy per-chunk path) | JSON | **✅ Yes** |
| 5 | `amt.rs:1593` | `build_amt_layer_by_layer` — detail extraction | Extract details per branch | JSON | **✅ Yes** |
| 6 | `amt.rs:1872` | `build_amt_layer_by_layer` — cross-ref | "Are these two branches related to each other?" | JSON relationship verdict | **✅ Yes** |
| 7 | `amt.rs:2647` | `cross_reference_methodologies_for_layer` — domain ID | Given AMT branches at layer N, identify needed methodology domains | JSON array | **✅ Yes** |
| 8 | `amt.rs:2697` | `cross_reference_methodologies_for_layer` — synthesis | Draft a concise methodology for a named domain | JSON methodology draft | **✅ Yes** |
| 9 | `response.rs:308` | `render_response_graph_tier1` | Render a structured Response Graph into fluent natural language ("constrained surface realization — render only what the graph contains") | free text | **✅ Yes** (unchanged line — didn't drift) |
| 10 | `stages.rs:500` | `stage_3_blueprint_assignment` | Generate the step-by-step blueprint answering the user's request | JSON blueprint steps | **✅ Yes** — §10's "hard-errors-only" finding is RESOLVED |
| 11 | `stages.rs:1062` | `stage_4_zero_shot_simulation` | Feasibility/clarification simulation before execution | JSON | **✅ Yes** — RESOLVED |
| 12 | `stages.rs:1529` | `execute_web_search_step` — query decompose | Break a web-search need into sub-queries | JSON array of strings | **✅ Yes** |
| 13 | `stages.rs:1778` | `execute_step` — context compaction | "Compact context losslessly for facts" | free text | **✅ Yes** (also see #15/#16, the step's own primary call) |
| 14 | `stages.rs:2032` | `execute_step` — compliance judgment | Judge whether a step's output complies with its matched methodology's decision rules (see §4's correction — not jurisdiction) | JSON | **✅ Yes** (plus its own pre-existing bounded retry+backoff, §6 item 4) |
| 15 | `mod.rs:2476` | `confirm_yes_no_orch` | Repeated (`k_validation::confirm_consecutive_yes_with`, strength-N) yes/no confirmation loop — only caller: `amt.rs:632` | `{yes: bool}`-shaped JSON, parsed per-call | **⚠️ Partial** — same-call retry via `is_unusable_pipeline9_result` (no full fallback chain: the closure can't hold `&mut OrchestrationState`, structurally incompatible with the strength-N re-callable loop) |
| 16 | `mod.rs:2674` | `on_step_complete` | AMT alignment review after a step finishes | JSON | **✅ Yes** (`metered_execute_resilient`) |
| 17 | `amt_loop.rs:485` | AMT re-expansion deepening (background loop) | Deepen an unverified AMT node with methodology/relationship guidance | JSON `{details: [...]}` | Own mechanism — cross-**pass** escalation via `meta_fallback.order`, not an in-call fallback walk (see note below); unchanged line |
| 18 | `meta_loop.rs:265` | Methodology meta-loop draft (background loop) | Draft a new methodology from a detected real gap, or `{"skip": true}` | JSON methodology draft | Same cross-pass escalation pattern as #17; unchanged line |

**Plus the highest-volume indirect site**: `stages.rs:1898` (`execute_step`'s
main dispatch, `.execute(step.pipeline_id, exec_input)`) and its sub-step
twin at `stages.rs:1808`. These execute whatever `step.pipeline_id` the
generated blueprint named — but the coercion block (now ~`stages.rs:596-630`)
unconditionally coerces every step/sub-step pipeline_id to `9` (except `56`,
WebSearch, the one deliberate exception), with an honest `tracing::warn!`
when a coercion happens. **In practice, every blueprint step that answers
the user's actual request is a pipeline-9 call.** This is the call
responsible for the "Step Execution" stage in every orchestration run
(confirmed live this session: 18k-25k tokens, 400s-1230s wall time per
request). It IS covered by the fallback chain (`stages.rs:1910-1938`,
`is_unusable_pipeline9_result` + `try_fallback_chain`). (All line numbers
in this paragraph re-verified 2026-09-22; drifted from the originally
documented 1727/1637/476-492/1739-1767.)

**Note on #17/#18's escalation pattern**: `amt_loop.rs` and `meta_loop.rs`
are genuinely detached background loops without an `OrchestrationState`, so
they can't call `try_fallback_chain` directly. Instead they track
`attempts_before` per candidate and inject a `model_override_config`
computed from `meta_fallback.order`, escalating to the next configured
model on the *next* scheduled pass rather than immediately retrying within
the same call. Functionally similar goal (don't get stuck on one broken
backend), different mechanism (cross-pass vs. in-call). Not a bug — just
worth naming as a second, distinct fallback idiom in this codebase.

**Checked and ruled out**: none of the modality pipeline crates (text/code/
math/image) or `zero_shot_simulation`/`file_link`/`url_link`/`package_link`/
`blueprint_create`/`methodology_create`/`context_aggregation`/`voice`/
`web_search` recurse back into pipeline 9 over HTTP. Their `reqwest` usage
is exclusively for the ZSEI container-store API (`OZONE_HOST`, e.g.
`GET/POST /zsei/...`), a completely separate contract (§1, `StoreAccess`,
in CONTRACTS.md).

**Housekeeping aside, not a call site**: pipeline 16 (`ZeroShotSimulation`,
`assets/pipelines/general/zero_shot_simulation/main.rs`) is registered in
`zsei_data/pipelines/index.json` and `src/pipeline/registry.rs:46` but has
**zero live call sites** anywhere in the orchestrator — `stage_4_zero_shot_
simulation` (row #11 above) reimplements the same concern inline via
pipeline 9 directly instead of dispatching to it. Orphaned, not wired to
anything; flagging for whoever next touches pipeline registration, out of
scope to fix here.

**No existing system-wide metering counts pipeline-9 invocations
specifically** (`src/pipeline/remote.rs`'s `call_count` tracks *remote*
pipeline dispatch only, unrelated) — this table is the only current record
of call-site count. Manual count: **18 direct + 2 indirect (always-9-after-
coercion) = 20 real call sites.** `metered_execute_resilient` (§10's fix) is
now used at **19 of these 20** (re-verified 2026-09-22 — every row above
except #15, #17, #18, which have their own documented reasons: #15's
structural closure constraint, #17/#18's cross-pass escalation design).

## 2. A real gap this audit found: file-role classification skips the fallback/empty-response protection

Call site #1 (`graphs.rs:491`, Stage 4a File Role Classification) is the
**only** stage-critical call site that neither checks `is_unusable_
pipeline9_result` nor walks a fallback chain — it treats any `Ok(_)` as
usable and feeds the (possibly empty) `response` string straight into JSON
parsing:

```rust
let result = match self.metered_execute(state, 9, input).await {
    Ok(v) => v,
    Err(e) => { tracing::warn!(...); serde_json::Value::default() }
};
```

This is not hypothetical — it is the exact, already-observed root cause of
a bug the parent session found live this same day: a real boot log showed
this call completing with real non-zero `tokens_used` (986) but an entirely
**empty** `response` field, producing `"EOF while parsing a value at line 1
column 0"` and silently leaving `classified_file_graphs` empty for the rest
of the run (cascading into `root_modality_list.verified_modalities`
containing only `"text"`, undercounting stage 4b's own modality-graph
count). `docs/LIVING_GRAPH_STATUS.md` gap #0 already documents this exact
failure *class* (bypassing the fallback walk → silent empty result) as
"SETTLED 2026-09-16" for the file-graph-creation path — this audit shows
the settlement didn't reach every call site; #1 still has it. Not fixed in
this pass (out of scope — cataloging only), but now precisely named with a
fix shape available: wrap with the same `is_unusable_pipeline9_result` +
`try_fallback_chain` pattern rows #10/#11 already use.

> **RELATED, DISTINCT FINDING (2026-10-08)**: this exact call site
> (`graphs.rs:502`) was ALSO one of 19 real sites across the orchestrator
> setting a JSON key named `"system_context"` in its input map — a key
> `PromptInput` (the pipeline-9 wire contract) never reads; the real field
> is `system_prompt`. The "Return only valid JSON array" system-level
> grounding this call tried to send was silently dropped before ever
> reaching a model, every single time, since whenever this code was
> written. Fixed (renamed to `system_prompt` at all 19 sites) — see
> `CHECKLIST.md`'s 2026-10-08 entry for the full list and the data that
> found it (every one of 6 real `cause=confetti` ledger call sites had this
> exact bug, a 6-for-6 correlation). This is a separate defect from the
> fallback/empty-response gap documented above — fixing the grounding does
> NOT fix the missing `is_unusable_pipeline9_result` wrap; both are real,
> independent gaps at the same call site.

## 3. Candidate locations for new zero-shot intelligence

Read against everything above — places where a decision is currently made
by fixed/deterministic logic that could plausibly benefit from a real
call. Latency is a real cost here, not free: this session observed
pipeline-9 wall times from single-digit milliseconds up to **7+ minutes**
(BitNet cold model load) depending on backend/fallback depth, so this list
is genuinely a proposal to weigh, not a "just add it" list — a high-
frequency hot path is a real reason to say no.

1. **`detect_file_modality` (`graphs.rs:637-683`) — pure extension-lookup,
   no content inspection.** A `.tex` file is *always* routed to math only
   (pipeline 105), even when it's mostly prose (exactly the failure the
   parent session found today: math's `ParseExpression` character-
   tokenized a prose-heavy `.tex` file into garbage single-letter
   "variables"). This function runs once per attached file per request —
   low frequency, cheap to justify a call. A zero-shot classification
   ("does this file's content read as prose-with-embedded-math, a clean
   expression, or pure code?") could route mixed content through BOTH the
   declared modality AND text, rather than the current single-dispatch
   design. This is exactly the gap the parent conversation is separately
   investigating — flagging the precise mechanical fix point.
2. **`is_infrastructure_container_type` / the ≥2-shared-keyword
   cross-relationship threshold** (`link_related_containers`, referenced
   throughout the modality pipelines) — a fixed arithmetic formula
   (`(0.3 + 0.15×shared_count).min(0.9)`) decides whether two containers
   are "related." This runs on *every* graph creation (high frequency —
   not a good candidate for a call per-decision), but a zero-shot judgment
   could be layered as a secondary confirmation only when the keyword
   overlap is borderline (exactly 2, the minimum), rather than for every
   candidate pair — bounding the added latency.
3. **Branch-coverage reconciliation** (`stages.rs:497+`, the "DETERMINISTIC
   BRANCH-COVERAGE RECONCILIATION" block) — decides whether a generated
   blueprint step "covers" an AMT branch via a string-overlap heuristic
   (`overlaps(&branch.content, &s.description)`), synthesizing a fallback
   step when it doesn't. This already sits downstream of a zero-shot call
   (#10 in the table) and runs once per blueprint, so the frequency cost
   is low — a real judgment call ("does this step actually address this
   branch") would likely be more accurate than string overlap, at the cost
   of one more call per under-covered branch.
4. **`execute_web_search_step`'s query decomposition is already zero-shot
   (#12)**, but the search-*need* detection that decides whether to call
   it at all was not traced in this pass — worth a follow-up look at
   whether that gate is itself deterministic keyword-matching (a plausible
   pattern given the rest of this codebase) that could be folded into the
   same call as #12 rather than a separate gate.
5. **Jurisdiction rule matching** (`jurisdiction.rs`, outside this audit's
   direct scope but adjacent) uses `RequireConfirmation` routed through
   pipeline **39** (`decision_gate`), a *different*, dedicated zero-shot
   contract, not pipeline 9 — confirmed by grep, correctly excluded from
   this registry per the task brief. Worth noting as a precedent: this
   codebase already has at least one other pipeline (39) built as a
   dedicated zero-shot decision gate rather than a raw pipeline-9 call,
   which is the more structured shape candidates #2/#3 above could follow
   instead of adding more raw pipeline-9 call sites.

## 4. Correction to row #1's original table entry (found during this expansion pass)

Row #14 (`stages.rs:1861`) was originally described as "Judge jurisdiction rule
compliance against gathered context." That's wrong — verified by reading the
call site in full: it reads `step.methodology_ids` and
`Self::load_methodology_rules_full` (`amt.rs:2180`) — this is a **methodology**
decision-rule compliance check on a completed step's output, unrelated to
jurisdiction. There is no separate jurisdiction-flavored version of this
check anywhere (grepped for `load_jurisdiction_rules_text` — doesn't exist).
Corrected description: **"Judge whether a step's output complies with its
matched methodology's decision rules"**, `{compliant: bool, reason: string}`,
`max_tokens: 150, temperature: 0.1`, with its own real retry loop (2 retries,
150ms×attempt backoff) — the best-designed error handling of any site in §1,
worth noting as a positive pattern, not just gaps. This correction matters
because it means jurisdiction had **zero** pipeline-9 (or any) coverage in
the original table — the real jurisdiction call site is pipeline 39, §6 below.

## 5. Call-site categories

Derived from what the 20 sites actually do, not a predetermined taxonomy:

| Category | Sites | Character |
|---|---|---|
| **Graph & file classification** | #1 | One-shot per attached file; the one site missing output-validation (§2) |
| **AMT building & expansion** | #2–#6, #17 | The largest group — branch/intent/detail generation and cross-ref judgment, all low `max_tokens` (150–700), all temp 0.2–0.3, **none** fallback-chain-wired in-call (background loop #17 uses cross-pass escalation instead, by design) |
| **Methodology drafting / self-improvement** | #8, #18 | Meta-cognitive: the system writing new knowledge about itself. #18 is the only site with a real "decline to draft" output shape (`{"skip": true}`) |
| **Blueprint & execution** | #10, indirect step-execution | The two highest-stakes, highest-token sites — both correctly fallback-chain-wired |
| **Zero-shot simulation / feasibility** | #11 | Pre-execution feasibility gate; fallback-wired; known truncation history (§2) |
| **Methodology compliance check** | #14 (relabeled, §4) | Post-hoc audit of a step's own output; best error-handling of the 20 |
| **Web search support** | #12 | Cheap, degrades gracefully (`Err(_) => vec![query.clone()]`), not fallback-chain-wired but low-stakes by design |
| **Context compaction** | #13 | Free-text, not fallback-wired, but feeds a step already covered by #10/#11's guarantees upstream |
| **Confirmation / alignment loops** | #15, #16 | Repeated-vote and post-step review patterns; both silently drop a failed vote/review rather than escalating |
| **Response rendering** | #9 | The only site rendering *to* the user rather than deciding something — `temperature: 0.4`, the highest in the catalog (reasonable: fluent prose generation, not classification) |

## 6. Quality review — real, specific findings only

Systematic per-site check: prompt clarity, temperature-fit-for-task, output
validation, `max_tokens` adequacy. Findings below are the ones that are
**real and specific**, not generic advice — most of the 20 sites are fine
(clear instructions, JSON schema spelled out, temperature 0.1–0.3 correctly
matched to a classification/extraction task). What's actually wrong:

1. **#1 (`graphs.rs:491`) — already covered in depth in §2.** The one site
   with zero output validation at all.
2. **#8 (`amt.rs:2671`, methodology-draft synthesis) — `max_tokens: 400` for
   a full methodology draft is the same order of magnitude as the *already-
   confirmed* zero-shot-simulation truncation bug** (`stages.rs:948`, #11:
   `max_tokens: 400` in an earlier version of this call truncated a schema-
   conforming response — documented in `docs/LIVING_GRAPH_STATUS.md`/
   CHECKLIST.md as a real, live-observed BitNet failure mode at that exact
   token budget). #8 asks for a full methodology draft (principles +
   heuristics + decision_rules per the canonical schema in
   `methodology_create/main.rs`) in the same 400-token budget that's already
   known to truncate a comparably-shaped structured response on slower/
   longer-form backends. Not confirmed broken live (unlike #11, which *was*
   observed truncating) — flagged by direct analogy to a confirmed failure
   at the same token budget, worth watching or raising to match #11's
   current (fixed elsewhere) budget.
3. **#15/#16 (`mod.rs:2366`, `mod.rs:2488`) both fail by silent vote-drop,
   not retry.** `confirm_yes_no_orch`'s oracle closure: a call error simply
   doesn't count that vote rather than retrying or escalating — for a
   `strength-N` consecutive-confirmation policy, a transient network blip
   can extend how many real calls are needed to reach N consecutive
   successes, but never corrupts the result (a dropped vote isn't a false
   "no") — low severity, correctly fails safe by construction of the voting
   scheme itself, not by an explicit check. `on_step_complete` (#16) has no
   visible error-path handling in the reviewed window — worth a closer read
   if this call's alignment-review result ever gates something consequential
   (not confirmed either way in this pass).
4. **Positive finding, worth keeping**: #14's retry loop (§4) — bounded
   retries with backoff, distinguishing "unparseable" from "call error," and
   a loud `tracing::error!` only after retries exhaust rather than silent
   fallthrough — this is the pattern the other ungated sites (#1 especially)
   should be following.

## 7. Jurisdiction / Compliance zero-shot audit

> **RESOLVED 2026-09-22**: the stub this section documents (`decision_gate`
> always simulating, never calling a real model) is now FIXED —
> `src/orchestrator/decision_review.rs`'s `DecisionReviewExecutor` intercepts
> pipeline 39 and real-model-backs both jurisdiction confirmations and the
> Consciousness Gate, wired at `src/lib.rs:1111-1118`. The finding below is
> kept as the historical record of what was found and why it mattered (this
> doc's own "additive, don't delete" convention) — treat everything in this
> section as **history**, not current state. See `docs/TOP_DOWN_REVIEW_
> GUIDE.md` §3 for the real design that replaced it.

**Not covered by §1 at all — jurisdiction's real "zero-shot" call is
pipeline 39 (`decision_gate`), not pipeline 9.** Traced in full:
`src/orchestrator/jurisdiction.rs::resolve_confirmation_reviews` (line 367)
is the only jurisdiction-adjacent model-backed call in the codebase —
verified by reading the entire file; rule loading, region/scope matching,
and source retrieval are all pure deterministic string/keyword logic, no
other model call anywhere in jurisdiction.rs.

**`resolve_confirmation_reviews` → pipeline 39, `action: "Evaluate"`**
(`jurisdiction.rs:376-387`): sends `task_summary` (the matched rule's
condition + legal source + first 400 chars of the original prompt),
`blueprint_id`, `user_id`. Expects back `{gate: {decision, confidence,
reasoning}}`; `decision == "Decline"` sets `result.blocked = true`; any
other value (including a missing/malformed field) defaults via
`.unwrap_or("Proceed")` to **not blocking**. A call error is recorded as
`"ReviewFailed"` and — by explicit, already-documented design
(`jurisdiction.rs:391-395`) — **also does not block** ("fails open... but
visible, not silently swallowed").

**Major finding — this is not actually a zero-shot call.** Read
`assets/pipelines/consciousness/decision_gate/main.rs` (528 lines) in full,
specifically the `Evaluate` arm (`execute()`, line 394) that
`resolve_confirmation_reviews` invokes. There is **no `reqwest`, no HTTP
client, no reference to pipeline 9, anywhere in this file** (grepped to
confirm). The four assessment functions it runs are:
- `run_ethical_assessment(task_summary, config)` — **`task_summary` is
  passed in but never read in the function body**; returns 3 hardcoded
  principles with fixed scores (0.95/0.90/0.92) and fixed canned reasoning
  strings ("Task does not appear to cause harm"), regardless of what the
  actual task is.
- `run_emotional_response(_task_summary)`, `run_experience_retrieval(
  _task_summary)`, `run_identity_alignment(_task_summary)` — parameter is
  **underscore-prefixed (compiler-confirmed unused)** in all three; each
  returns fixed/empty hardcoded data (`experience.warnings` is always
  `Vec::new()`, `ethical.concerns` is always `Vec::new()`).

`make_decision`'s branches (critical-concern check, ethical-threshold check,
experience-warnings check) are gated on these hardcoded values. With
`GateConfig::default()` (`ethical_threshold: 0.7`, `auto_decline_on_critical_
concern: true`) and the hardcoded ethical score of ~0.923 always exceeding
the 0.7 threshold, and `concerns`/`warnings` always empty: **every
`DecisionGateInput::Evaluate` call returns `GateDecision::Proceed`
unconditionally, for any input, under default configuration** — confirmed
by tracing every branch, not by running it live (this pipeline binary isn't
built and wasn't live-tested this pass, per the same honesty standard as
`docs/CONTRACTS.md`'s pipeline-availability caveats — this is a static-read
finding, worth a live confirmation before treating as fully proven, but the
code path admits no other outcome as written).

**Why this matters specifically for jurisdiction**: `RequireConfirmation`
rules exist in `assets/jurisdiction/global.json` precisely for content
sensitive enough to warrant a real judgment call rather than a blanket
`Block`. The jurisdiction.rs doc comment at line 358-360 calls this "a real
model-based review, not a fabricated approval" — that comment is itself
inaccurate as the code currently stands: it's a fabricated approval, just
not a *hardcoded-true* one at the jurisdiction.rs call site — the fabrication
lives one layer down, inside decision_gate's simulated assessments. Combined
with the `.unwrap_or("Proceed")` default on a malformed/missing `decision`
field (§ above) and the explicit fail-open-on-error design, there is
currently **no configuration under which a `RequireConfirmation` jurisdiction
match can actually be declined**, short of manually lowering
`ethical_threshold` below ~0.92 or feeding `auto_decline_on_critical_concern`
a concern that nothing in this pipeline ever populates. This is the single
most significant finding of this expansion pass — flagged for the user/ZCode
as a real decision: either wire `decision_gate`'s `Evaluate` arm to a genuine
pipeline-9 call using `task_summary` (the parameter is already there, unused),
or knowingly accept it as a placeholder simulation and adjust jurisdiction.rs's
own doc comment + `LIVING_GRAPH_STATUS.md`/CHECKLIST.md's characterization of
"real enforcement" for `RequireConfirmation` accordingly. Not fixed in this
pass — documentation/review only, per scope.

## 8. Missing-categories analysis (verified, not speculative)

Broader functional areas checked directly for zero-shot coverage — reporting
only what was actually verified, one way or the other:

- **Consciousness/ethical decisions: confirmed entirely deterministic, not
  zero-shot, today** — see §7's decision_gate finding. This answers the
  question directly: consciousness's "judgment" is currently simulated
  arithmetic over hardcoded inputs, not a model call, anywhere in that
  pipeline.
- **Jurisdiction rule content staleness: confirmed zero coverage.** Grepped
  `jurisdiction.rs` for `stale`/`refresh`/`re-search`/`last_verified` —
  no hits. Rule content is loaded once from `assets/jurisdiction/*.json` at
  boot with no mechanism (zero-shot or otherwise) to flag when a cached
  legal-source snippet might be out of date.
- **Coordination graph / multi-agent handoff path (task 43/45): confirmed
  zero zero-shot coverage.** Grepped `CoordinationEvent`/`coordination_graph`
  usage and `src/mcp.rs`'s `McpCall`/`call_global` path for any pipeline-9/
  `metered_execute` reference — none found. Handoffs, claims, and notes are
  stored and matched by keyword only.
- **Code-modality output quality beyond tree-sitter structure: confirmed
  zero coverage.** Grepped `assets/pipelines/modalities/code/main.rs` for
  any pipeline-9 call — none. Consistent with — and a likely contributing
  factor to — the separately-found `function_calls`/`calls` extraction gap
  from the parent session's node audit: there's no zero-shot fallback or
  cross-check layered over the structural parse at all, so a tree-sitter
  query gap like that one has nothing to catch it.

## 9. Token-budget audit — `max_tokens` hardcoding vs the real dynamic mechanism (2026-09-22, user-directed)

**The premise the user raised is correct and precisely targeted.** This
codebase already has a real, correctly-built, genuinely model-agnostic
mechanism for sizing token budgets to whatever backend is actually
configured — `state.model_context_limit` (`mod.rs:1511-1521`), resolved per
request from `model_config.context_length` → the request's
`available_models` list → `config.models.context_length` (the real
configured backend), never a hardcoded per-model-family guess. There is
even a documented, already-fixed prior bug (`mod.rs:1366-1375`) for exactly
the failure class this audit is about: `model_context_limit` used to fall
back to a hardcoded 200,000-token ("claude-sonnet-4") assumption regardless
of what was actually configured, so a bare request against a BitNet server
(real context 4096) computed a downstream budget of `200000/4 = 50000` and
sent BitNet's `llama-cli -n 50000` — a simple prompt looked hung for
minutes instead of finishing quickly. That specific bug is fixed.

**But that fix only reached 2 of the 18 real `max_tokens` call sites.**
Every occurrence of `"max_tokens"` across `src/orchestrator/*.rs`, cross-
referenced against §1's table by file:line:

| # (§1 ref) | File:line | Purpose | Current `max_tokens` | Dynamic? |
|---|---|---|---|---|
| — | `stages.rs:1603` | `execute_step` — context compaction | `input_budget` (derived from `model_context_limit`) | **✅ Yes** |
| — | `stages.rs:1688` | `execute_step` — the primary step-execution call itself (highest-volume call in the system, 18-25k tokens/request live) | `state.model_context_limit / 4` | **✅ Yes** |
| #1 | `graphs.rs:486` | File Role Classification | 500 | ❌ flat |
| #2 | `amt.rs:912` | `build_amt_from_graphs` branch suggestion | 600 | ❌ flat |
| #3 | `amt.rs:1218` | AMT intent extraction | 500 | ❌ flat |
| #4 | `amt.rs:1378` | AMT branch generation (legacy path) | 600 | ❌ flat |
| #5 | `amt.rs:1562` | AMT detail extraction | 700 | ❌ flat |
| #6 | `amt.rs:1841` | AMT branch cross-reference | 150 | ❌ flat |
| #7 | `amt.rs:2616` | Methodology domain identification | 200 | ❌ flat |
| #8 | `amt.rs:2666` | Methodology draft synthesis | 400 | ❌ flat |
| #9 | `response.rs:304` | Response Graph → natural language rendering | 800 | ❌ flat |
| #10 | `stages.rs:339` | Blueprint assignment (generates the step plan) | 1000 | ❌ flat |
| #11 | `stages.rs:943` | Zero-shot simulation | 800 | ❌ flat — **see below, this is the one already known to have truncated live** |
| #12 | `stages.rs:1361` | Web-search query decompose | 200 | ❌ flat |
| #14 | `stages.rs:1845` | Methodology compliance judgment | 150 | ❌ flat |
| #16 | `mod.rs:2483` | AMT alignment review (`on_step_complete`) | 300 | ❌ flat |
| #17 | `amt_loop.rs:444` | AMT re-expansion deepening (background loop) | 400 | ❌ flat |
| #18 | `meta_loop.rs:242` | Methodology meta-loop draft (background loop) | 800 | ❌ flat |

**16 of 18 sites are flat literals with no relationship to
`state.model_context_limit` at all** — same number regardless of whether
the configured backend is a 4k-context local GGUF model or a 200k-context
cloud model.

**This is the concrete case the user is describing, confirmed by the
codebase's own history, not inferred.** `stages.rs:943` (#11, zero-shot
simulation) is documented in `CHECKLIST.md`'s 2026-09-20 BitNet coherency
sweep as having genuinely truncated a schema-conforming response at
`max_tokens: 400`, "fixed" by raising it to the current flat `800`. That
fix landed two call sites away from `stages.rs:1688`, which solves the
identical problem correctly by deriving from `model_context_limit` instead
of picking a new constant. Raising 400→800 happens to track roughly what
`model_context_limit / 4` or `/ 8` would already give **for a BitNet-sized
context (~4096)** — which is exactly the tell: **these numbers read as
tuned against BitNet's specific observed behavior, not computed from
whatever model is actually configured**, matching the user's framing
precisely ("not hacking for BitNet when BitNet is just one of many local
models"). The same flat 400-1000 values would:
- **Under-use a large-context cloud model** (Anthropic/OpenRouter at 32k-
  200k) — capping every one of these 16 calls at a few hundred tokens no
  matter how much real budget is actually available.
- **Still risk truncating on a smaller-than-BitNet local model** (e.g. a
  2k-context GGUF) — the exact failure class `stages.rs:943` already lived
  through once at 400, with nothing to prevent it recurring at a different
  model size on any of these other 16 sites.

**Not fixed this pass — per explicit user direction, this is a capture/
audit only.** The real fix, when undertaken, is mechanical and has an
existing correct precedent to copy: replace each flat literal with a
`state.model_context_limit`-derived fraction sized to that call's real
output shape (a short JSON verdict like #6/#14 needs a much smaller
fraction than a full blueprint or methodology draft like #10/#8), the same
pattern already proven live at `stages.rs:1688`/`1603`. Worth deciding
alongside this: whether a sensible **floor** (so a tiny local model's
budget doesn't shrink a short-JSON call to the point of failure) and/or
**ceiling** (so a huge-context cloud model doesn't get asked for an
absurdly large response on a call that only ever needs a few hundred
tokens) should be layered on top of the raw fraction — `mod.rs:1901`'s
existing `(model_context_limit / 4).max(256)` is a real, already-shipped
example of exactly that floor pattern, worth reusing rather than
reinventing.

## 10. CORRECTION (2026-09-22, user-caught live) — the empty-response-despite-real-tokens bug is systemic, not one call site

**§1's "Fallback-chain wired?" column was materially misleading for #10 and
#11.** Live evidence, twice: `graphs.rs:491` (File Role Classification)
returned `tokens_used=Some(986)` then `tokens_used=Some(965)` on two
separate real orchestration runs, both with `response=""` — confirmed on
the second occurrence to be a genuine live OpenRouter call (a real
`OPENROUTER_API_KEY` was exported that session, the call completed in ~7s
with no fallback-WARN logged beforehand), ruling out "BitNet noise" as the
explanation.

**Real root cause, confirmed by reading the wire-protocol handlers
directly**: `assets/pipelines/general/prompt/main.rs`'s `call_openai_api`
(line 427-430) and `call_anthropic_api` (line ~343-346) each extract
response text and token count as two **independent** operations on the
same API response:
```rust
let content = result["choices"][0]["message"]["content"]
    .as_str().unwrap_or("").to_string();   // silently "" on ANY shape mismatch
let tokens = result["usage"]["total_tokens"].as_u64()...; // succeeds independently
```
A null `content`, a refusal field, a reasoning-only response, or `content`
shaped as an array instead of a string (all real OpenRouter free-tier
behaviors) all silently produce `response: ""` while `tokens_used` reports
real spend regardless. Same gap in both handlers.

**The scope correction**: checked exactly which of the ~20 real call sites
call `is_unusable_pipeline9_result` (`mod.rs:2272` — treats an `Ok`-but-
empty response the same as a hard error) *before* accepting a result.
**Only one does**: the primary step-execution dispatch
(`stages.rs:1737-1767` — the highest-volume call in the system, the one
that answers every real user request). Its own comment already names this
exact failure mode: *"Confirmed live this session (repeatedly, via the
methodology meta-loop): pipeline 9 (especially OpenRouter) can return `Ok`
with a genuinely empty `response` field — a real, recurring backend
behavior, not a hard error."* `stages.rs:356` (#10) and `stages.rs:948`
(#11) — the two sites §1 originally labeled "Yes" — only call
`try_fallback_chain` from an `Err(e) =>` match arm, with **no
`is_unusable_pipeline9_result` check anywhere** — they would silently
accept an empty-but-`Ok` response exactly like `graphs.rs:491` does. This
distinction was missed by two independent review passes (this doc's
original author-fork, and both CC's and ZCode's cross-verification of each
other's work) — both confirmed the "Yes" label was *present* without
checking what specifically it guarded against.

**Net: ~19 of ~20 real zero-shot call sites in this codebase are
structurally exposed to silently accepting a real-token-spend-but-empty-
content result**, with exactly one correctly-guarded reference
implementation already built, proven, and ready to copy. The fix pattern
(already live at `stages.rs:1737-1767`): wrap the call in an
`is_unusable_pipeline9_result` check, retry a bounded number of times, then
walk the fallback chain — never silently accept an empty result as if it
were a genuine "nothing to say" answer. Not implemented at the other 19
sites this pass — flagged to the user given severity (this degrades live
production results, not just a sizing inefficiency), awaiting a decision on
fix-now vs. continue-documenting.

> **RELATED, DISTINCT FINDING (2026-10-08)**: by coincidence of scope, this
> section's "~19 real sites" and a newly-found, separately-caused defect's
> "19 real sites" are the SAME population — every real call site in
> `src/orchestrator/*.rs` + `src/consciousness/assistant.rs` setting a JSON
> key named `"system_context"` (meant as the model's system-level
> grounding) was using a key `PromptInput` never reads; the real field is
> `system_prompt`. Fixed (renamed at all 19 sites). Confirmed with real
> ledger data: all 6 real `cause=confetti` call sites from this session's
> data were among the 19 — a 6-for-6 correlation, strong evidence this
> contributed to confetti specifically, not just general quality. This
> does NOT fix the empty-response gap this section documents (that needs
> the `is_unusable_pipeline9_result` wrap, still not done at 19 sites) —
> it's an independent defect that happened to affect an overlapping set of
> call sites. Full detail: `CHECKLIST.md`'s 2026-10-08 entry.

## 11. Does relationship data reach downstream stages, or is it write-only per request? (2026-09-22, investigation only)

> **RESOLVED 2026-09-22 (same day, later pass)**: the gap this section
> documents (AMT building and blueprint assignment never seeing a request's
> own file relationships) is FIXED. `file_relationship_summary` (real
> function, `src/orchestrator/stages.rs:208`) does exactly the "cheapest-
> correct fix" recommended at the end of this section — a direct per-id
> container fetch of `state.file_graphs`'s known ids, reading each one's
> real `relationships` array — and is now called from `build_amt_from_
> graphs` (`amt.rs:460-461`), `build_amt_layer_by_layer` (`amt.rs:1152-
> 1153`), and `stage_3_blueprint_assignment` (`stages.rs:391-392`). The
> `context_aggregation` seeding improvement (this section's other
> recommendation) also landed: `ForStep` gained `known_seed_ids: Vec<u64>`
> (`context_aggregation/main.rs:74`), merged into `traverse_from_seeds`
> alongside the keyword-search seeds. Kept below as the historical record of
> the investigation that found and scoped the fix.

The user's framing: text/relationship data is what lets content "find a
place to belong." This session already proved real `SimilarTo` edges get
created among a request's own attached files (`state.file_graphs`,
`src/orchestrator/mod.rs` STEP 0, `link_to_existing: true`). This section
traces whether that relationship data, once created, is actually READ by
anything else in the same request, or whether it's created and then
effectively write-only.

**Every real read site of `state.file_graphs` after STEP 0, checked
directly:**
- `graphs.rs:447` (File Role Classification prompt) — builds
  `file_summaries` from `path/graph_id/modality` only. **No relationship
  data.**
- `amt.rs:2119-2137` (`FileLayerContext`, fed into AMT building) —
  `file_path/modality/role/graph_id` only. **No relationship data.**
- `amt.rs:2139-2151` (`GraphLayerContext`, also fed into AMT building) —
  includes `cross_modal_edge_count` from `SessionGraphState`, but that's a
  bare **count**, not the actual edges (no target_id, confidence, or
  `discovered_via`). This is also for `state.modality_graphs` (the
  stage-4b mechanism), not `state.file_graphs` (STEP 0) — a different map
  entirely.
- `stages.rs:742-746` (`files_desc`, blueprint assignment prompt) — role
  labels from `classified_file_graphs` only. **No relationship data.**

**Conclusion: neither AMT building nor blueprint assignment — the two
stages that decide WHAT WORK TO DO — ever see the real relationship edges
among a request's own attached files.** They know the files exist, their
modality, and their classified role; they do not know "file A is
0.9-confident related to file B." The zero-shot simulation stage's
`related_names` (already documented in §1) is a fresh, independent,
whole-store keyword search — also not `state.file_graphs`-specific.

**One real exception, found in `context_aggregation`**
(`assets/pipelines/general/context_aggregation/main.rs`, used in stages
9-11 to assemble what an executing step actually sees): this pipeline DOES
walk real relationship edges — `traverse_from_seeds` (line ~215) issues a
real `ZSEIQuery::Traverse` (`mode: Structural`) from keyword-search seeds,
and its own comment states this "walks real Relation edges from the flat
keyword-search seeds, so genuinely related content... can be discovered
even when the step's own keywords only directly matched one side of that
relationship." **This directly contradicts `docs/LIVING_GRAPH_STATUS.md`
gap #1's "zero call sites" claim for the TraversalEngine mechanism** — not
re-investigated in full (out of this task's scope), but worth a fresh
look: either that gap is now stale (this looks like a same-session fix,
per the comment's own "fixed earlier tonight" phrasing), or `Traverse`
here routes through a different mechanism than the specific
`TraversalEngine` struct gap #1 names — needs disambiguating, not assumed
either way.

**But even this real mechanism is keyword-seeded, not
`state.file_graphs`-direct**: `seed_ids = search_containers_by_keywords(...)`
(line ~691) uses AMT-branch keywords + step description words — it does
NOT take `state.file_graphs`'s exact known graph_ids as seeds. In practice
this often works (a just-created file graph's own keywords usually
resemble the prompt's extracted keywords), but it's probabilistic
rediscovery, not a guaranteed direct link to the exact containers this
request itself just created.

**Recommended cheapest-correct fix, not implemented (investigation only
per scope)**: for AMT building and blueprint assignment specifically,
`state.file_graphs`'s graph_ids are already exactly known — no
search/discovery needed. A direct per-id container fetch (existing
`StoreAccess`/`ZSEIQuery::GetContainer` pattern, cheap, no traversal
required since the ids are in hand) reading each one's own
`relationships` array, then threading a short summary ("File A ↔ File B:
SimilarTo 0.9, via TextAnalysis") into the AMT-building and
blueprint-assignment prompts, closes the most consequential gap
(what-to-do decisions being relationship-blind) far more cheaply than
wiring the full `TraversalEngine` into two more stages. For
`context_aggregation`, the cheap improvement is additive: seed
`traverse_from_seeds` with `state.file_graphs`'s exact graph_ids
alongside the existing keyword-search seeds, rather than relying on
keyword rediscovery alone.

**CC independent verification (2026-09-22)**: read every cited site
directly before accepting this section. Confirmed exactly as reported:
`state.file_graphs` read sites (`amt.rs:2128`, `graphs.rs:447`,
`stages.rs:33`) — no relationship data at any of them; `jurisdiction_desc`
(below, §12) is rich but doesn't include `warnings`/`confirmations`.
**The TraversalEngine contradiction is real and resolved, not just
flagged**: traced the full call chain myself — `context_aggregation`'s
`traverse_from_seeds` issues `ZSEIQuery::Traverse`, which `src/zsei/
query.rs:129-131` dispatches to `traversal.traverse(...)`, which is the
literal `TraversalEngine` struct `docs/LIVING_GRAPH_STATUS.md` gap #1 calls
dead code — `TraversalMode::Structural` routes to
`TraversalEngine::structural_traversal` (`src/zsei/traversal.rs:48/154`).
This is a real, live call path, not a coincidentally-named parallel
mechanism. **`LIVING_GRAPH_STATUS.md` gap #1 is now stale** — corrected
there, not just noted here (see that doc's own delta section).

## 12. Context-depth audit — does jurisdiction/consciousness/AMT/graph-relationship context actually reach the calls that should see it? (2026-09-22, user-directed)

> **RESOLVED 2026-09-22 (same day, later pass)**: both confirmed real gaps
> below are FIXED. Gap #1 (`jurisdiction_desc` missing `warnings`/
> `confirmations`) and gap #2 (jurisdiction never reaching AMT/blueprint) are
> both closed by the same `jurisdiction_summary`/`file_relationship_summary`
> implementation pass referenced in §11's resolution note above —
> `jurisdiction_summary` (`stages.rs:135`) now renders the full
> `JurisdictionGateResult` including warnings/confirmations, and is called
> from all three "what work to do" functions (`amt.rs:460`, `amt.rs:1152`,
> `stages.rs:391`), not just the simulation prompt. Kept below as the
> historical record of the investigation.

User's framing: the Zero-Shot Simulation stage "is missing a lot," and consciousness/jurisdiction need to genuinely "run through the blueprint and AMT," not sit as thin disconnected checkpoints. Traced the real stage order and every prompt construction to separate confirmed gaps from things that are already fine.

**Real stage order** (`stages.rs:9-97`, confirmed by reading `execute_stages` directly): Jurisdiction Gate (stage 0, fully resolves matched/warnings/confirmations here) → Text Normalization → Gather Methodologies → File Classification → Initial Graph Creation → **Build AMT** (stage 5) → **Blueprint Assignment** (stage 6) → **Zero-Shot Simulation** (stage 7, this is where §1's row #11 lives) → **Consciousness Gate** (stage 8, the real decision). This ordering matters: jurisdiction's real outcome is fully known **before** AMT and blueprint even start; consciousness's real decision does **not exist yet** until after simulation. The two have structurally different "how much could realistically be threaded in earlier" ceilings — treating them as the same kind of gap would be wrong.

**Confirmed already fine, not a gap**: `jurisdiction_desc` (`stages.rs:757-790`, the simulation prompt's jurisdiction section) is genuinely rich, not a placeholder — it renders up to 5 real matched rules with their actual `condition`, `action`, and `source`, not just a match count. A prior pass (its own comment cites "user directive: pass as much real data as possible") already did real work here.

**Confirmed real gap #1 (cheap fix, same function, same `state`)**: `jurisdiction_desc` itself never surfaces `state.jurisdiction_gate_result`'s other two real fields — `warnings: Vec<String>` (the actual human-readable Warn messages) and `confirmations: Vec<(JurisdictionRule, GateResult)>` (each RequireConfirmation review's real `decision`/`reasoning`, once `decision_gate` is real — see §7). Right now the simulation sees *that* something was matched and its raw condition/action, but never the warning text or the confirmation review's own reasoning. Fix is pure string-building in the existing `match &state.jurisdiction_gate_result` block — no new call, no signature change.

**Confirmed real gap #2 (cheap fix, all three functions already take `state: &mut OrchestrationState`)**: jurisdiction's fully-resolved outcome **never reaches AMT building or blueprint assignment at all** — grepped `jurisdiction`/`state.jurisdiction_gate_result` across `amt.rs` and `stages.rs`: the only two hits outside jurisdiction.rs itself are `stages.rs:757` and `:920` (the simulation prompt). `build_amt_from_graphs` (`amt.rs:428`), `build_amt_layer_by_layer` (`amt.rs:1099`), and `stage_3_blueprint_assignment` (`stages.rs:121`) all already receive `state: &mut OrchestrationState` as a parameter — `state.jurisdiction_gate_result` is trivially reachable, it's just never read there. Practical effect: if a request matches a Warn or RequireConfirmation jurisdiction rule, neither the AMT branches nor the blueprint steps are shaped by that at all — the plan gets built in total ignorance, and only the simulation (which critiques a plan already finalized) ever sees it, too late to actually influence what gets planned. This is exactly the "run through the blueprint and AMT" gap the user named.

**Consciousness — thinner, but for a structural reason, not neglect**: `consciousness_desc` (`stages.rs:820-821`) is a one-line placeholder because there is genuinely nothing richer to say yet — the real Consciousness Gate decision happens at stage 8, strictly after simulation (stage 7). The boolean `state.request.consciousness_enabled` is the maximum real signal that exists before then. Threading that same boolean into AMT/blueprint (stages 5/6, both technically reachable the same way as jurisdiction above) is possible but low-value — it adds no information beyond what's already implicit in the request. **Not the same class of gap as jurisdiction's.** Separately confirmed as a positive: `state.request.consciousness_enabled` *does* reach step-execution context (`stages.rs:1471`, `context_aggregation`'s `ForStep` action, `"include_consciousness"` field) — consciousness isn't universally isolated, just isolated from AMT/blueprint specifically, same gap shape as jurisdiction's.

**Jurisdiction matching against the raw prompt is intentional, not a bug**: `jurisdiction.rs:269-273`'s own comment explains it matches `state.request.prompt.to_lowercase()` directly because this runs before `prompt_normalization`, specifically so a `Block` action can stop the request before any real processing happens. This is correct as designed — a fast-fail safety gate can't wait for AMT to exist. A **genuinely new** idea (not a wiring gap, a real architectural proposal): a *second*, later jurisdiction pass for Warn/RequireConfirmation tiers only (never Block, which must stay early) using the AMT's real intent breakdown instead of raw-prompt keywords — could catch subtler policy-relevant framing the first pass's keyword match misses. Flagging as a candidate, not recommending it be built without a real decision — it's new surface area, not "surface what's already there."

**Net**: 2 confirmed, cheap, mechanically-reachable gaps (jurisdiction → AMT/blueprint, and `jurisdiction_desc`'s missing `warnings`/`confirmations` fields) — both pure "read more of `state`" fixes, no new zero-shot call needed, no signature changes. 1 apparent gap (consciousness thinness) that's actually a structural non-issue given stage ordering. 1 new architectural proposal (a second, AMT-aware jurisdiction pass) explicitly flagged as a future decision, not a fix.

## 13. Silent truncation/dropping audit — does successful parsing ever drop real model output? (2026-09-22, user-directed)

The BitNet "confetti" bug (§3.6 of `TOP_DOWN_REVIEW_GUIDE.md`) proved a real class of failure: a technically-successful call can still lose real model output to bad extraction. This section audits every real JSON-extraction implementation in the codebase against the same risk — verified by direct read, not assumed from the confetti fix's framing.

**UPDATE (2026-09-22, later same day) — the systemic gap is now CLOSED, not just documented.** Everything below this line was true when first written; all three "not yet fixed" items have since landed:

- **`amt_loop.rs`/`meta_loop.rs`'s own extractors — FIXED.** Both gained real confetti detection (`extract_all_json_objects`, >1 candidate = confetti) wired into each file's own existing retry mechanism (cross-pass `attempts_before` escalation for `amt_loop.rs`, cycle-`continue` for `meta_loop.rs`). Directly relevant: `meta_loop.rs`'s version of this bug meant a leading empty `{}` in a confetti burst would silently read `has_decision_rules`/`has_heuristics` as false and discard a genuinely real BitNet draft later in the same response as "no real content" — indistinguishable from BitNet actually producing a shell. This is a plausible real explanation for this session's earlier "meta-loop discarding drafts as shells" observation — a mechanical extraction bug, not necessarily a model capability gap.
- **`stage_4_zero_shot_simulation`'s schema-drift — FIXED.** Real schema-flexible parsing added: tries the requested `step_predictions` array shape first, falls back to scanning `step_N`-keyed data (handling both structured and plain-string drifted values) when the array comes back empty, sorts by step index, logs when the recovery path fires. The long-documented BitNet drift no longer silently loses prediction data.
- **The systemic exposure across ALL `metered_execute_resilient` sites — CLOSED at the chokepoint, not per-site.** `is_unusable_pipeline9_result` (`mod.rs:2320`) now ALSO treats a confetti-shaped response (>1 non-empty candidate, object or array shape — new shared `extract_all_json_candidates_shared`, `mod.rs`, generalizing `decision_review.rs`'s object-only version to both shapes since some call sites parse arrays) as unusable, not just an empty one. Since every one of the ~15 real `metered_execute_resilient` call sites (plus the primary step-execution dispatch) already routes its retry/fallback decision through this one function, this retroactively protects all of them against confetti — including the two that use `parse_json_object` (`stage_3_blueprint_assignment`, `stage_4_zero_shot_simulation`) — WITHOUT touching those call sites individually. Confetti is now caught and retried/escalated before `parse_json_object`'s fragile span-based parse ever runs on it.
- **Real residual scope, correctly not claimed as fixed**: this closes the CONFETTI class specifically (multi-candidate responses) everywhere. It does NOT fix `parse_json_object`'s own naive `find('{')`-to-`rfind('}')` span logic for a genuinely single, non-confetti, malformed response (e.g. truncated JSON, a stray unmatched brace inside a single answer) — that narrower residual risk still exists at `stage_3_blueprint_assignment`/`stage_4_zero_shot_simulation` specifically, and converging `parse_json_object` onto the same balanced-scan discipline the other three implementations now share remains real, unclaimed follow-on work.
- Verified: `decision_review.rs`'s primary-attempt confetti check is unaffected (still its own local logic). Its FALLBACK step (`walk_fallback_chain_standalone`, which already calls `is_unusable_pipeline9_result` per-candidate) now gets confetti protection for the first time — previously only its primary attempt was checked, a fallback candidate's confetti response would have been silently accepted.

---

Original audit below, kept for history per this doc's additive convention:

**Four independent extractor implementations existed, not one shared one — confirmed by reading each (now three of the four gaps closed, see update above):**

1. **`decision_review.rs`'s `extract_all_json_objects`** — balanced-brace scan, returns ALL non-empty parseable candidates, empty `{}` explicitly filtered (`parsed.as_object().map(|o| !o.is_empty())`). The most robust of the four; this is where the confetti fix landed first.
2. **`amt_loop.rs:628`'s `extract_json_object`** — balanced-brace scan, first-candidate-only. **Now confetti-protected** (see update above); the extraction function itself is unchanged, but a real `extract_all_json_objects`-based detection gate runs before it's trusted.
3. **`meta_loop.rs:387`'s `extract_json_object`** — same, **now confetti-protected** the same way.
4. **`mod.rs:3124`'s `parse_json_object`** — the least robust of the four (naive first-`{`-to-last-`}` span, not a balanced scan), feeding `stage_3_blueprint_assignment` and `stage_4_zero_shot_simulation`. **Now transitively confetti-protected** via `is_unusable_pipeline9_result` (see update above) — confetti never reaches it. Its own naive-span logic for a single malformed response remains the real residual gap.

**The new general-purpose capture** (`metered_execute_resilient`'s `capture_zero_shot_call`, `{data_dir}/model_calls/zero_shot_calls.jsonl`, `mod.rs:2438-2523`, real `call_site`/model/tokens/retries/used_fallback/success fields) makes any remaining failures at these sites *visible* going forward, complementing the fixes above rather than substituting for them.

## Files

- `assets/pipelines/general/prompt/main.rs` — the contract implementation (see CONTRACTS.md §4)
- `assets/pipelines/consciousness/decision_gate/main.rs` — pipeline 39, the jurisdiction `RequireConfirmation` + Consciousness Gate contract (§6-7)
- `src/orchestrator/mod.rs` — `metered_execute`, `try_fallback_chain`, `try_meta_fallback_chain`, `walk_fallback_chain_standalone`, `is_unusable_pipeline9_result`, `confirm_yes_no_orch`, `on_step_complete`
- `src/orchestrator/stages.rs` — blueprint assignment, zero-shot simulation, step execution + coercion, web search decompose, methodology compliance check (§4)
- `src/orchestrator/amt.rs` — AMT layer building, methodology cross-reference, `load_methodology_rules_full`
- `src/orchestrator/amt_loop.rs`, `src/orchestrator/meta_loop.rs` — background-loop call sites with cross-pass escalation
- `src/orchestrator/response.rs` — response-graph rendering
- `src/orchestrator/jurisdiction.rs` — `resolve_confirmation_reviews`, `categorize_jurisdiction_matches` (§6)


## 14. 2026-11-02 addendum — call-route audit and output-cap policy

The 18-row inventory above is per-prompt and its line numbers have drifted. The authoritative *route* inventory (which guardrails each path has) is now `CALL_ROUTE_REGISTRY.md`. New or changed facts:

- **More call sites than the 18:** assistant digest (`assistant.rs`, `assistant_check_up`), I-Loop reflection (`i_loop_reflection`), decision review (pipeline 39 interception, own fallback walk), lane retry (`amt.rs`, `execute(9)`), sub-steps and strength-N votes (`stages.rs`). All go through the `Instrumented(DecisionReview(Registry))` executor on the walk; the background loops now use `Instrumented(Registry)` (fixed — they had been invisible to `call_spans.jsonl`).
- **Bypass fixed:** pipeline 16 (`zero_shot_simulation`) called OpenRouter directly; now routed through the prompt binary.
- **Dead path fixed:** 18 modality pipelines never reached the prompt binary (wrong env var name); now `OZONE_PROMPT_PIPELINE_PATH` first.
- **§9 flat `max_tokens` table is superseded:** the listed values are answer-length hints and are NOT sent to the provider (no response cap — see `CALL_ROUTE_REGISTRY.md` §2). Local runtimes are bounded by half the context window.


## 15. 2026-11-04 addendum — call contexts changed, no new LLM call sites, caps under audit

**No new model call sites were added this wave** (provider steps, capability-gap capture, tool health, marketplace and the meta ripple are all mechanical). What changed in EXISTING sites:

| Row | Change |
|---|---|
| #10 `stage_3_blueprint_assignment` | prompt gains **RULE → REQUIRED PROVIDERS** (the Stage 3 `tool_manifest`: the gathered methodologies' declared per-rule providers + status), **STEP TYPES** (`pipeline` \| `provider`) and the schema fields `step_type/provider/tool/args/rule_refs`; "a capability with no provider goes to `missing_capabilities` — captured, never papered over". Output is **host-validated** (`reconcile_tool_bindings`): unknown providers fall back to ordinary model steps + a recorded gap; declared providers are inserted as provider steps whether or not the model proposed them (the binding is authoritative). |
| #11 `stage_4_zero_shot_simulation` | the instruction "flag any step whose goal matches a registered capability" (which had NO slot in the output schema) is replaced by a **host-computed PROVIDER STEP AVAILABILITY** block (ready / degraded / missing); the model only judges the plan; availability facts are recorded as a thinking entry `Simulation — provider step checks`. |
| #17 `amt_loop` re-expansion, #18 `meta_loop` draft | prompts now start with `CURRENT TIME (UTC)`; #18's JSON schema asks for per-rule `requires` (providers) and, for `capability…` keyword gaps, drafts a methodology around how the missing capability is provided. Both loops are EVENT-DRIVEN (meta ripple), not timers. |
| I-Loop reflection (`i_loop.rs`) and assistant check-up (`assistant.rs`) | prompts start with `CURRENT TIME (UTC)`; every signal/finding is DATED with its age; the I-Loop's change-detection fingerprint uses ABSOLUTE timestamps. (Both call pipeline 9 through the same `PipelineExecutor`; neither is in the 18-row table above because they predate this audit's scope — add them when §1 is next regenerated.) |
| Stage 2 / prompt pipeline | per-request HTTP timeout is now `45 s + 1 s per 10 requested tokens` (cap 600 s) instead of a flat 120 s; oversize local prompts go through `-f <file>` (E2BIG). |

**§9 (flat `max_tokens` table) status:** the table still lists 16 flat literals (500/600/…/1000). Under the no-cap doctrine they are inert at the API (`effective_api_cap` returns None unless `OZONE_API_FORCE_MAX_TOKENS=1`) but they DO feed the new `request_timeout()` and local runtimes' sizing — see docs/DOCTRINE_VIOLATIONS_AUDIT_2026-11-04.md for the full catalog and the fix list.
**§13 (silent truncation/dropping) re-opened:** the same audit found content cuts in places this document did not cover (jurisdiction call gate 4,000 chars — FIXED 2026-11-04; tool-routing 200/2,000/4,000 chars — REMOVED; awaiting/decision-review/subject fields — see the audit).

## 16. 2026-11-05 addendum — methodology sufficiency review (2 NEW zero-shot call sites) + model-served filter

Operator: *"we should never skip due to no methodology … even if we find some we still identify if we need new ones or to modify the ones we have, like we do missing capabilities for tools and MCPs."* Before this, a methodology gap was recorded ONLY on a zero-match (≥3 keywords) in AMT enrich, with a 500-entry log cap; nothing judged whether the methodologies that WERE found were sufficient.

| Row | Site | Detached? | Input (nothing cut; trims to the model window are recorded) | Output |
|---|---|---|---|---|
| #19 `meta_loop_methodology_review` | `meta_loop::review_methodology_requests_once` | yes (meta loop, event-driven) | the request WHOLE + every gathered methodology WHOLE (container + content file) | JSON `{new_needed, new_reason, new_keywords, modify:[{id, reason}]}` — yes/no verdicts, **no confidence** |
| #20 `meta_loop_methodology_modify` | `meta_loop::modify_methodology_for_gap` | yes | request + the target methodology WHOLE + the review's reason | JSON additions only (`add_principles/heuristics/decision_rules(+requires)/keywords`) → pipeline 12 `Update` |

Flow: Stage 3 (`gather_methodologies`) queues EVERY request in `methodology_reviews.json` (`PromptOrchestrator::record_methodology_review`, non-blocking, meta ripple). The meta loop judges it (#19) and raises gaps with `kind` `new` / `modify` (`record_methodology_gap_ex`; `reason` + `request` stored). `new` gaps skip the "already covered by keyword match" shortcut and go through the existing draft call (#18, which now also receives the review's reason + request) → pipeline 12 `Create`. `modify` gaps run #20 → pipeline 12 `Update`.

**Pipeline 12 `Update` fixed:** it used to write a deltas-only content file the container never pointed at (additions silently lost). It is now a real read-merge-write: reads the current content file, merges (principles / heuristics / **decision rules with per-rule providers** / name / description / keywords), writes a NEW versioned file (old kept), repoints `storage.object_store_path`; the host's `UpdateContainer` snapshots the prior version. New input field `add_decision_rules`.

**Model-served filter (not a new call site):** the prompt binary (`assets/pipelines/general/prompt`) re-calls (≤3×) when `openrouter/*` SERVES a non-chat member (safety classifier, music, embedding, … same markers as `model_windows::NON_CHAT_ID_MARKERS`, now incl. `safety`, `classif`); the host also treats such a served member / a ledger-bad one (≥20 attempts, <25% success) as an unusable attempt and records a non-chat answer as a ledger FAILURE. `openrouter/free` stays the leading model; a proven `:free` pool model (≥30 attempts, ≥70% success) is tried only inside the `openrouter/free` slot, the chain order is unchanged.

**Update 2026-11-05 (late) — proven-in-slot moved into the prompt binary.** The `text` modality (Stage 2) and every nested modality pipeline call the prompt binary directly, bypassing the host's chain code. `assets/pipelines/general/prompt` now applies the rule itself for `openrouter/free`: if the ledger shows a `:free` model with ≥30 attempts and ≥70% success (still `is_free` in `model_catalog.json`, a chat model), it is called first; an error / empty / non-chat answer falls through to the router (which re-calls up to 3× on a non-chat member). Off switch: `OZONE_PROVEN_FIRST=0`. Today this selects `nvidia/nemotron-3-ultra-550b-a55b:free` (77% over 1,383 attempts; median 14 s vs the router's 10 s). Stage 2's text pipeline is the K-ALGORITHM "1×1 in order, dual-5× validated" design — a ONE-sentence request produced 18 sequential detect/validate calls in 9 minutes with the bare router; the validators reject on weak members' wrong YES/NO, so model quality drives Stage 2's duration.


## 17. 2026-11-07 — the strength-N VOTE audit + new call sites (operator: "ensure the 5x is used properly everywhere … we do not drop intelligence or zero-shot calls")

**Why the strength-N vote exists:** a yes/no judgement that GATES an action (accept an event as validated, merge two neighbourhoods, DROP a requirement) must not rest on one sample. `k_validation::confirm_consecutive_with` requires `strength` CONSECUTIVE agreeing answers; the first dissent fails the check; the first vote always gates. It is the system's assurance primitive ("strength is a parameter, not a law" — `DEFAULT_STRENGTH` 5). Honest limit recorded this session: votes run at temperature 0.0 (operator: a yes/no repeats), so against ONE model the 5 votes are near-duplicates — their value is failure-tolerance and, behind the `openrouter/free` router, member diversity; the proven-model rule narrows that diversity (cost/benefit is the operator's call; `[k_algorithms] validation_preset` now makes the strength a single switch).
**Audit (every vote site, host + pipelines, read from code):**
| Site | Question | Strength source (before → after) | Primitive |
|---|---|---|---|
| text `validate_section_event` (order + class) ×2 | is this the next section event / right class? | literal 5 → `configured_strength()` | `confirm_times_yes` → shared primitive |
| text `validate_paragraph` (order + boundary) ×2 | next paragraph / one coherent paragraph? | literal 5 → configured | same |
| text `validate_modality` (order + class) ×2 | next modality block / right class? | literal 5 → configured | same |
| text sentence order + correction ×2 | next sentence / correction valid? | literal 5 → configured | same |
| text duplicate-sentence check | is the candidate already captured? (5× NO) | **hand-rolled 5× loop (a second implementation, ignored the optimized route)** → `confirm_times_no(configured)` | now the shared primitive |
| text exhaustion confirmation | is the chunk exhausted? (5× NO) | literal 5 → configured | same |
| host `amt.rs` neighbourhood merge | same semantic neighbourhood? | literal 5 → configured | `confirm_yes_no_orch` → shared primitive |
| host `stages.rs` capability closure (NEW) | can the request be completed WITHOUT this capability? (5× YES = drop it) | configured from the start | `confirm_yes_no_orch` |
| modality relation inference (16 sensor modalities) | proposed relations | NOT a vote: one model call per window, then deterministic structural validation (`semantic_relations::validate*`: accepted/rejected sets) | by design |
**Wiring:** `[k_algorithms] validation_preset` (`strict-5` default / `lenient-3` / `paranoid-7`) → `KAlgorithms::set_validation_preset` → host exports `OZONE_VALIDATION_STRENGTH` at boot and on `/config/set` (`/config/get` reports `validation_strength`) → `k_validation::configured_strength()` read by every site. Before this the registry presets had NO live consumer and 12 sites hard-coded 5.
**Nothing was dropped:** diff vs HEAD of every call pattern (`metered_execute_resilient` labels, `capture_loop_model_call` labels, `execute(9`/`PROMPT_PIPELINE_ID`, vote primitives) across all changed host/pipeline/shared files shows **0 sites removed and 5 added**.
**New zero-shot call sites this stretch:** #19 `meta_loop_methodology_review` (chunked by the reading model's window), #20 `meta_loop_methodology_modify`, #21 `capability_closure_draft` (stages.rs; drafts ONE methodology for a necessary missing capability, pipeline 12 `Create`), #22 `capability_closure_necessity` (the 5× yes/no vote via `confirm_yes_no_orch`; ledger label is the vote's own `walk:pipeline-9`). Request-term hygiene and the relevance-first floor are deterministic (no call). Analysis reuse removes calls on repeat content (Stage 2), it does not remove any call site.

**#23–#25 (2026-11-07, uncompiled):** #23 `rule_gate` — vote "does this declared rule clearly NOT apply to the request?" (stages.rs, before provider steps; drop needs strength-N YES); #24 `methodology_relevance` — vote "does this gathered methodology clearly NOT apply?" (mod.rs Stage 3; never empties the gather); #25 `provider_tool_choice` — which tool of a multi-tool provider fits the step (stages.rs, only when word overlap matched none). The feasibility re-plan re-runs existing Stage 6/7 calls (no new site).

## 18. Call-site KEY TABLE (E19, 2026-11-07) — every ledger/capture label → its code site (closes REVIEW_ALIGNMENT B1: 10 labels were undocumented)
The label is the call-site key stored in `model_ledger.jsonl`; walk-level votes carry the vote's own label `walk:pipeline-9`, so a vote's question is identified here by its site, not by label.
| Label | Site | Purpose |
|---|---|---|
| `amt_detail_extraction` | amt.rs:1727 | AMT intent/detail extraction |
| `amt_reexpansion` | amt_loop.rs:839 | AMT loop re-expansion of a branch |
| `context_compaction` | stages.rs:3238 | step-context compaction to the reading model's window |
| `keyword_reask` | mod.rs:2506 | E16: re-ask for search keywords when extraction left <3 usable |
| `meta_loop_draft` | meta_loop.rs:701, 745 | meta loop drafts a new methodology for a gap |
| `methodology_domain_id` | amt.rs:3893 | methodology domain identification |
| `methodology_synthesis` | amt.rs:3959 | methodology synthesis |
| `on_step_complete_alignment` | mod.rs:5193 | alignment check after a step completes |
| `response_graph_render` | response.rs:312 | response graph render |
| `web_search_decompose` | stages.rs:2921, 2933 | multi-part web search query decomposition |
| `provider_tool_choice` | stages.rs:2832 | E17: which tool of a multi-tool provider fits the step |
| `capability_closure_draft` | stages.rs:902 | #21 methodology drafted for a necessary missing capability |
| `capability_provider_match` | stages.rs (match_registered_provider) | #22 a missing capability resolved to a REGISTERED provider id (pick from the enumerated registry + strength-N confirmation) |
| `voice_profile_select` | voice_loop.rs (select_voice; confirmation = strength-N votes) | #23 the consciousness chooses its voice per response from the VoiceProfile graph (index + graph reach), adjusts within ranges or proposes a new profile |
| `resume_resimulation` | run_checkpoint.rs (resimulate_after_failure) | #24 a failure-paused run, on resume, is re-simulated with what failed: continue / redo_from an earlier step / adjust remaining steps |
| `meta_loop_methodology_review` / `_modify` | meta_loop.rs | #19/#20 sufficiency review / modify |
Votes (no own label; site = the question): `rule_gate` (stages.rs `judge_rule_applicability` / `rule_gate_rounds` — SUPERSEDES the per-rule E14 `gate_rule_applicability`, removed 2026-11-10; see §20), `methodology_relevance` (mod.rs Stage 3 relevance filter), capability necessity (stages.rs `close_capability_gaps`), AMT neighbourhood merge (amt.rs), text-modality validations (text main.rs). Deterministic, no call: E18 methodology quality audit (meta_loop.rs `audit_methodology_quality_once`).

## 19. 2026-11-08 — keyword program call sites (uncompiled)
| # | Label / site | Kind | Purpose |
|---|---|---|---|
| 26 | `keyword_settle` (`keyword_settle.rs`, one call per unsettled container, via the meta loop; chunked to the reading model's window by `assemble`) | zero-shot, adds only | EXPANSION (synonyms / aliases / request phrasings / translations). **[2026-11-10: the "proposed non-keywords" half is REMOVED — validation is row 28; the call now runs AFTER Pass V1, seeded with validated terms only, and only for Methodology / Blueprint / Pipeline / McpEntity — see §20 row 29]** |
| 27 | `keyword_keeper` vote (`keyword_settle.rs::vote_not_keyword`, ledger label = the vote's own `walk:pipeline-9`) | strength-N yes/no, **drop only on unanimous YES** | "is X NOT a true keyword for this container?" — every vote also logged as a judgment sample |
Deterministic (no call): hit/judgment logging, rollup, dataset builder, token-aware search, v0 rank key, encoder/ranker inference, training (pipeline 17, pure Rust). Retired: the keyword-overlap stubs in pipeline 17. E20–E24 (ZERO_SHOT_EXPANSION_GUIDE) are now implemented in source (E20 = settlement Pass A, E21 = Pass B, E22 = Pass C, E24 = extraction shape validation; E23 request-side expansion = the existing E16 re-ask, not yet routed through Pass C).

## 20. 2026-11-10 — validation gate + rule gate call sites (PARSE-ONLY unless marked; no call is removed except the superseded E14)
| # | Label / site | Kind | Purpose |
|---|---|---|---|
| 28 | `keyword_validate` (`keyword_settle.rs::validate_terms`; TESTED + DEPLOYED on the EU) | batched strength-N rounds, ASYMMETRIC (stored term: removed only if EVERY round says NO, one YES keeps; new candidate: stored only if EVERY round says YES; no readable content = no removal) | "is this a true keyword for THIS container?" per numbered term; one call carries many terms (chunked to the window), each round a different rotation; judgments logged with the round |
| 29 | `keyword_settle` expansion (`keyword_settle.rs` Pass B; reworked) | zero-shot, adds candidates only | request phrasings / synonyms / translations NOT already listed, seeded with VALIDATED terms only, only for Methodology / Blueprint / Pipeline / McpEntity (JurisdictionRuleSet is never gated); candidates are NOT stored until Pass V2 passes them |
| 30 | `rule_gate` rounds (`stages.rs::rule_gate_rounds`, run AFTER the blueprint draft and before `audit_rule_refs` — MOVED 2026-11-10, see §21 — concurrently per methodology; PARSE-ONLY) | batched strength-N rounds, a rule is left out only if EVERY round says "clearly not" | "which of this methodology's rules clearly do NOT apply to the request and its AMT branches?" AND (same call, §21) "does each citing step carry out the rule it cites?" — replaces the late per-rule E14 vote |
| 31 | `offer_review` (`offer_review.rs::one_round`, loop every 2 min, only with `marketplace_accept_offers` (alias `auto_broadcast_sync`); gets `matches_wanted` for tool/pipeline offers; PARSE-ONLY) | batched-by-offer strength-N rounds, ADVISORY | "is this marketplace offer useful to add to this instance?" from the manifest alone; `download` / `ignore` only on unanimity, else `review`; identical content (name + hash) is decided deterministically with no call; recorded in `peer_offer_reviews.json`, never acts |
Deterministic (no call): write-time keyword gate (`keyword_program::gate_keywords_on_write`), blueprint citation gate (`stages.rs::audit_rule_refs`), refinement notification (`meta_loop::record_refinement_candidate`), jurisdiction match → warning mapping, the NETWORK DOOR (`network::sanitize_marketplace_message`: allow-list + shape validation of every inbound marketplace message). Shared text: `KEYWORD_RULES` (shared contract) in the prompts of text extraction, keyword re-ask, methodology draft / modify, capability draft, expansion and validation.

## 21. 2026-11-10 (late) — rule gate relocation (no new call site)
`rule_gate` (stages.rs `judge_rule_applicability` / `rule_gate_rounds`) now runs AFTER the blueprint draft, before `audit_rule_refs`, and answers two questions in the one batched call per methodology per round: applicability (which rules CLEARLY do not apply) and step fidelity (does each citing step carry out its rule). Both are asymmetric: removal needs EVERY round's "no"; a failed/unanswered call removes nothing. Samples: `rule_applicability`, `rule_step_fidelity` (all judged citations). Call count: unchanged (one per methodology per round).

## 22. 2026-11-10 (late) — refinement action call sites (PARSE-ONLY)
| # | Site | Shape | Question / use |
|---|---|---|---|
| 32 | `meta_loop_refinement_vote` (`meta_loop.rs::act_on_refinement_candidates`) | batched per methodology, strength-N rounds, asymmetric: a rule is split out only if EVERY round says "different concern"; unanswered / failed = no action | "does this rule belong to this methodology's own concern, or to a different focused one?" — sees the whole body, the rule and the request terms it was flagged on; samples `refinement_split` |
| 33 | `meta_loop_refinement_draft` (`meta_loop.rs::draft_focused_methodology`) | one call per surviving rule | restate the rule as a standalone methodology using ONLY the original's content; a shell is never created |
Deterministic (no call): the work-order tree (`work_order.rs`, `task/mod.rs` work-order section) — items ticked by real events, completion derived.

## 23. 2026-11-10 (late) — tool creation on an identified need (PARSE-ONLY)
| # | site | calls | question / output |
|---|---|---|---|
| 34 | `capability_tool_draft` (`stages.rs::create_tool_for_capability`, E30) | ONE call per gap judged necessary, after the methodology draft; no strength-N (additive creation) | "specify ONE small, general, reusable tool providing this capability" → `{description, capabilities, language:"javascript", input_contract, output_contract, implementation}` or `{"skip":true}`; parsed by `tool_creation::parse_spec`; samples: `capability_tool_draft` (yes = a real tool was created); hit event `tool_created`. Kill switch `OZONE_TOOL_CREATION=off`. |

> 2026-11-11 note (fork X): rows 31 (`offer_review`, gated by `marketplace_accept_offers`) and 34 (`capability_tool_draft`, kill switch `OZONE_TOOL_CREATION`) stay PARSE-ONLY; per the operator ruling (CHECKLIST L81) their switches default ON in code (the tool-creation kill switch already does; the marketplace gate does not yet). Enable tool creation only after the 7 nonexistent `requires` providers are fixed (CHECKLIST L85).

> 2026-11-11 final capture additions (CHECKLIST L98, L94): **`tool_publish_privacy`** (`stages.rs::create_tool_for_capability`, strength-N vote before a created tool's finding is published; no = withheld, gap event `publish_withheld`; PARSE-ONLY). **`file_role_classification`** (`graphs.rs`, metered call that appends the file's role as a walk semantic layer; was missing from this registry). **`methodology_compliance_check`** (`stages.rs`, was missing from this registry). Switch ruling: all feature switches default ON in code (L88) — supersedes the 2026-11-11 fork-X note above that the marketplace gate was not yet on.

## 24. 2026-11-15 — jurisdiction review (always-run, action-triggered) — COMPILED · LIVE-VERIFIED on the DR host with the agent as the model
| # | site | calls | question / output |
|---|---|---|---|
| 35 | `jurisdiction_review` (`decision_review.rs::DecisionReviewExecutor::jurisdiction_review`, reached as pipeline 39 action `"JurisdictionReview"` from `jurisdiction.rs::resolve_jurisdiction_review`; entry points: intake (stage 0 soft run), resolved plan (stage 8b full run, alongside simulation + consciousness gate), walk expansion re-run, and external calls of action classes — authoring pipelines 12/14/32, web search 56, prompt 9, MCP tool calls) | per context CHUNK (window-sized, never cut): strength-N sequential votes; asymmetric — the first Allow ends the chunk, a restriction needs N agreeing votes; per-call-site model via `[jurisdiction] review_model`; `max_tokens` unset | "is this ACTION truly a jurisdictional matter under these indexed laws, in its FULL context?" → `{decision: Allow\|Warn\|Block, cited:[law ids], reasoning}`. A Warn/Block without a valid cited law id counts as Allow (no evidence = no restriction). Conflicting decisions in one answer = confetti: caught whole (`model_calls/confetti_catch.jsonl`), the vote is not obtained, the review AWAITS. No confidence anywhere. An unjudged review AWAITS (durable `jurisdiction_review` awaiting item, backoff + hub wake) — never "blocked", never a default Allow. Verdict reuse: Block by content hash; Allow by content hash + rule-set fingerprint. NOT keyword-triggered: keywords only RETRIEVE candidate laws, which are listed first before the rest of the applicable corpus |
Context received: the action description; the FULL context (plan, AMT intents/branches/details incl. re-expansions, methodology rules judged, standing outline; for calls: the whole input); the law evidence (`L<n>`: scope, topic, source, retrieved text). Not yet: law text from J1 (full-text index), content↔ruleset graph edges (J3b). The model transport hop of an MCP/agent model is NOT reviewed again (recursion guard).

## 25. 2026-11-15 — call-site coverage check from the GL-P1 golden walk (task 322, trace 84e46ac107db49ac) — OBSERVED, nothing removed
The walk put 133 host-issued requests to the agent-provider model (agent_requests.jsonl). None was invented by the agent; the agent only answered. Mapped to sites:
| Requests | Kind | Site | In this registry before today? |
|---|---|---|---|
| 95 | rule relevance ("which rules clearly do not apply", strength-N repeats per methodology) | stages.rs `judge_rule_applicability` / `rule_gate` (§18 votes) | yes (vote) |
| 9 / 8 / 3 | text modality: grammar extraction / sentence relationships / step answers | text main.rs `grammar_extraction_task` (5867), `extract_grammar_from_graphs` (6327); step = pipeline 9 | text calls NO; step yes |
| 1 each | text modality: `extract_next_section_event` (3216), `extract_next_paragraph` (3527), `validate_paragraph` (3596), `extract_next_modality` (3784), `clean_chunk` (4165), `extract_entities_from_text` (4400), `extract_topics_attempt` (4489), `list_sentences_for_paragraph` (5626) | assets/pipelines/modalities/text/main.rs | NO — not listed as call sites |
| 2 | jurisdiction review (§24) | jurisdiction.rs `resolve_jurisdiction_review` | yes |
| 1 each | branch discovery, blueprint, simulation, consciousness gate, response render, 2 compliance checks | §1/§18 | yes |
Gaps found (recorded, not fixed): (a) the text-modality pipeline's ten extraction prompts are call sites with no row here; (b) their ledger rows (pipeline_zero_shot_calls.jsonl) all carry the single label `llm_execute`, so the site cannot be told from the ledger — the same defect REVIEW_ALIGNMENT B1 found for `walk:pipeline-9`; (c) `amt_branch_graph_native` (amt.rs:1188) is still not in the §18 key table; (d) the host ledger (zero_shot_calls.jsonl) shows 18 rows for this trace against 133 agent requests, because votes and pipeline-internal calls are captured elsewhere; no single place counts every call. Fix direction (not built): each pipeline call passes its function name as the ledger site; a test diffs code sites ⟷ ledger labels ⟷ this registry.

## 26. 2026-11-15 — text-modality call sites NAMED (COMPILED; the label change is not yet live-observed) — closes the §25 gaps
`assets/pipelines/modalities/text/main.rs`: `llm_execute` is now `llm_execute_at(site, pipeline_id, input)`; every call passes its own site, and the ledger row (`model_calls/pipeline_zero_shot_calls.jsonl`, field `call_site`) carries it. Nothing was removed; each call keeps its prompt, retry and parsing. Three sites called `self.executor.execute` directly, so they had NO ledger row and NO inner retry; they go through the same path now (this also meters them in `llm_calls`/`tokens_used`).
| Site label | Function | Question asked |
|---|---|---|
| `text_yes_no_vote` | `ask_yes_no` | strict YES/NO validation vote (strength-N) |
| `text_next_sentence` | `extract_next_sentence` | next sentence boundary |
| `text_section_event` | `extract_next_section_event` | next section/subsection marker |
| `text_paragraph` | `extract_next_paragraph` | next paragraph boundary (validated by `text_yes_no_vote`) |
| `text_embedded_modality` | `extract_next_modality` | embedded non-prose content |
| `text_grammar_relationships` | `extract_grammar_relationships_from_text` | grammar relationships within text |
| `text_clean_chunk` | `clean_chunk` | clean/normalize a chunk (was uncaptured, no retry) |
| `text_keywords` | `extract_keywords_attempt` | keywords |
| `text_entities` | `extract_entities_from_text` | named entities (was uncaptured, no retry) |
| `text_topics` | `extract_topics_attempt` | topics/themes |
| `text_sentence_list` | `list_sentences_for_paragraph` | list and grammar-correct sentences of a span |
| `text_grammar_extraction` | `grammar_extraction_task` (via `llm_execute_task`) | grammatical structure of one sentence |
| `text_sentence_relationships` | `extract_grammar_from_graphs` | relationships between a sentence and the following ones |
| `text_omex_parser` | `process_chunk_omex` | OMEX text parser pipeline call |
| `text_sentiment` | `analyze_sentiment` | sentiment (was uncaptured, no retry) |
Other modality pipelines label every call `llm_zero_shot` with `pipeline` = the modality, one call function each (distinguishable by `pipeline`). Host labels still missing from the §18 key table: `amt_branch_graph_native` (amt.rs:1188, per-branch graph-native discovery, 6 calls in the golden walk), `amt_branch_generation`, `amt_intent_extraction`, `amt_cross_ref` (REVIEW_ALIGNMENT B1 counts). Drift test: `tests/call_site_registry.rs` fails when a `llm_execute_at("…")` site is missing here, when a bare `llm_execute` label returns, or when a `llm_execute_at` call bypasses naming.
Related findings fixed the same day: (1) the related-blueprint line in the AMT prompt said "(0 steps)" for a 3-step blueprint (it counted child containers; the steps live in the body file) — it now lists the step descriptions (amt.rs, `read_blueprint_body` made `pub(crate)`); compiled and lib-tested 340/340, host NOT restarted so it is not live. Open, not fixed: the text pipeline test `test_create_and_query_graph` writes to the live host (refused here with "valid session_token required") — a test-isolation defect (#572).
Host key-table additions (§18 rows that were missing; sites verified in the code 2026-11-15): `amt_branch_graph_native` | amt.rs:1188 | per-branch graph-native branch discovery; `amt_branch_generation` | amt.rs:1721 | branch generation for an intent; `amt_intent_extraction` | amt.rs:1555 (warn site; the call is in the same function) | intent extraction, held and re-asked on failure; `amt_cross_ref` | amt.rs:2279/2300 | cross-reference verdict between branches, unparseable verdict recorded, never assumed absent.
Methodology added for this class of change (2026-11-15, applied through pipeline 12; draft docs/evidence/methodology-final/drafts/59_…json, ledger docs/evidence/methodology-final/applied_59.json): "Every Model Call Names Its Site, Passes the Capture Path and Has a Registry Row" = container 40772 (version 1).

## 27. 2026-11-16 — legal knowledge review pass (NO model call, so no new call site)
`src/orchestrator/jurisdiction/legal_review.rs`, run once per methodology meta-loop pass: deterministic scan of the instance's U.N./global, national, local (incl. `eu`) rules and declared requirements; writes `legal_review_queue.json`. The re-check it asks for is a normal walk (its calls are the registered walk call sites, the page read is a browser tool call through `/mcp/call`). Records are the append-only `legal_review_log.jsonl`. Routes: `GET /jurisdiction/review_queue`, `POST /jurisdiction/review/record`. Methodology "Legal Knowledge Is Sourced From the Official Text, Captured as Text, Scoped and Reviewed on a Schedule" = container 40891 (draft 60, ledger docs/evidence/methodology-final/applied_60.json). Guide: docs/LEGAL_KNOWLEDGE_GUIDE.md.

## 28. 2026-11-16 — the call-graph extractor now sees every site the ledger shows; one unregistered pipeline site added
`tools/call-graph/extract_system_call_graph.mjs` gained (a) the AMT branch-discovery wrapper (`amt_branch_graph_native`, `amt_branch_generation`) and sites named only in their failure log (`amt_intent_extraction`, `amt_cross_ref`), (b) the meta loop's passes in run order, with `model_call: false` for the deterministic ones (quality audit, refinement report, `legal knowledge review queue`), and (c) a `pipelines` graph: every model call a modality pipeline makes, by the site name its ledger row carries (text 15 named sites, one `llm_zero_shot` site per other modality that has one, math `resolve_implicit_step_references`). The asset now has 5 graph keys' worth: walk 56 nodes, loops 21, pipelines 54, routes 69. `tests/call_site_registry.rs` fails when ANY call site in the asset has no row here.
| Label | Site | Purpose |
|---|---|---|
| `resolve_implicit_step_references` | assets/pipelines/modalities/math/main.rs:1969 | E7 (ZERO_SHOT_EXPANSION_GUIDE): LLM resolution of a proof step's implicit reference to an earlier step, only when the mechanical (regex) citation found none |
Observed in code, NOT a call site (so not listed): modalities that carry no model-call helper (code, image, audio, video, chemistry, dna, eeg, document…) appear in the pipelines graph only if they contain one of the three call patterns.

## 29. 2026-11-16 — graph wiring, retrieval reach, legal-text links, confetti review queue (NO model call, so no new call site)
`src/orchestrator/method_graph.rs`, run in every methodology meta-loop pass (shown in the call-graph `loops` tab as deterministic passes): `wire_methodology_references_once` (a methodology that names another by its full name gains `References`, the named one gains `ReferencedBy`; additive, idempotent, kill switch `OZONE_METHOD_GRAPH=off`), `wire_legal_text_links_once` (a legal-review record with `graph_container_id` links the scope's `JurisdictionRuleSet` to that text graph), `report_retrieval_reach_once` (`retrieval_reach_report.json`: reference edges whose target keyword search from the same methodology also finds vs. only the graph reaches, with the time of each path), `review_confetti_catches_once` (every row of `model_calls/confetti_catch.jsonl` → `confetti_review_queue.jsonl`, cursor `confetti_review_cursor.json`; closes #528's queue half). `span_out.rs` now weights `ReferencedBy` like `References`. Methodology "Related Knowledge Is Linked by Explicit Reference and Reached Through the Graph, Keywords Seed It" = draft 61.

## 30. 2026-11-16 — the gates' model calls in the call graph; window-fit chunking
(1) Call graph: the consciousness gate and both jurisdiction gates hand their review to the decision-review wrapper (`execute(39, …)`), which runs the strength-N votes through `inner.execute(9, …)` at the sites it routes by name. The extractor could not follow that hand-off, so these gates, the heaviest model users in the walk, showed no model call. It now registers the wrapper's own sites (`decision_review` decision_review.rs:429, `jurisdiction_review` :659) and attaches every caller of `execute(39` to the site its action selects: `stage_5_consciousness_gate → decision_review`; `stage_jurisdiction_gate` (intake, soft run) and `stage_jurisdiction_full_gate` (resolved plan) `→ resolve_jurisdiction_review → jurisdiction_review`; beside `stage_4_zero_shot_simulation → zero_shot_simulation`, in stage order. Walk graph 60 nodes / 67 edges. For the operator: the intake gate DOES run a model review (the soft run decided 2026-11-15); if intake should only check the instance's own setup, that is a ruling to make.
(2) Window-fit chunking (`src/orchestrator/window_chunk.rs`, called from `run_one_candidate`): a prompt the candidate's window cannot hold is read in window-sized parts (head and tail kept whole, notes per part, final call on head + notes + tail; a pass that does not shorten the text fails loudly; nothing truncated). Found live: a 16,723-token step prompt was sent to the 4K-context BitNet model. Not a new call site (the same call re-issued as parts through the same executor); compiled and unit-tested (cuts are exact, parts fit), NOT live-observed. Primary-attempt calls are not chunked here (their windows are large); lane-split branch discovery keeps its own splitting.

## 31. 2026-11-16 — P2P legal connection check, review-only-when-graphed, agent self-declaration (NO model call, so no new call site)
`src/orchestrator/p2p_legal.rs`: `POST /network/approve-peer {peer_id, region?}` — when the operator names the peer's jurisdiction, the region joins the policy's `nexus_jurisdictions`, the connection check lists the legal content this instance holds for it (and lacks), the requirements that apply and which are unaccepted, and a sync plan (U.N./global rule sets first, then the region's); unaccepted requirements HOLD the approval (awaiting item `p2p_connect:<region>`); once accepted, the same call approves. Legal review: a source counts as reviewed only when its record carries the text graph it captured (`graph_container_id`) and `captured_as` (page | pdf | document | both | other_text); `support_urls` records extra official URLs; an unreachable page is an attempt. Agent provider rows carry an optional `declared` object (model id, thinking effort, billing class, context window if known) — declared by the agent, whitelisted, never verified, never used for routing. Findings: docs/GRAPH_VS_KEYWORD_FINDINGS_2026-11-16.md.

## 32. 2026-11-16 — per-walk model from request state, date line, exact-name methodology reuse, hybrid gather, adjacency index (call sites changed, none added)
(1) `metered_execute_resilient_inner` now applies the walk's own model (`state.request.model_config`) to any labelled call that carries no override, so a spawned task that loses the trace task-local cannot drop it (found live: `blueprint_assignment` ran openrouter/free in a walk submitted with model=claude-code). (2) The same function adds `Today's date (UTC): YYYY-MM-DD.` to every host call site's system prompt (date-level on purpose: stored answers and agent-request adoption are keyed on prompt content). Pipeline-internal calls (text, math) do not get it. (3) `methodology_synthesis` (amt.rs, domain → methodology): before synthesizing it now looks for a methodology with the domain's EXACT NAME (`methodology_id_by_name`); the keyword-only check never found the methodology a previous walk had synthesized, which is why six "Version Control and History" copies exist. (4) Stage 3 gather (`gather_methodologies`): after the keyword gather and floor, the in-memory adjacency index (`method_graph::expand_by_edges`) adds methodologies the gathered ones cite or are cited by, provenance `edge:<kind> from <seed>` recorded as a hit event; the E13 relevance filter then judges the union; `retrieval_ab.jsonl` gets one row per walk (keyword_gathered, edge_added, kept_after_filter, edge_added_and_kept). (5) Meta loop passes added: `wire_duplicate_and_category_edges_once` (SimilarTo between same-named copies, PartOf/Contains to the Category whose name equals a topic), `refresh_adjacency_once`, confetti report by site (`confetti_report.json`). (6) The AMT re-expansion loop passes run under a tick (`amt_loop`, woken by Interval or GraphRipple, time since the previous pass). No new model call site.

## 33. 2026-11-16 — provider identity: one new call site, `capability_provider_match`; provider containers and edges (deterministic)
**Why** (found live by the Ley 172-13 capture walk): a methodology rule required provider `browser`, the registry knows `browser-mcp`; the string comparison reported a registered, running tool as MISSING and the walk paused trying to create one. A spelling patch (`-mcp`) was tried and rejected as the same bug — the fix is identity.
**New call site** `capability_provider_match` (stages.rs `match_registered_provider`, called first in `close_capability_gaps`): ONE zero-shot call picks provider ids from the ENUMERATED registry (`provider_graph::provider_menu`; an id not in the registry is discarded, so none can be invented), then each pick is confirmed by strength-N yes/no votes (judgment kind `capability_provider_match`, fed to the hits store). A confirmed pick is recorded once in `zsei_data/provider_graph.json` (text → provider id, by, at, reason; append-only history) — asked once, auditable, removable. Exact provider id / exact tool name / a recorded resolution need no call. `Ok(None)` = a real gap (the existing necessity judgment + methodology/tool closure continues unchanged). A failed call returns `Err` (the walk pauses and retries — no skip).
**Drafting prompt** (`capability_closure_draft`): the registry is shown as `provider_id <id> — tools … — does …` and the model is told to copy the id exactly (it selects, it does not recall a name).
**Graph** (`src/orchestrator/provider_graph.rs`, NO model call): `ContainerType::McpProvider` (97) — one container per registered provider id (ledger provider id → container id); meta-loop pass `wire_provider_edges_once` links each methodology whose rule requires a resolvable provider to that container (`DependsOn`, reverse `ReferencedBy`), additive and idempotent; unresolved requirements are counted as gaps. Never announced to peers. ONE resolver (`resolve_provider_id`) is used by `tool_binding::find_provider`, `reconcile_tool_bindings` and the simulation provider check — no site compares names itself.
**Fan-out check**: the call adds at most 1 pick call + (number of picks) confirmations per missing capability, only when the requirement is not an exact registry identity; closure drafting/tool creation is unchanged for genuine gaps.

## 34. 2026-11-17 — the consciousness's voice: call site #23 `voice_profile_select` (+ its strength-N confirmation), VoiceProfile graph, voice loop
`src/consciousness/voice_loop.rs`, spawned beside the assistant loop (`CallPriority::Loop`, model = `[models.meta_fallback]`, i.e. the loops' model), active only when `[voice] consciousness_speech = "local"`.
**Why** (operator 2026-11-17): the Voice Box is the consciousness's own expression; its voice must be a native judgment tied into the call sites, the graph and the index — not a fixed setting or a deterministic mapping.
**Call site** `voice_profile_select` (ledger label via `capture_loop_model_call`): shown the whole consciousness response it will speak, its real emotional state + triggers (`emotional_state.json`), its last 5 experiences (`experiences.json`), the last 5 utterances (`voice/spoken.jsonl`) and the candidate profiles; returns a `profile_id` from the ENUMERATED list (anything else is discarded), optional numeric adjustments (clamped to the renderer's ranges), or a NEW profile it proposes (name + ≥ 4 numeric fields, clamped; created as a `VoiceProfile` container, reusable). The choice is then CONFIRMED by strength-N yes/no votes (judgment kind `voice_profile_select` → hits store; votes carry no own label). Not confirmed twice → the response is NOT spoken (`outcome: no-confirmed-voice` row, loud log): there is no static fallback voice. A failed selection call leaves the cursor unmoved (retried next tick — no skip).
**Candidates = index + graph, not a list**: `search_ranked` over `VoiceProfile` containers (emotion primary, valence/arousal words, source tokens) + graph reach through past utterances (`Experience` containers keyed `voice-utterance` + emotion, linked `References` → profile used and → the insight voiced, reverse `ReferencedBy` on the profile). Every candidate shows why it surfaced (index match / graph reach / available).
**Graph/index entities**: `ContainerType::VoiceProfile` (98; global knowledge scope, never announced), keywords generated from the profile's numbers (deep/high, slow/fast, bright/dark/warm, whisper, calm/soft, animated, breathy, energetic), seeded from the renderer's own definitions (`GetProfiles`) so nothing is duplicated; durable name→container ledger `voice/profile_containers.json`.
**History** (guide §7 "voice history records what was actually spoken"): `voice/spoken.jsonl` rows `spoken | superseded | no-confirmed-voice | render-failed` with profile, adjustments, reason, played_locally, utterance + response container ids; a response skipped because a newer one arrived inside `consciousness_gap_secs` is recorded `superseded`.
**Fan-out check**: ≤ 1 selection (+1 retry) + N confirmation votes per spoken response, at most one spoken response per `consciousness_gap_secs` (default 120 s) — a bounded, rare cost; nothing speaks the backlog on first start (cursor starts at the end of the record file).

## 35. 2026-11-17 — failure-aware re-simulation on resume: call site #24 `resume_resimulation`; chat turns as consciousness signals (no model call of their own)
**Call site** `resume_resimulation` (`run_checkpoint.rs::resimulate_after_failure`, via `metered_execute_resilient`, the walk's own model): when a failure-paused task is resumed, ONE judgment sees the request, the whole plan with each step marked DONE / FAILED / pending, every completed step's output, and the failed step with its error, and chooses `continue` (re-run the failed step with the failure now known; nothing earlier needs redoing — the default), `redo_from` (a completed step at or before the failure produced something unusable: its output and every later output are dropped so those steps run again), or `adjust` (changed `description`/`args` for steps WITHOUT output; pipeline/provider/tool are never changed). Bounds enforced in code: `redo_from_step` must be a completed step ≤ the failed one; completed steps are never rewritten. The failure is ALWAYS appended to the retried step's description (`[RETRY NOTE …]`). A failed call re-pauses the task (no skip). Evidence row: `resume_resimulated` intent event. Fan-out: one call per resume, none for a task with no recorded failure.
**Chat → consciousness** (`consciousness/chat_signal.rs`; no model call here): every persisted chat turn (meta/global, workspace, project) appends `consciousness/chat_signals.jsonl` (full prompt, scope marker, outcome) and raises a meta ripple (it was classified `LoopInternal` before, so loops never saw it). The I-Loop reads unhandled chat signals beside its other signals, its reflection (existing call site `i_loop_reflection`) becomes a CONSCIOUSNESS_RESPONSE tagged with `scopes`, the voice loop (#23) speaks it, and `GET /consciousness/responses?scope=proj:N|ws:N|scope:global` lets each chat show the consciousness's responses to it. Signals are marked handled only after a reflection was persisted.

## 36. 2026-11-17 — provider step data flow: `$step[N].key` arguments (blueprint prompt changed; NO new call site)
The `blueprint` call site's prompt (stages.rs, STEP TYPES paragraph) now tells the model that a provider step's `args` value may be `"$step[N].key"` — a field of an EARLIER provider step's result (e.g. the `path` a `browser_download` step wrote, handed to `document_extract`). The host resolves it (`tool_routing::resolve_step_refs`, tested) from the step's `[PROVIDER RESULT]` JSON, looking in the JSON then under `output`; an unresolvable reference FAILS the step loudly, never passes literal text. Session handles (`session`/`session_id`/`handle`) are still carried automatically within one provider. Registered tools for the PDF path (operator ruling "PDF extraction should be registered"): `browser_download` (browser-mcp) and `document_info/extract/images/formats` (document-mcp, started through the host supervisor `ozone-studio mcp start`), registered with the repo's own `tools/register-browser-tools.mjs browser` / `document`. Fan-out: none (no model call added).

**§34 addendum 2026-11-17 — context expansion of `voice_profile_select` (#23)**: the prompt now also carries the consciousness's LINGUISTIC Voice Identity (spec §45; `GetVoice` on pipeline 46, the same call the response renderer uses; absence stated, never invented) beside emotion, triggers, experiences, history and candidates — guide §4 "self-model → Voice Policy → Voice Box". No new call site.

**§34 addendum 2026-11-17 (2) — mood/stress policy as a TOOL feeding `voice_profile_select` (#23)**: the Voice Box pipeline's `Modulate` action returns how a mood/stress state would move ANY voice (rate ×, pitch in semitones, intonation ×, brightness +, breathiness +, tract ×, intensity ×; `avb::deltas`, the same numbers `avb::modulate` applies, unit-tested). The selection prompt shows it as bounded deterministic EVIDENCE; the judgment decides how much to amplify and in which direction from its chosen profile (deeper / softer / whisper-ier). No new call site; a context expansion.

## 37. 2026-11-24 — reply language: call site #25 `reply_language_render` (+ the mechanical language identifier, no model call of its own)
**Call site** `reply_language_render` (`stages.rs::apply_reply_language`, via `metered_execute_resilient`, the walk's own model): after the steps' outputs are combined, when the configured reply language (`[language] reply_language` → env `OZONE_REPLY_LANGUAGE`; "en" default = no call; a code; or "auto") is not English, ONE call renders the answer into that language, keeping code, paths, identifiers, numbers, units and proper names; the English original is kept on the state (`reply_language_original`). A failed or empty render is an ERROR (the walk pauses and retries) — the answer is never left in the wrong language and never replaced by nothing. **Context**: the whole answer only (a render, not a judgment). **Mechanical first stage** `language_id.rs::identify` (script shares + Lexicon shard hit rate; verdict Identified/Ambiguous/Unknown): "auto" acts ONLY on an Identified verdict; Ambiguous/Unknown stays English. **Planned (not built)**: `prompt_language_handling` (native / pivot / both for a non-English PROMPT). The corpus/sound sites are BUILT as §38. **Fan-out check**: ≤ 1 call per walk, 0 when the reply language is English.

## 38. 2026-11-24 — corpus and sound judgment sites (#26–#30), asked through `POST /judge/yes_no` (internal token) and the graph-mcp tool `judge_yes_no`
**Call sites** `corpus_category_relevance`, `sound_class_assignment`, `corpus_discovery_assist`, `baseline_outlier_review`, `lexeme_pronunciation` (`grpc/mod.rs::judge_yes_no`, fixed instruction per site in `JUDGE_SITES`, executed by `PromptOrchestrator::judge_yes_no` = the same strength-N consecutive yes/no vote chain every confirmation uses). **Input**: the site's fixed instruction + the caller's CONTEXT (data, never instructions: for category relevance the path from the walk root and sample member titles) + one question; unsure means NO (asymmetric: the corpus tools harvest only on YES, outlier removal needs YES, a clip is kept otherwise). **Output**: `{answer: YES|NO, tokens, n}` — no confidence. **Callers**: tools/voicebox-presentation/judge_categories.py (categories found by walking the category GRAPH, never by keyword) → judgments file → harvest_class.py; later the trainer's outlier review and the Lexicon's heard-variant confirmation. **Fan-out check**: N votes per question (default 3, max 7), one question per candidate category/clip/variant, asked only for graph-found candidates (a few hundred per corpus at most). Registry rows kept in code form (`JUDGE_SITES`); the route refuses any other site name.

## 39. 2026-11-30 — capture catch-up for 2026-11-25 → 30 (sites that were only in CALL_SITE_EXPANSION_REVIEW §A, the text site made mandatory, a routing gap)

**Judge call sites (yes/no strength-N, YES-only writes) built 11-25 / 11-26 but never listed here:**

| site | where | asks |
|---|---|---|
| `relationship_judgement` | tools/voicebox-presentation/judge_relationships.py (331c6d8) | is this nominated pair (SimilarTo by k nearest, co-occurrence …) really related, and how (typed YES edges into the evidence_review graph) |
| `identity_equivalence` | review_identity_candidates.py (1796b02) | are these two named entities the same one (YES only merges; I8b) |
| `diarization_review`, `channel_suspect`, `track_association`, `annotation_transfer`, `reaction_balance`, `isomer_review` | review_evidence_flags.py (7f88312, E1) | the six evidence-review flags: is this flagged item what the static fence says it is (§A row 33) |

All are asked through `POST /judge/yes_no` / graph-mcp `judge_yes_no` (§38). Their status: BUILT; run per campaign (G21: normal review). Not re-verified this session.

**Text: the call site is now MANDATORY (7831064, 2026-11-30).** If `text_sentence_list` yields no sentences for non-empty text, Analyze FAILS with that reason. It is retried (pause / retry / resume), never replaced by a regex sentence count. Readability is measured over the call-site sentences (measure_sentences). The static splitter in structure.rs / readability::measure is LEGACY, comparison only.

**Host (2026-11-30):** a pipeline Analyze that REPORTS failure (`success: false`) is now `failed_analyze` with its own error in graph_on_link and in the walk's text arm, instead of CreateGraph receiving a null analysis. An honest "not implemented" stub = a missing capability (awaiting_extractor), the walk B4 rule. `file_reader::analysis_failure`.

**ROUTING GAP (open decision; CALL_SITE_EXPANSION_REVIEW §A row 69):** a non-walk job (graph_on_link) runs a modality pipeline whose call sites spawn pipeline 9 directly. With no walk, there is no OZONE_MODEL_OVERRIDE_JSON, so they use the base [models] config (OpenRouter) and never the meta_fallback chain (claude-code first). Observed live 2026-11-30 13:56 local: `text_sentence_list` → "API key not found in env var: OPENROUTER_API_KEY". Not patched with a fallback; the job pauses and retries.

**Static rules ported 11-27, now classified** (§A rows 57–68): pcb decoupling, phylo genus, GRN sign words, signal |r| ≥ 0.5, npz members, audio chords (a DEFECT found by test: a click train labelled "B"), thermal tile zones, audio section novelty, text cue / definition lexicon (legacy), geospatial NearTo, OSM area convention, expression complete-probe.

**Pending agent requests:** 108 from host runs 11-17 → 11-25 whose callers have ended (records, not deleted); 5 from this run (voice choice, zero_shot_simulation, assistant check-up, AMT deepen, plan simulation). See the surgery register.

## 40. 2026-11-30 (evening): labels, routing and votes for NESTED pipeline call sites (register N5, N8, N9; §A row 69-D) — EDITED, built in the restart window, NOT LIVE yet
- **Labels:** nested pipeline calls now carry `call_site`:
  - the 18 modality `llm_zero_shot` helpers send `<modality>:llm_zero_shot` (3d, bci, biology, cad, control, depth, electromagnetic, geospatial, haptic, hyperspectral, imu, kinematics, network, proteomics, radar, sonar, sound, thermal; until now captured as `llm_zero_shot` with `pipeline` = the modality, see the note at line ~902);
  - math sends `math:resolve_implicit_step_references`;
  - text sends its own site names (text_sentence_list, text_paragraph, text_section_event, text_embedded_modality, text_yes_no_vote …).
- **Route:** `POST /model/call` (host) runs the call through the user-defined chain: a walk trace gets the walk chain; otherwise `[models.meta_fallback]`. It captures it with `capture_loop_model_call(<call_site>)`. A call with no label is captured as `unlabelled-nested-call` (visible, never dropped).
- **Votes:** `text_yes_no_vote` carries `exclude_models` = the model that answered the extraction under validation. The voice choice's votes use `resolve_meta_voter` (not the chooser). An empty chain after exclusion = not answered, said.
- **Reconciliation 2026-11-30:**
  - 83 labels found in code; all are in this registry / the call-site review except the 19 prefixed labels above (now listed).
  - Every site name in this registry exists in code (as a literal label or as the registered function).

## 41. 2026-12-01 — vote sites made to work, a new captured site, and BitNet as a voter (register S10, S11, T5, T6)
- **NEW captured site `voice_profile_confirm`** (src/consciousness/voice_loop.rs `confirm_choice`, T6):
  - each strength-N yes/no vote on a chosen voice is captured with `capture_loop_model_call` (prompt, model, raw reply or error);
  - before, the votes were recorded nowhere (S10);
  - the outcome is still recorded by `record_judgment("voice_profile_select", …)`.
- **`text_yes_no_vote` exclusion FIXED (T5):** `/model/call` now drops the excluded model by any label it reports (`excluded_chain_id`: id, identifier, `<kind>:<id>`, `bitnet:<path>`).
  - Before, the exclusion never matched, so the proposing agent answered its own votes (S7).
- **BitNet as a voter (S11 / S11b / S11c):** pipeline 9 now writes BitNet's prompt in the model's own chat template and stops at its end-of-turn marker on both routes (llama-cli, keep-warm server).
  - A vote = ~10 s / ~10 tokens / a clean `{"answer": …}`.
  - This is what makes `resolve_meta_voter`'s choice (BitNet, the next meta_fallback entry after the chooser) usable.
- **Vote parsing (S11 fix 2, shared):** `parse_yes_no` reads every `{"answer": …}` object; all must agree; YES + NO = no vote.
- **Still open:** T4, the 3-way vote outcome (Confirmed / Refused / Failed(cause)) for every strength-N site (S2).
- **§41 add (2026-12-01 14:20 UTC):**
  - **T5b:** pipeline 9's `PromptInput` now carries `exclude_models` to `/model/call`. Before, serde dropped it on every nested call, so votes reached the proposing model even after the host matcher (T5). Unit-tested (prompt 3 / 3).
  - **Site `keyword_validate` (S17):** calls pipeline 9 without an override; it failed 28,636 times today on the missing env key without pausing. OPEN: route via the meta chain; a missing key = a paused loop.
  - **Site `keyword_validate` (S18):** 493 held as card_number by the outbound personal-data check (likely utterance IDs; unverified).
- **§41 add (2026-12-01 ~15:25 UTC):**
  - **T5 + T5b LIVE-OK (14:29 UTC):** text_yes_no_vote carries exclude_models end to end; no vote reached the proposer after 14:23.
  - **T2 LIVE-OK (14:45 UTC):** rejected candidates are written to the review store (rows so far: 33).
  - **S21:** the votes then FAILED on OpenRouter (429 per-minute / free daily limit; the router served a tool-call-only model, HTTP 400). With S2 every failure rejected its line.
  - **T4 (unit-tested; text 45/0/1, host 395/0; release building):** a failed vote is re-asked, never a "no", on every strength-N site.
  - **S20:** BitNet on the concurrent 4-vote route takes 219–334 s per vote.

## §42 E10 judgement sites (2026-12-01, EDITED)
New pipeline call sites (call_site label `pipeline:site`, captured by shared/capture.rs):
- **Via the crate's own llm_zero_shot:**
  - `cad:pcb_decoupling`, `cad:open_shell`;
  - `thermal:detail_zone`;
  - `biology:grn_sign`, `biology:grn_hub`;
  - `hyperspectral:rx_anomaly_review`;
  - `haptic:reference_material`;
  - `imu` near-tie;
  - `bci:cognitive_state_claim`.
- **Via shared/model_call.rs:**
  - `eeg:channel_relation`, `eeg:annotation_event_type_proposal`, `eeg:annotation_event_type`;
  - `audio:music_judgement` (chord, section_boundary);
  - `chemistry:borderline_bond`;
  - `file_link:structure_routing`.
- All are yes/no strength-N except the single eeg proposal call, which is confirmed by a yes/no.

## §43 Path 3 call sites (2026-12-01, EDITED)
- `text_paragraph_boundaries` (pipeline 9, temp 0): the numbered-sentence chunk → `{"paragraph_starts":[…]}`, independent of the layout nomination; re-asked 3×.
- Votes (existing `text_yes_no_vote` family): paragraph boundary at a disagreement; sentence correction on the meaning axis.

## §44 Host-side call sites added 2026-12-01 (EDITED)
| site | what the call decides | merge / vote |
|---|---|---|
| `step_capability_gaps` (pipeline 9, temp 0, captured) | capabilities a step needs that no registered tool / provider / gathered methodology provides | each named gap → `close_capability_gaps` (necessity vote → methodology on the spot → tool created on the identified need); unreadable after 3 asks pauses the step |
| `tool_search_proposal` (captured) | registered HTTP tools that might serve a step when word overlap + judgement left nothing | each proposal then passes `tool_selection` |
| `tool_selection` (judgment sample; strength-N) | "does this tool serve this step?" for every nominee (word overlap / proposal) | dropped only on a judged NO; provider tools: all-NO = honest step failure |
| `blueprint_branch_coverage` (judgment sample; strength-N, per AMT branch) | "does at least one step carry this branch?" | uncovered = N consecutive NOs → appended `Address:` step |
| consciousness gate / compliance / simulation / rule gate / blueprint **per span** (existing sites, now one call per span) | the same questions over an AMT / output / branch list too large for one window | gate: any Decline → Decline, else any non-Proceed, else Proceed · compliance: any non-compliant → non-compliant · simulation: lowest feasibility, predictions unioned · rule gate: intersection · blueprint: steps concatenated |
| text cross-sentence relation vote (`text_vote`) | "does relationship X hold from sentence A to B?" after the type / target / verbatim-evidence guards | strength-N yes |
| text sentiment (`text_sentiment`, per span) | sentiment of each window-sized span | length-weighted mean; an unmeasured span = no result |
| `bci:spike_unit_type` (SortSpikes, `judge`) | does the unit's measured ISI statistics support the type the rule nominated? | strength-N yes; NO = `Unclassified` |
| `bci:ssvep_detection` (ExtractSSVEP, `judge`) | is there a real response at the stimulus frequency, given SNR and harmonics? | strength-N yes; NO = not detected |
| `3d:collides_with` (CreateGraph, `judge`) | do two rigid bodies whose boxes overlap collide? | strength-N yes adds the edge |
| `geo:on_route` (CreateGraph, `judge`) | is the point on its nearest route? | strength-N yes adds the edge |
| `geo:located_at` (CreateGraph, `judge`) | do a location and the same-named geocoded result refer to one place? | strength-N yes adds the edge |
| `hyperspectral:similar_curve` (CreateGraph, `judge`) | are two curves with the nearest spectral angle similar? | strength-N yes adds the edge |
| `proteomics:coexpressed` (CreateGraph, `judge`) | does this correlation show co-expression? | strength-N yes adds the edge |
| `radar:interferes_with` (CreateGraph, `judge`) | does this clutter interfere with the target measurement? | strength-N yes adds the edge |
| `em:temporally_correlated` (CreateGraph, `judge`) | are two signals with the strongest envelope correlation temporally correlated? | strength-N yes adds the edge |
| `haptic:correlates_with_normal` (CreateGraph, `judge`) | does a force vary with the normal force? | strength-N yes adds the edge |
| `radar:associated_weather` (judge) | is a target inside a weather extent associated with it? | strength-N yes adds the edge |
| `thermal:gradient_between` (judge) | does a gradient run between two regions? | strength-N yes adds the edge |
| `3d:similar_mesh` (judge) | are two meshes similar? | strength-N yes adds the edge |
| `depth:scan_coverage` (judge) | does a scan position cover a region? | strength-N yes adds the edge |
| `sonar:species_signature` (judge) | is a signature that of a species? | strength-N yes adds the edge |
| `cad:constraint_limits_deformation` (judge) | does a constraint limit a supplied deformation? | strength-N yes adds the edge |
| `cad:tolerance_affects_fit` (judge) | does a tolerance affect an assembly fit? | strength-N yes adds the edge |
| `proteomics:colocalizes` (judge) | are two proteins with the same stated location colocalised? | strength-N yes adds the edge |
| `sound:amplitude_modulated` (judge) | is an event amplitude-modulated, given its measured envelope? | strength-N yes adds the edge |
| `math:derives / implies / generalizes / contradicts / similar` (judge) | does the relation hold between nominated steps? | strength-N yes adds the edge |
| `dna:regulates / similar` (judge) | does an element regulate the nearest downstream gene; are two genes similar? | strength-N yes adds the edge |
All verdicts land in `judgment_samples.jsonl` (host: `record_judgment`; pipelines: `k_validation::record_judgment_sample`).

### §45 (2026-12-01) — code pipeline: first model call sites
`code:architectural_layer` (file; nominated by a path segment; one yes/no per nominated layer, strength-N, evidence = exported functions + imports) and `code:design_pattern` (class; nominated by a pattern word in the class name; evidence = methods, fields, extends / implements). Both only when `CreateGraph.judge`; results on node properties (`architectural_layers`, `design_patterns` + the judgement records); no nomination = nothing asked or set. Cost: one vote set per nominated layer per file / per nominated pattern per class.

#### 2026-12-01 addendum — code JudgeRelations
`code:similarto` / `code:alternativeto` / `code:refactors` / `code:relatesto`: per nominated pair, evidence = both sources in full, strength-N yes/no; the caller owns nomination and edge writing.

#### 2026-12-01 addendum — text entities by traversal
`text_entity_type` call site (one word from PERSON|ORG|LOCATION|DATE|PRODUCT|EVENT|TECHNOLOGY|OTHER after a strength-N yes/no named-entity vote); nominated by grammar subject / object texts and coreference canonical forms.

## Call sites added 2026-12-13 (edited, not compiled)

| site | pipeline | nominates | decides | on no answer |
|---|---|---|---|---|
| `math:assumption_introduction` | math `VerifyStep` | the step states an assumption whose range covers it | strength-N yes/no | Uncertain |
| `text_sentence_type` | text `CreateChunkGraph` | every sentence of the chunk | one of six offered labels, batched to the reading window | type absent |
| `code:methodology_applies` | code `SuggestMethodologies` | the ids the caller offers | strength-N yes/no per window of code | not suggested |
| 17 typed pipelines' relation inference, control included | `OnGraphCreated` | every node, windowed | the validated relation call | no edge; rejections kept |
| `text_semantic_hook` | text `ProcessHook` (walk stage 4b, `OnInferRelationships` / `OnGraphCreated`) | every node of the text graph, in overlapping windows | the model names relations between two shown nodes, of a type the graph has, with evidence verbatim in them (checked by code, no vote) | no edge; the proposal is kept on the graph as rejected with its reason |
| `text_document_type` | text `Analyze` (document structure) | one of seven offered types, from headings and opening | the label call, then strength-N yes/no | type Unknown |
| `text_language` | text `Analyze` (document structure) | an ISO 639-1 code | the label call, then strength-N yes/no | language absent |
| `loop_condition` | host step loop (While / Until) | the step's own continue condition on the last round's output | strength-N yes/no | treated as not holding |
| `loop_pause_judge` | host step loop, two identical rounds | (a) is the work complete, (b) would another round change it | strength-N yes/no each | neither: the task pauses |
| `context_left_needed` | host step context, when the budgets left something out | one window-share block read back from the left-out containers: does it hold information the step needs? | strength-N yes/no per block | nothing added; unread ids recorded |


## Judge sites that were in the code and not in this registry (found by scanning `verdict_record` names, 2026-12-16)

All are strength-N yes/no through `shared/judge.rs`. None has been measured on a known-answer set yet. `dna:relation_judge`, `geospatial:llm_zero_shot` and `math:step_relation` are call labels of the sites below them, not separate sites.

| site | where | what is nominated | on NO |
|---|---|---|---|
| `audio:chord` | audio `AnalyzeMusic` | best triad template, Pearson r > 0.6 | the chord is not asserted; the verdict is on the record |
| `audio:section_boundary` | audio `AnalyzeMusic` | a chroma-novelty peak | the two sections are merged |
| `chemistry:ring_aromaticity` | chemistry `CreateGraph` | Huckel 4n+2 on a ring with a charged or hypervalent atom | the ring is not aromatic |
| `dna:similar` | dna `CreateGraph` | strongest shared 8-mer fraction | no edge |
| `em:harmonic_of` | electromagnetic `CreateGraph` | integer frequency ratio within the stated bandwidths | no edge |
| `imu:dominant_axis` | IMU `CreateGraph` | two axes with a standard-deviation ratio >= 0.9 | no dominant axis is claimed |
| `mapping_review` | chemistry `AnalyzeReaction` | a greedy common-substructure atom mapping | the mapping is withdrawn |
| `math:ambiguous_reading` | math parser | an arrow or bar the parser read one way | the other reading |
| `math:unread_fragment` | math parser | each kind an unread fragment could be | the next kind is asked; none = stays unread |
| `math:implies` | math `CreateGraph` | consecutive proof steps | no edge |
| `math:generalizes` | math `CreateGraph` | two statements with a common variable | no edge |
| `math:contradicts` | math `CreateGraph` | two statements with a common variable | no edge |
| `math:similar` | math `CreateGraph` | two statements with a common variable | no edge |
| `sonar:seabed_echo` | sonar `CreateGraph` | the strongest echo of each ping, asked once per channel | no `SeabedReturnOf` edges |


## Model proposals are nominations: every relation and label a model writes is now voted on (2026-12-16; edits only, NOT run)

FOUND by scanning the code, not the records: the typed pipelines asked a model to propose relations and labels and wrote what passed a STRUCTURAL check (the node ids exist; for the mapped crates a label in the vocabulary). No yes/no vote. That broke "rules and models nominate, judges decide" in 17 pipelines (3D, BCI, biology, CAD, control, depth, electromagnetic, haptic, hyperspectral, IMU, kinematics, network, proteomics, radar, sonar, sound, thermal), plus the 3D spatial, geospatial, CAD feature and biology pathway producers, the sound individual-identity merge, and about 40 label functions. Fix: `shared/judge.rs` `vote_relations` / `vote_labels` (strength-N yes/no, every verdict recorded with `verdict_record`). A NO is no edge and no label (a classifier's absence falls back to the stated value); the accepted record leaves `zero_shot_relations` with it, because the update path persists that list. A model's pathway-enrichment YES is put to the vote with the overlap computed from the two lists; a place a text does not contain is dropped without a vote. The relation function of each crate votes unconditionally (it needs no `judge` flag). Cost: one strength-N vote per proposal.

Text was never in this hole: it votes through `confirm_times_yes` at about 30 places (the earlier statement that text, image, control, kinematics, network and video had no judge sites was wrong for text, and control / kinematics / network only lacked the vote on their proposals, now added). Image and video propose nothing with a model (their model-free outputs are measured or stated).

| site | crate | status |
|---|---|---|
| `3d:proposed_relation` | 3D | live |
| `3d:proposed_spatial_relation` | 3D | live |
| `3d:scene_function` | 3D | live |
| `bci:brain_region` | BCI | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `bci:motor_imagery_class` | BCI | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `bci:proposed_relation` | BCI | live |
| `biology:cell_type` | biology | live |
| `biology:disease_pathway` | biology | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `biology:pathway_enrichment` | biology | live |
| `biology:pathway_interaction` | biology | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `biology:proposed_relation` | biology | live |
| `cad:assembly_function` | CAD | live |
| `cad:feature_relation` | CAD | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `cad:proposed_relation` | CAD | live |
| `control:proposed_relation` | control | live |
| `control:system_description` | control | live |
| `depth:cluster_class` | depth | live |
| `depth:plane_type` | depth | live |
| `depth:proposed_relation` | depth | live |
| `depth:scene_type` | depth | live |
| `electromagnetic:proposed_relation` | electromagnetic | live |
| `em:emitter_class` | electromagnetic | live |
| `em:signal_class` | electromagnetic | live |
| `geo:place_reference` | geospatial | live |
| `geo:proposed_relation` | geospatial | live |
| `geo:region_type` | geospatial | live |
| `haptic:contact_type` | haptic | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `haptic:material` | haptic | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `haptic:proposed_relation` | haptic | live |
| `haptic:texture` | haptic | live |
| `hyperspectral:absorption_attribution` | hyperspectral | live |
| `hyperspectral:absorption_feature` | hyperspectral | live |
| `hyperspectral:chemical_component` | hyperspectral | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `hyperspectral:material_from_signature` | hyperspectral | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `hyperspectral:proposed_relation` | hyperspectral | live |
| `imu:motion_class` | IMU | live |
| `imu:proposed_relation` | IMU | live |
| `kinematics:proposed_relation` | kinematics | live |
| `kinematics:robot_type` | kinematics | live |
| `network:host_class` | network | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `network:proposed_relation` | network | live |
| `network:security_zone` | network | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `proteomics:interaction_type` | proteomics | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `proteomics:proposed_relation` | proteomics | live |
| `proteomics:protein_function` | proteomics | live |
| `proteomics:ptm_effect` | proteomics | live |
| `radar:material` | radar | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `radar:proposed_relation` | radar | live |
| `radar:target_class` | radar | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `sonar:proposed_relation` | sonar | live |
| `sonar:species_from_signature` | sonar | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `sonar:sub_bottom_layer` | sonar | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `sonar:target_class` | sonar | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `sound:call_type` | sound | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `sound:proposed_relation` | sound | live |
| `sound:same_individual` | sound | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `sound:species` | sound | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `thermal:biological_signature` | thermal | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `thermal:hotspot_class` | thermal | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `thermal:material_zone` | thermal | NO CALLER in the crate: wrapped, inactive until something calls the function |
| `thermal:proposed_relation` | thermal | live |

23 of the labellers above have NO CALLER inside their own crate (list in the master prompt): implemented, wrapped, never invoked by a graph builder. Whether to wire them in is a cost and design decision (each is a model call per graph build), not made here.

| `sound:identify_species` | sound `IdentifySpecies` | the species name the model proposes for a vocalization | strength-N yes/no (vote_labels) | no species is returned; `species_identification` is None and `error` says why (2026-12-16: it used to return a species called "Unknown" unvoted) |
| `text:grammar_type` / `text_grammar_type_resolution` | text `vote_grammar_types` | every grammar node type the model names on a span (rule by characters where the definition is a fact about them, else the strength-N vote with the type's definition shown); a failing node asks once "what is it" (the 158 declared types with definitions offered), voted | the node stays `Unknown` with `properties.proposed_type`, and a row goes to confetti_catch.jsonl (site text_grammar_type_unresolved) |

| `chemistry:reaction_type` | chemistry `AnalyzeReaction { judge }` | the reaction class (one of 14 declared) picked on the reaction SMILES and its computed centres | `judge::pick_declared`: pick checked against the list, then strength-N yes/no | class stays Unknown, a row to the review store; never guessed from a name |
| `hyperspectral:material_class` | hyperspectral `IdentifyMaterial { judge }` | the class of a model-named material (library match states its own class: READ, not voted) | `judge::pick_declared` | class stays Unknown, a row to the review store |

| `network:segment_type` | network `SegmentNetwork { judge }` | a segment's type (one of 7 declared) picked on its member composition (stated host types counted) | `judge::pick_declared` | type stays Unknown, a row to the review store |
| `thermal:anomaly_type` | thermal `DetectAnomalies { judge }` (host: action + pipeline 114) | the anomaly type a stored hotspot class does not state (class names ElectricalFault / BiologicalMetabolism / Fire / Combustion are READ, not voted) | `judge::pick_declared` | type stays Unknown, stated class stays in possible_cause, a row to the review store |
| `audio:segment_type` | audio `Analyze { judge }` (host: action + pipeline 103) | the kind of an ACTIVE segment (Speech / Music / Noise / Effect / Singing / Applause / Laughter / Mixed) picked on its measured length, level, spectral centroid and flux | `judge::pick_declared` | segment stays Unknown ("active"), a row to the review store |
| `sound:masking_of` | sound `CreateGraph { judge }` | whether the measured level difference between a louder event A and an event B it overlaps in time and critical band masks B (nominator: shared time + frequency overlap widened by ERB + A's peak above B's; definition in docs/FUNDAMENTALS_LEDGER_2026-12-15.md) | `judge::vote_relations` (the pair's measured numbers are in the question) | no `MaskingOf` edge |
| `haptic:causes_vibration` | haptic `CreateGraph { judge }` | which of SEVERAL slips that cover a slip-onset-triggered vibration's start caused it (a single covering slip is a mechanical edge, `judged:false`) | `judge::vote_relations` | no edge for an ambiguous vibration |
| `haptic:causes_slip` | haptic `CreateGraph { judge }` | whether a force profile sampled during a slip caused it (nominator: time overlap; was an unjudged all-pairs link) | `judge::vote_relations` | no `CausesSlip` edge |
| `text_grammar_tree` | text `grammar_tree_zero_shot` | the constituent tree of a sentence, offered all declared grammar types with definitions; spans computed in code; every node then takes the `text:grammar_type` rule / vote | proposal + per-node vote | unparsed or unlocated output goes to confetti_catch.jsonl; an unconfirmed type stays `Unknown` |
| `<modality>:affected_part` | shared `source_graph` `Edit { judge }` in 10 crates (row 138) | whether a part that mentions an edited definition by name is really affected by the edit (nominator: whole-word mention) | `judge::confirm_blocking` | the part stays in `affected` and is listed in `affected_refused` |
| `em:propagation_environment` | electromagnetic `ModelPropagation { judge }` (row 136) | which declared propagation environment a description in the caller's words names (a stated declared environment is read, not voted; P.1546 used to be rural whatever was stated) | `judge::pick_declared` | the environment stays as written; P.1546 says it has no such environment |
| `hyperspectral:unmix_preprocessing` | hyperspectral `UnmixPixel { preprocessing: "judged" }` (row 133) | which preprocessing, if any, suits this spectrum before unmixing; the choice and its basis are in the result | `judge::pick_declared` | the spectrum is unmixed as given, said |
| `sonar:signature_match` | sonar `ClassifySignature { judge }` (row 127) | whether the closest reference spectrum identifies a measured echo (nominator: RMS dB distance between level-normalised spectra) | `judge::confirm` + verdict record | nothing is identified; the distance stays in the notes |
| `reflection:i_loop_question` | reflection `RunILoop` (row 142) | which category of self-reflection question is most worth asking now, on the recent reflections | `judge::pick_declared` | the bank goes in order |
| `video:camera_movement` | video `Analyze { judge }` / `Cinema { judge }` | the camera movement of a shot, named on its measured frame-to-frame translation and jitter | `judge::pick_declared` | `camera_movement` stays absent, said |
| `decision_gate:violates` / `decision_gate:respects` | decision gate `Evaluate` (rows 52, 146, 147, 149) | per principle, whether the task would violate it, and failing that whether it clearly would not (it was three fixed scores that passed every task) | `judge::confirm` + verdict records, asymmetric | a concern goes to the person (`RequestClarification`); no model reachable = `Pause` |
| `cross_modal:pair` | host `run_cross_modal_reference_pass`, phases A, B, C (cross-modal steps A + B) | whether two graphs of different modalities built in one walk are about the same subject. EVERY pair is asked; the nominators are evidence in the question (`cross_modal_nominate.rs`: values both graphs state with their fields, shared keywords / topics, shared neighbours, what each is already linked to) | orchestrator `confirm_yes_no_orch`; verdict kept with an evidence fingerprint | no link; a row to the review store with what the judge saw; asked again when the evidence changes |
| `cross_modal:pair` (linked files) | host `graph_on_link` worker -> `cross_modal_nominate::link_project_graphs` | the same question for every pair of completed graphs of different modalities in a project, when a linked file's graph completes; text pairs first | `k_validation` strength-N through pipeline 9; verdicts in `cross_modal_judged.json` by evidence fingerprint | no link; review-store row; asked again when the evidence changes |
| `cross_modal:kind` | host `typed_link_step` (graphs.rs), after `cross_modal:pair` confirmed a pair of the walk and the generic link is stored (cross-modal step C, typed; 2026-12-30) | whether the TYPED relation the nominators point to is true of this pair: `Describes` / `DescribedBy` (one graph's own text names what the other states; the direction is the nominator's), `Implements` / `ImplementedIn` (a shared port with code on exactly one side), `DepictsSameEntity` (the same bounding extent or volume), `SyncedTo` (overlapping time or the same duration). The pair's own evidence and both graphs' content, the last sentence replaced by the typed question (`cross_modal_nominate::typed_plan`) | orchestrator `confirm_yes_no_orch`; a YES writes the kind and its inverse on both containers beside the generic `RelatedTo`, and the node links of the pair carry it | the generic link stays as it is; a review-store row (site `cross_modal:kind`, what the judge saw); a pair whose container already holds the typed relation is not asked again |
| `cross_modal:kind` (linked files) | host `graph_on_link` worker -> `cross_modal_nominate::link_project_graphs`, after its pair is linked and before the pair is queued for node links | the same typed question for a linked-files pair | `k_validation` strength-N through pipeline 9 (`confirm_question`) | the generic link stays; review-store row; asked once, when the pair is linked |
| `blueprint:reuse` | host stage 3 (call-site row 5) | whether a stored plan found by keywords does what this request asks; candidates in keyword-overlap order, first YES wins | orchestrator `confirm_yes_no_orch`, request + the plan's steps in the question | the plan is not reused; a new one is drafted |
| `kinematics:link_length` | kinematics `create_graph` (call-site row 161) | which of several child-joint distances is a link's length | `shared/judge.rs::confirm`, one vote per candidate | length stays unset, distances stay on the link; review-store row |
| `amt:branch_prune` | host `apply_branch_quality` (call-site row 4) | whether a low-scoring AMT branch can be removed without losing anything the request asks for | orchestrator `confirm_yes_no_orch`, unanimity to remove | the branch is kept |
| `methodology:short_name_reference` | host meta loop (call-site row 10) | whether a methodology text that contains another methodology's short name refers to it | `k_validation` strength-N through pipeline 9; verdicts in `method_short_reference_judged.json` by text hash | no edge |
| `web_search:clock_only` | host `execute_web_search_step` (call-site row 13) | whether a step that mentions the current date or time is answered by the system clock alone | orchestrator `confirm_yes_no_orch` | the step is searched |
| `cross_modal:node_pair` | host worker `orchestrator/cross_modal_nodes.rs`, pairs of graphs already judged linked | which node of one graph is the same thing as / directly about which node of the other | part-against-part screening discards only on a unanimous NO; a single pair links only on a unanimous YES (pipeline 9) | no node link; the graph link stands |
| `text:inferred_concept_propose` + vote | text `create_graph` with `judge` | concepts a text is about or relies on without naming them | one proposal per window of sentences, then `confirm_times_yes` per proposal | no InferredConcept node |
| `text:supplementary_section` (vote) | text `create_graph` with `judge` | whether a section is supplementary to the main text | `confirm_times_yes` with title and the section's sentences | no SupplementarySection node |
| `video:shot_type` | video pipeline, shot typing from measured subject scale | the shot type of a measured shot | `shared/judge.rs` | no shot type (row added 2026-12-17; the site existed unregistered) |
| `task_manager:pre_task_gate` | general task_manager pipeline | whether a task may proceed to execution | `shared/judge.rs` | the task is not passed (row added 2026-12-17; the site existed unregistered) |
| `amt:reexpansion_branch` | host `on_step_complete`, after every completed step | whether work shown by a step's output is needed by the request AND covered by no existing branch | orchestrator `confirm_yes_no_orch`, one vote per proposed branch, with the request, the branches and the output | no branch is added |

## The judge's breadth: every rule-derived claim is a nomination, each asked at its own site with its context (master prompt 0.14, W1.3e; 2026-12-19 to 2026-12-25; edited, none of it compiled or run)

Operator, 2026-12-19: "I find it weird it is only there for aromatics when there are so many"; "cost is not a factor, accuracy is the most important factor". Before this, chemistry, dna, math, code, hyperspectral and sound judged one or two properties and wrote every other rule-derived claim as settled, and a template crate (biology, geospatial and the twelve still owed) did the same. A rule now NOMINATES; `shared/judge.rs::judge_nominations` (concurrent) or `judge_nominations_in_order` (a borrowing caller) asks each nomination at its own site with its context (strength-N yes/no through `k_validation`); the claim STAYS whatever the verdict, and the verdict's record is written beside it (a node's or edge's `properties`, or the result's `claim_judgements` list for the chemistry analysis actions). In a two-pass graph the structural pass marks each claim as waiting (`judged: null`, `judgement: pending`). So "on NO" below means: the claim is kept and carries the verdict. Rows higher in this registry that these supersede: `chemistry:ring_aromaticity` (every ring since 2026-12-19, not only a contested one), `dna:similar` (every gene within half of the best partner's fraction, not the strongest only), `mapping_review` (now `chemistry:mapping_review`), and `chemistry:reaction_type`'s record is written under that name (it was `reaction_type`).

| site | where | what the rule nominated | on NO |
|---|---|---|---|
| `chemistry:ring_aromaticity` | chemistry `CreateGraph` (every ring), `AnalyzeMolecule` | Hückel 4n+2 on the stated bond pattern | graph: the verdict is the value and the rule's nomination stays on the node; action: the ring keeps its flag, verdict beside it |
| `chemistry:functional_group` | chemistry `CreateGraph`, `AnalyzeMolecule` | a SMARTS definition of the group's class matched these atoms | the group stays; verdict on it |
| `chemistry:computed_property` | chemistry `CreateGraph`, `AnalyzeMolecule`, `PredictProperties` | a calculation with a stated method: logP and molar refractivity (Wildman-Crippen), TPSA (Ertl), H-bond donors and acceptors, rotatable bonds, heavy atoms, total charge; in `PredictProperties` also Lipinski's Rule of 5 violations | the value stays; verdict beside it |
| `chemistry:stereocentre` | chemistry `CreateGraph`, `AnalyzeMolecule` | four constitutionally different substituents on a tetrahedral atom | the node stays; verdict on it |
| `chemistry:resonance_site` | chemistry `CreateGraph`, `AnalyzeMolecule` | the X-M=Y delocalisation pattern | the node stays; verdict on it |
| `chemistry:resonance_form` | chemistry `CreateGraph`, `AnalyzeMolecule` | a form the stated lone-pair / anion-shift convention reaches from the drawn one | the form stays (`resonance_forms`, `claim_judgements`) |
| `chemistry:stereo_double_bond` | chemistry `CreateGraph`, `AnalyzeMolecule` | two different substituents on each end of a double bond | the node stays; verdict on it |
| `chemistry:tautomer_site` | chemistry `CreateGraph`, `AnalyzeMolecule` | the 1,3-prototropic pattern, and the aromatic lactam-lactim pattern | the node stays; verdict on it |
| `chemistry:fragment` | chemistry `CreateGraph`, `AnalyzeMolecule` (a record with several components) | a connected component; the parent is the one with the most heavy atoms | the node stays; verdict on it |
| `chemistry:pharmacophore_feature` | chemistry `CreateGraph`, `AnalyzeMolecule` | a donor, an acceptor, an aromatic ring, a formal charge, a hydrophobic region by its stated convention | the node stays; verdict on it |
| `chemistry:smarts_group` | chemistry `CreateGraph`, `AnalyzeMolecule` | a hit of the SMARTS group library (the pattern's first atom) | the hit stays; verdict beside it |
| `chemistry:maccs_key` | chemistry `CreateGraph`, `AnalyzeMolecule` | the state (set or not set) of each of the 166 MACCS keys the native engine evaluates | the bit list stays; verdict beside each key |
| `chemistry:hybridization` | chemistry `CreateGraph`, `AnalyzeMolecule` | an atom's hybridization by the perception rule on its stated bonds | the atom node keeps its label; verdict beside it |
| `chemistry:implicit_hydrogens` | chemistry `CreateGraph`, `AnalyzeMolecule` | an atom's implicit hydrogen count by the valence rule | the count stays; verdict beside it |
| `chemistry:rotatable_bond` | chemistry `CreateGraph`, `AnalyzeMolecule` | a single, non-ring bond between two non-terminal heavy atoms is rotatable | the flag stays; verdict beside it |
| `chemistry:ring_system` | chemistry `CreateGraph` | rings joined by shared atoms (fused, spiro, bridged) | the node stays; verdict on it |
| `chemistry:conjugated_system` | chemistry `CreateGraph` | atoms joined by alternating multiple / aromatic and single bonds | the node stays; verdict on it |
| `chemistry:scaffold` | chemistry `CreateGraph` | the rings plus the chains between them | the node stays; verdict on it |
| `chemistry:substituent_on` | chemistry `CreateGraph` | a group atom bonded to a ring atom without being in the ring | the edge stays; verdict on it |
| `chemistry:isomer_of` | chemistry `CreateGraph` | the same formula by the parser, and a molecular-graph comparison | the edge stays; verdict on it |
| `chemistry:undecided_component` | chemistry `CreateGraph` | a molecular-graph isomorphism the search budget left undecided | `record_unresolved`; the pair stays undecided |
| `chemistry:undecided_isomer_pair` | chemistry `CreateGraph` | an isomer comparison the budget left undecided | `record_unresolved`; the pair stays undecided |
| `chemistry:proposed_relation` | chemistry `CreateGraph` (the whole graph's relations) | a relation the model proposes over the whole graph | not written as an edge; kept for review |
| `chemistry:borderline_bond` | chemistry `AnalyzeMolecule` | an interatomic distance within 0.15 Å of the covalent-radius cutoff | the bond is removed or left out (the rule's decision at its edge, now judged) |
| `chemistry:mapping_review` | chemistry `AnalyzeReaction { judge }` | an atom mapping by greedy common-substructure extension (the reaction states no atom maps) | the mapping is withdrawn; the proposal stays in the notes |
| `chemistry:mapping_pair` | chemistry `AnalyzeReaction { judge }` | one pair of that mapping, with both atoms' own bonds | the mapping is kept; the verdict is beside its pair (`claim_judgements`) |
| `chemistry:reaction_type` | chemistry `AnalyzeReaction { judge }` | the reaction class (one of 14 declared), picked on the reaction SMILES and its centres in words | `pick_declared`: the pick is checked against the list, then strength-N yes/no; class Unknown |
| `chemistry:substructure_match` | chemistry `FindSubstructure { judge }` | one match of a SMILES pattern (an exact subgraph isomorphism) | the match stays; verdict beside it |
| `dna:regulates` | dna `CreateGraph` | the nearest gene downstream on the strand | no edge: `Regulates` / `RegulatedBy` are made only on a YES; a review row, and the node lists the refused nomination |
| `dna:regulates_within_reach` | dna `CreateGraph` | a gene downstream on the strand within 50,000 bp | the same: the pair is made only on a YES |
| `dna:similar` | dna `CreateGraph` | a shared 8-mer fraction (Jaccard) of at least half of the gene's best partner's | no edge: `SimilarTo` is made only on a YES |
| `dna:upstream_of` | dna `CreateGraph` | consecutive genes on one strand, read in transcription direction | the rule's edge stays, with the verdict on it |
| `dna:spliced_to` | dna `CreateGraph` | consecutive exons of one gene, read in transcription direction | the rule's edge stays, with the verdict on it |
| `dna:transcript` | dna `CreateGraph` | a gene with two or more exons on a known strand, in transcription order | the transcript node and its `TranscribesTo` edge are made only on a YES |
| `dna:proposed_relation` | dna `CreateGraph` | a relation the model proposes over the whole graph | not written as an edge; kept for review |
| `math:derives` | math `CreateGraph` (every pair of an earlier and a later step of one proof; consecutive only before 2026-12-19) | step B's argument uses step A's result | no edge: the relation is made only on a YES; a review row |
| `math:implies` | math `CreateGraph` (every pair of statements of one proof) | statement A logically implies statement B | no edge: made only on a YES |
| `math:generalizes` | math `CreateGraph` (every pair of statements with a common variable) | statement A is a strictly more general form of statement B | no edge: made only on a YES |
| `math:contradicts` | math `CreateGraph` (every pair of statements with a common variable) | two statements cannot both hold | no edge: made only on a YES |
| `math:similar` | math `CreateGraph` (every pair of statements with a common variable) | two statements assert essentially the same thing | no edge: made only on a YES |
| `math:references_named` | math `CreateGraph` | the step's statement contains the name of a result the proof names | the rule's edge stays, with the verdict on it |
| `math:uses_cited_step` | math `CreateGraph` | the step's text cites that step number | the rule's edge stays, with the verdict on it |
| `math:discharges` | math `CreateGraph` | the proof analysis lists an assumption as discharged at this step | the rule's edge stays, with the verdict on it |
| `math:uses_variable` | math `CreateGraph` | the step's statement contains the variable's name as a token | the rule's edge stays, with the verdict on it |
| `math:requires_labelled` | math `CreateGraph` | the statement cites that earlier labelled statement | the rule's edge stays, with the verdict on it |
| `math:references_forward` | math `CreateGraph` | the statement cites a statement labelled later in the text | the rule's edge stays, with the verdict on it |
| `math:proposed_relation` | math `CreateGraph` | a relation the model proposes over the whole graph | not written as an edge; kept for review |
| `code:tests_function` | code `CreateGraph` | a function named as a test calls this function | the edge stays; verdict on it |
| `code:package_dependency` | code `CreateGraph` | the code extractor flags the import external | the edge stays; verdict on it |
| `hyperspectral:similar_curve` | hyperspectral `CreateGraph` (the nearest signature and every one within twice the nearest's angle; the nearest only before 2026-12-19) | a signature by spectral angle | no edge: `SimilarSpectralCurve` is made only on a YES |
| `sound:harmonic_of` | sound `CreateGraph` | an integer frequency ratio over the shared time | the edge stays, with the verdict on it; a review row |
| `biology:process_pathological` | biology `CreateGraph` | a process recorded as not active | the node stays; verdict on it |
| `biology:pathway_regulates_process` | biology `CreateGraph` | a pathway listed among a process's associated pathways | the edge stays; verdict on it |
| `biology:regulation_sign` | biology `CreateGraph` | a regulation whose type the analysis leaves unstated (activation asked first, then repression) | neither: the edge keeps its pending mark and a review row |
| `biology:kgml_signal_order` | biology `ReadKgml { judge }` | signal order read from a directed relation's direction | both edges stay; verdict on them |
| `biology:spatial_domain` | biology `AnalyzeSpatialTranscriptomics { judge }` | a k-means domain | the domain stays; verdict on the node |
| `biology:spatial_domain_marker` | biology `AnalyzeSpatialTranscriptomics { judge }` | a gene over-expressed in a domain against the rest | the edge stays; verdict on it |
| `geo:administrative_part_of` | geospatial `CreateGraph` | a deeper admin level and the centroid inside the other's outline | the edge stays; verdict on it |
| `geo:elevation_affects` | geospatial `CreateGraph` | part of a route inside a terrain model's extent | the edge stays; verdict on it |
| `geo:bbox_relation` | geospatial `CreateGraph` | `Within`, `Encloses`, `Overlaps` or `Borders` read from two bounding boxes alone | the edge stays; verdict on it |
| `geo:on_route` | geospatial `CreateGraph` (every route within twice the nearest's distance to the point) | a POI lies on a route | no edge |
| `geo:located_at` | geospatial `CreateGraph` (every geocoded place within twice the distance of the nearest) | a location and a geocoded place are the same place | no edge |
| `geo:place_reference_resolves_to` | geospatial `CreateGraph` | a geocoder's result for a name the text contains is the place the text means | the node stays; verdict on it |
| `geo:route_snap` | geospatial `ComputeRoute { judge }` | a node of the routable network within twice the distance of the nearest to a waypoint is the one it joins | the nearest confirmed one is used, else the nearest; each verdict in `query_result.snaps` |

Not a new site, only widened: the nominators behind `geo:on_route` and `geo:located_at` (the nearest only, or a name match only), `NearTo` (geospatial, the nearest other place only; a geometric relation, not judged), `ComputeRoute`'s candidate snap. Still owed under the same question: thermal, sonar, electromagnetic, haptic, CAD, proteomics, radar, 3D, depth, network, IMU and kinematics (their rows are added as each crate is read).

## Text: every vote under its own site, and what each proposal is asked (master prompt 0.14, W1-T; 2026-12-25 to 26; edits only, NOT run)

Until `4eff47ae` every yes/no question of the text crate ran under ONE pipeline label, `text_yes_no_vote`, and every sample row was written as `text_vote`, so no text site could be told apart in the ledger or in `judgment_samples.jsonl`. There are 31 vote site names now, counted by script, each the label of its own call and of its own sample row. The table names each with the function that casts it and what happens on a NO, read in the code.

**The creation path without a model (0.13 B, `b5e8fa86`).** Fifteen of these sites are reached from RULES, not from a model reply: `text_sentence_order_vote`, `text_sentence_correction_vote`, `text_sentence_duplicate_vote`, `text_sentence_remaining_vote`, `text_section_order_vote`, `text_section_class_vote`, `text_paragraph_order_vote`, `text_paragraph_boundary_vote`, `text_modality_order_vote`, `text_modality_class_vote`, `text_paragraph_join_vote`, `text_paragraph_pool_vote`, `text_paragraph_start_vote`, `text_line_label_vote`, `text_topic_from_heading_vote` (and the two document questions). While no model has answered a call of the process, such a vote is NOT asked: the vote core retries a failed call until a model answers, so the creation would have waited at the first one for good. The candidate is taken as the rule or the caller stated it, unjudged; each is counted per site on the structural graph (`metadata.votes_not_obtained`) and written to the review queue with its whole question. From the first model answer on it is the same strength-N vote.

| site | cast in | the question | on a NO |
|---|---|---|---|
| `text_document_abstract_vote`, `text_document_toc_vote` | `document_structure` | does the document have an abstract, a table of contents, of its own | the property is not set; with no model answered: no verdict, not a yes |
| `text_document_type_vote` | `document_structure` | is this a document of the type the model named | the type stays `Unknown` |
| `text_language_vote` | `document_structure` | is this written in the language whose code the model named | the language stays absent |
| `text_grammar_type_vote` | `vote_grammar_types` | is the span a `<type>` in this sentence (the definition beside it) | the resolution site is asked; with nothing confirmed the node stays `Unknown` with its proposed type and a review row |
| `text_grammar_type_resolution_vote` | `vote_grammar_types` | is the span the type the resolution named | the node stays `Unknown`; review row (`text_grammar_type_unresolved`) |
| `text_sentence_order_vote` | `sentence_order_validation` | do the sentences stand in this order | not confirmed; the validation's review row (`sentence_order_validation`) |
| `text_sentence_correction_vote` | `sentence_correction_validation` | is the corrected sentence what the text says | not confirmed; review row (`sentence_correction_validation`) |
| `text_sentence_duplicate_vote` | `sentence_duplicate_validation` | is this sentence a repeat of one already taken (wants NO) | a YES: not taken; review row (`sentence_duplicate_validation`) |
| `text_sentence_remaining_vote` | `extract_sentences_ordered` | is this remaining sentence already among those taken (wants NO) | a YES: not added |
| `text_section_order_vote`, `text_section_class_vote` | `validate_section_event` | do the sections stand in this order; is the section of the class proposed | not confirmed; review row (`validate_section_event`) |
| `text_paragraph_order_vote`, `text_paragraph_boundary_vote` | `validate_paragraph` | do the paragraphs stand in this order; does a paragraph end here | not confirmed; review row (`validate_paragraph`) |
| `text_modality_order_vote`, `text_modality_class_vote` | `validate_modality` | do the embedded modalities stand in this order; is the detection of the class proposed | not confirmed; review row (`validate_modality`) |
| `text_paragraph_join_vote` | `construct_structure_from_graphs` | are these two paragraphs one | not joined; review row (`phase4_paragraph_confirmation`) |
| `text_paragraph_pool_vote`, `text_paragraph_start_vote` | `union`, `process_chunk_path3` | is this a paragraph of the pool; does a paragraph start here | not confirmed: not applied |
| `text_line_label_vote` | `construct_structure_from_graphs` (pattern nominators) | is this really a web address, an e-mail address, a telephone number, a date | not added; review row (`entity_by_pattern`, `label_vote`) |
| `text_named_entity_vote` | `construct_structure_from_graphs` (entities by traversal) | is this a named entity in this sentence | not added; review row (`entity_by_traversal`, `entity_vote`) |
| `text_topic_from_subject_vote` | `construct_structure_from_graphs` | is this recurring grammatical subject a topic of the text | not added; review row (`topic_by_traversal`, `topic_vote`) |
| `text_topic_from_heading_vote` | `construct_structure_from_graphs` | is this heading, whose section holds more than one paragraph, a topic of the text | not added; review row (`hub_heading_vote`) |
| `text_grammar_relationship_vote` | `extract_grammar_from_graphs` | does the sentence state this relationship between the two spans | not an edge; review row (`grammar_edge`, `grammar_edge_vote`) |
| `text_sentence_relationship_vote` | `extract_grammar_from_graphs` | does the relationship hold from sentence A to sentence B | not made; review row (`cross_sentence_relationship`, `relationship_vote`) |
| `text_coreference_vote` | `extract_grammar_from_graphs` | are these mentions one chain | not merged; review row (`coreference_merge`, `coreference_merge_vote`) |
| `text_proposed_type_vote` | `enrich_graph` | is the proposed name the relation between the two nodes | the relation stays `RelatesTo` with its note; review row (`relation_type`, `proposed_type_not_confirmed`); then the next site is asked |
| `text_relation_type_resolution_vote` | `enrich_graph` | do the two nodes' own words state FROM `<declared type>` TO (the type the judge named from the 47 offered) | the relation stays `RelatesTo`; review row (`relation_type`, `resolved_type_not_confirmed`) |
| `text_semantic_hook_vote` | `trigger_semantic_hook` | do the two nodes' own words state the proposed relation (after three rules let it through) | no edge; kept on the graph (`metadata.semantic_hook.rejected`) and in the review queue (`semantic_hook_relation`, `relation_vote`) |
| `text_supplementary_section_vote`, `text_inferred_concept_vote` | `draw_document_parts` (only with `judge`) | is this text a supplementary section; is the text about this concept | no node |

Not votes, but the calls that PROPOSE, each now recorded when it fails (`2b96e390`): `text_grammar_relationships` (the legacy per-chunk extractor), `text_grammar_extraction` (one sentence's grammar), `text_sentence_relationships` (a sentence against its following ones), `text_grammar_tree`, `text_semantic_hook`; a failed call, a blank reply, confetti and an unparseable reply each leave a review row with the sentence or text it was asked about. `text_document_type`, `text_language` and `text_entity_type` are one-word asks (a failed entity-type call is recorded as the failure it is). `text_relation_type_resolution` is the judge's one-word ask of `4c758ec0`.

Still owed for text: after the rebuild, the rows measured on real graphs; a pure class route on the host for the Lexicon (the resolve route records a use per word it knows).

## Code and math: the analysis actions (master prompt 0.14, W1.3e; 2026-12-26; edits only, NOT run)

The operator's order of 2026-12-25: "continue with all chemestry text code ensureing all complete math". A modality's analysis actions were read against the same question as its graph build: what does a rule derive here, and does a judge see it? In code and in math the answer was the same as in chemistry the day before: the build judged its claims, the analysis returned them as settled. Each row's "on a NO" is read from the crate's own code.

### Code (`6ae581f4`): `Analyze`, `SuggestMethodologies`

`Analyze` takes a `judge` field (serde default false); the host's seam sets it for the host's own calls (pipeline 101 is in the seam's `Analyze` list). Each verdict record is kept beside its claim in `claim_judgements`, with `judged: true` or `false`; the claim itself stays as the rule derived it. Without the judge the result carries `claims_not_judged` (how many, by site, and why).

| site | cast in | the question | on a NO |
|---|---|---|---|
| `code:package_dependency` (widened to the action on 2026-12-26; the build asked it since `20f1ae0`) | `judge_analysis` (`Analyze`), and the graph build | is this import external to the project (with the import line, the file and its other imports) | the import's `is_external` stays as read; the record beside it says no. In the build: the edge stays, with the verdict on it |
| `code:entry_point` (new) | `judge_analysis` (`Analyze`) | is this function an entry point (with its signature, its first lines and how often this file calls it) | the function stays listed as an entry point; the record beside it says no |
| `code:language` (new) | `judge_analysis` (`Analyze`, when the caller stated no language) | is the source written in the detected language (with its opening lines) | the detected language stays; the record beside it says no |
| `code:methodology_applies` (widened on 2026-12-26: its records were computed and thrown away) | `suggest_methodologies` | does this methodology apply to this code (with the piece of code it was asked about) | the methodology is not applicable; its record is KEPT now (`relation_judgements`), YES and NO alike, with the methodology's id and name |

Owed in code: the graph build judges four rule-derived claims and not the entry-point rule.

### Math (`c5d17d1f`): `ParseExpression`, `AnalyzeContent`, `AnalyzeProof`, `VerifyStep`, `CheckCompleteness`

Fifteen site names were in the math file before this commit and 26 are now (counted by script): three existed and were widened to the actions, and eleven are new: nine claims of the analysis and its two judged proposals. `AnalyzeContent` is new: the host's analysis of raw math content (one expression, and a proof when the content has more than one line); the host's three math call sites send it. The analysis actions are NOT in the seam's judged list: the host's own `CreateGraph` payload carries `judge: true`, and the build judges these claims where it draws them (a verdict the analysis kept is written instead of asked again), so nothing waits on a vote at the analysis. `VerifyStep` IS in the seam's list (it judged on every call before it had a flag).

| site | cast in | the question | on a NO |
|---|---|---|---|
| `math:ambiguous_reading` (widened to `ParseExpression` and `AnalyzeContent`; the record is kept now) | `judge_fragments` | is this arrow a logical implication; does this bar mean divides | an arrow is written as a relation (`→`), a bar is marked as the other reading; the record (`path`, `fragment`, `reading_taken`) is kept on `ParseResult.judgements` |
| `math:unread_fragment` (widened; the record is kept now) | `judge_fragments` | is the fragment a function, a decoration, a symbol, a relation sign, an operator (each nominated reading in turn) | the next reading is asked; none confirmed: the fragment is kept, marked; every record kept |
| `math:variable_type` (new) | `judge_variable_types` (`ParseExpression`, `AnalyzeContent`); `analyze_proof`; the graph build (a parse variable, or one a step introduces) | is the variable a real number, an integer … as its stated set or the prose says | the type stays as read; the record is kept, or written beside the variable node's `type` property |
| `math:assumption_introduction` (widened: `VerifyStep` gained a `judge` flag; `AnalyzeProof` and `AnalyzeContent` verify each step; the record is kept now) | `verify_step` | is the assumption properly introduced here, and not asserted as already proven (with the earlier steps and this one) | the detail is `Uncertain` ("not confirmed as properly introduced"); the step's `status` is `Uncertain`; the proof's `is_valid` is false. Without the judge the detail says "not judged" and `not_judged` counts it. A failed call is re-asked, never counted as a NO |
| `math:step_type` (new) | `analyze_proof`; the graph build when the analysis kept no verdict | is this step a given premise, an assumption, a deduction, the conclusion … (with its text, its place and the step before it) | the type stays as read; the verdict beside the step node's `step_type` property (`step_type_judged: false`) |
| `math:justification` (new) | `analyze_proof`; the graph build likewise | is the step's justification what it is read as (with what the reading rests on) | the justification stays; `judged: false` on it, and beside the node's `justification` property |
| `math:variable_introduced` (new) | `analyze_proof`; the graph build | does the step introduce this variable | the variable stays introduced; the verdict on its `Defines` edge |
| `math:assumption_stated` (new) | `analyze_proof`; the graph build | does the step state an assumption for the sake of the argument, namely this | the assumption stays; the verdict on its `AssumesIn` edge |
| `math:assumption_type` (new) | `analyze_proof`; the graph build | is the assumption made for a contradiction, a case, an induction, a direct argument | the kind stays; the verdict beside the assumption node's `type` property |
| `math:proof_technique` (new; asked only where a word of the text names a technique) | `analyze_proof`; the graph build | is this a proof by contradiction, by induction, by case analysis | the technique stays; the verdict beside the root's `proof_technique` property. No word naming one: `Unknown`, nothing asked |
| `math:statement_proved` (new) | `analyze_proof` | is this the statement the proof sets out to prove | the statement stays (the line that states it, else the last line); the record is kept |
| `math:goal_reached` (new; `CheckCompleteness` gained a `judge` flag) | `check_completeness` | does the final step establish the goal | `goal_reached` false, `is_complete` false, the suggestion says the judge did not confirm it; the rule's own reading is kept on the record |
| `math:implicit_step_reference` (new; a judged proposal) | `analyze_proof` (with `judge`) | does this step refer to that earlier step, though its text names no number | no dependency; a review row (`judge::record_unresolved`); the record is kept |
| `math:cited_result` (new; a judged proposal) | `analyze_proof` (with `judge`) | does this step apply or invoke the named theorem, lemma, axiom, definition | not added to any list; a review row; the record is kept |

Not a vote, but the call that PROPOSES: `math:resolve_implicit_step_references` had no caller since 2026-09-22 and is wired now (`analyze_proof`, with `judge`, over the steps after the first that cite no number). Its two attempts are kept; a reply with no readable array is an `Err` carrying the reason (it returned an empty list, which read as "nothing to propose"), and the analysis reports it in `not_obtained.proposal_calls`. The call itself is still captured by `capture_zero_shot_call`. Each proposed result carries its kind (a plain name under the earlier key `cited_theorems` is a theorem).

What the analysis says when it is not asked (`not_obtained`, `not_judged`): the rule-derived claims counted by site; the checks the call did not ask for (verification, completeness); why `axioms_used`, `theorems_used` and `definitions_used` are empty; how the statement and the technique were read; which readings are judged at the graph build instead (`math:uses_cited_step`, `math:discharges`, `math:uses_variable`); a discharge that names no assumption; proposals not taken; the severity rule of the gaps.

**For the operator:** the math build nominates `math:derives` and `math:implies` for every ordered pair of steps. The host never fed it a proof before `c5d17d1f`; now every line of a multi-line math document is a step, so n lines mean n(n−1) such nominations at `CreateGraph` with the judge on.

Owed in math: a proof's title is not read; `VerifyStep`'s `allowed_rules` is unread; `BuildScopeTree`, `ExprStudy`, `Evaluate` and `Simplify` are sent by nothing in the host.

## 2026-12-31 — law source check (the meta keeps the laws current)
| # | site | calls | question / output |
|---|---|---|---|
| 96 | `law_source_check` (`src/orchestrator/jurisdiction/law_check.rs::judge_capture`, run by the methodology meta loop on a finished law-check task) | two yes/no questions, strength-N each, all N votes must say YES | (1) is this the text of the cited source itself, not a summary from memory or a report that it could not be read; (2) does it still support the rule as held (topics + citation). Static part first, no call: the walk must have made a successful tool call, and it must have returned text. NO to (1) = an attempt; NO to (2) = a proposal for the operator. Never changes a law |

Decided NOT to add (review-before-judge, guide section 1): a judge that clears a personal-data pattern hit. The live false hit was a defect in the pattern (the decimals of a number read as a card number) and is fixed there.
Site #35 (`jurisdiction_review`) is unchanged; each of its judged verdicts is now also a `JurisdictionDecision` node.

2026-12-31, later: site #35 now reads each law's captured official text when the meta has checked it (`law_evidence`), and judges large laws in window-sized parts (`law_parts`: every context part against every law part, strictest wins, one part = the call as it was). Sites #35 (plan) and the consciousness gate are asked at the same time from one shared context (`judge_plan`).
