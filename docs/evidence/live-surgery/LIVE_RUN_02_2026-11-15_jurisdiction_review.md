# Live run 02 — the redesigned jurisdiction review, answered by the agent as the model (2026-11-15, DR host, real local store)
Built and compiled: J0 (a review that cannot judge AWAITS, never "blocked"), J3 (span-out over the rule corpus: same topic across scopes, same cited instrument, global rules sharing a word), J4 (one zero-shot review call site: action + FULL context + law evidence, strength-N votes, unanimity to restrict, citation required, Allow/Warn/Block), J5 (keywords only RETRIEVE candidate laws; the step/call gates no longer decide by keyword), J6 (Block verdicts reused by content hash). Lib tests 336/336 (new tests: candidates-only retrieval, span-out relationships, Block + verdict reuse, Allow, Warn with cited law, unjudged ⇒ awaiting and not blocked, no candidates ⇒ no review).
Per-call-site model: `[jurisdiction] review_model = "claude-code"` (the subscription-class agent model) — set in the operator's config.toml by appending a [jurisdiction] section.

## What ran live
The 4 methodology drafts previously "blocked by the jurisdiction gate" (11, 38, 43, 45) plus the dependent update 50 were applied again. Each pipeline-12 create/update call produced ONE review request to the agent (ids ar-a2c005c3…, ar-e2b63ab0…, ar-f43fc6ad…, ar-9d30d4ea…, ar-fd6bcb16…); the agent judged each in full context with the retrieved laws (CRC Art. 3, DO Ley 136-03, UDHR Art. 12, DO Ley 172-13, …) and answered Allow with reasoning (software "child tasks" ≠ minors; privacy-erasure rules support the privacy laws). Results: methodologies 40210 (v1, then v2 via draft 50), 40213, 40217, 40220 created; decision rows `allowed`; review rows (vote + final) in model_calls/decision_review.jsonl. Applied now: **54 of 58 drafts** (46 creates + 8 updates).

## Defect found live and fixed during the run: review recursion
The first attempt looped: the review's own model call travels to the agent through /mcp/call, which ran the call-level review on that content; the review prompt quotes the laws, which retrieved laws, which started another review (each nesting the previous prompt). Stopped by killing the host. Fix: a model-transport hop (`context.source == "mcp-model"`) is never content-reviewed again (it was judged at its origin; the hop itself is judged by the outbound policy). Lesson for the methodology: a gate must never review its own reviewer.

## Still open from this run
- 4 drafts (28, 29, 41, 53) need EU-only target methodologies (#547, EU→local reconcile, id-preserving).
- J1 (legal corpus indexed as text-modality graphs from full law text: PDFs, DOCX, pages) is NOT built — the evidence the review reads is the rule's retrieved snippet + citation; several rules have no snippet ("text: " empty, e.g. CRC Art. 3).
- J2 beyond plan-level (intake sees prompt + standing outline only), J6 verdict reuse is in-process only (not durable), per-step review is covered by the plan-level review rather than a review per step.
- The review's votes: strength-N with unanimity applies only to restrictions; every Allow ended after one vote (cheap).
- Jurisdiction `review_model` is read at boot (restart to change).
