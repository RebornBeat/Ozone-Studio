# What the meta and consciousness hear, where the jurisdiction gate runs, whether anything is doubled, and a verdict on the recent work (2026-12-31)

Status: read in code at `c5862955` plus the working-tree edit named in section 5; counts are from this instance's data directory. Built-not-live means: edited, compiled, tests passing, but the running host is older and must be rebuilt and restarted (the operator's step).
Prompted by the operator's questions: does the meta already hear all calls, MCP and logs; the tasks are its window; is jurisdiction part of that or are we going through it twice; what does "backup" mean for official sources.

## 1. What the meta and the consciousness actually hear (verified)

| Source | Reaches the meta? | How (verified) |
|---|---|---|
| A TASK changing state | YES, first | `ripple_class::classify`: `Task`, `TaskContext`, `TaskExecutionState` are META ripples. `task/mod.rs::emit_task_ripple` is the single site; it also wakes the assistant. |
| A task that FAILS (a walk blocked by the gate, a step that cannot continue) | YES | `actors::TaskFailedActor` turns `status == failed` into a `TaskFailure` finding (a meta ripple) with the error text. |
| A task parked on a gate | YES | `mark_awaiting` sets status `awaiting` + `await_id` and emits the `run_state` signal; the status change is a Task ripple. |
| A walk that waits INSIDE a gate (Stage 0 / 8b review, `wait = true`) | NO | the task stays `running`; the wait is a loop in `resolve_jurisdiction_review`; nothing changes the status. (One finding ripple is now emitted for it, see 4.) |
| Every MCP call | NO | the `tool_call` event is a `CoordinationEvent` container: category Coordination, "echo-prone, never meta by itself". `McpResult`/`McpEntity` are "noisy per call", not meta. |
| MCP/tool results | ONLY as findings | the ripple actors read real results and raise `SecurityFinding`, `CoordinationReceived`, `TaskFailure`, `CodeStaleness`; the chat turn and the capability / methodology gaps are the other producers of a finding. |
| Logs and flat files (`jurisdiction_decisions.jsonl`, `awaiting_items.jsonl`, `model_calls/*`, `capture/call_spans.jsonl`) | NO | read by host routes and the UI; none emits a ripple. |
| The assistant | tasks only | the seven trigger classes are computed from the task store (due, reminders, stalled, paused, cascade). |
So the answer to "doesn't it already hear all calls, MCP and logs": no. It hears TASKS (the window), the FINDINGS the actors make from results, and its own gap signals. A call that is not part of a task, and a wait inside a gate, were silent.

## 2. Where the jurisdiction gate runs, and whether it is "twice" (verified)
| Layer | What it judges | Walk-bound? |
|---|---|---|
| Stage 0 (`stages.rs:244`) | the raw prompt + the project's standing AMT outline | yes |
| Stage 8b (`stages.rs:401`) | the RESOLVED plan: steps, simulation, AMT branches including re-expansions, methodologies, rule verdicts | yes |
| AMT re-expansion (`walk_expansion.rs:135`) | runs 8b again over the new steps; a block takes the new steps out and pauses the task | yes |
| Tool-routing step gate | replays today's Blocks for identical content; judges nothing | in a walk |
| **`mcp::call_global`** (tool steps INSIDE a walk via `tool_routing.rs:307/512`, the consciousness proposals `proposals.rs:625`, the sensor ticks `actors.rs:1226`) | **The Block replay (`check_call_gate`) and, for HTTP/SSE tools, the outbound policy; no payload review of its own.** (CORRECTED TWICE 2026-12-31: first I wrote that a tool step is re-judged as a payload at the call, which is true only over HTTP `/mcp/call`; then I overstated the opposite as "the biggest gap". The verified position, per caller: tool routing sends only `{"query": step_description}`, the text Stage 8b already reviewed in the plan; proposals run only after the operator's own disposition on a whitelist; sensor ticks send `{}`. No current caller sends unreviewed content; the gap is structural, for a future caller, and low.) | walk-bound; its content is reviewed at the plan level |
| `/mcp/call` over HTTP (agents, external callers, the prompt pipeline's model hop) | the ACTUAL call input, in full, against the call's own project scopes; clean allows are cached for a TTL | walk-bound when the call carries its task (it now reads it), otherwise not |
| `/pipeline/execute` | the same, only for pipelines 9, 12, 14, 32, 56 | no |
| Outbound seam (policy) | agreements, personal-data shapes, operator approvals, destination region | both |
Over HTTP `/mcp/call` it is NOT the same review twice: a call is judged as the real PAYLOAD (what it sends), a different content from the plan text of Stage 8b. A tool step that runs in a walk goes through `call_global`, which has no payload review of its own; but its payload IS the step text (`{"query": step_description}`), which Stage 8b already reviewed in the plan (and re-reviews for steps an AMT re-expansion adds), so its content is reviewed, at the plan level and not a second time at the call. The remaining gap is structural only (a future in-process caller would not be reviewed unless it names what reviewed its content); see docs/LIVE_STATE_CAPTURE_2026-12-31.md section 3b. The overlap over HTTP is by design (operator 11-15: every call is reviewed or ensured) and the clean-allow cache keeps it cheap. A call that is not a walk (an agent, a loop, the UI) gets the call layer and the outbound seam only, no Stage 0 / 8b, because there is no walk. The reviewer's own model call is ENSURED against the review in flight (not skipped, recorded). The one true duplication risk was in MY new signals, fixed below (4).

## 3. "Backup" for the official sources (operator clarification)
Not a primary/backup pair per host: ALL the applicable official sources of a law, graphed TOGETHER, and the law is read as a whole across them. Design (not yet built; the first slice is the seed list in `jurisdiction/sources.rs`):
* each official host is a graph container (scope, tier, languages), each captured text a node `SourcedFrom` its host; the same law captured from two hosts is linked `SimilarTo` and their normalised text hashes compared; a rule is CONFIRMED by the set (the sources that agree), a disagreement is a finding, a host that fails is a GAP in the set (recorded, `LegalSourceFailure`), not a switch to a spare;
* `sources/<scope>.json` stays the seed: what a capture walk may open (the per-walk allowlist) and which tier may change a rule; the graph is the knowledge;
* emergency announcements: the same set is watched for change (hash) per host, so a gazette that publishes first is caught while another is down.

## 4. Verdict on the recent work (is it the best approach?)
| Piece | Verdict | Note |
|---|---|---|
| Verdict leaks (1, 2), daily Block replay (4), law-set chunk key (3), hop ensured not skipped (5), decision row without reasoning (9) | KEEP | closes paths that turned a restriction into an allow; tests run |
| Region: zone.tab first, HTTPS lookup (11) | KEEP | the vendor (ipwho.is) is the operator's to confirm; the 2-signal agreement rule limits harm |
| Per-request scopes: project tags, extends closure, nexus (6, first half) | KEEP | widens what each review sends; evidence tiering (19) waits for a measured run (accuracy first) |
| Call-level review reads the call's project and task | KEEP | needed so a walk's calls are judged in its own scope |
| Walk requirements (7), AWAITING_OPERATOR (18), re-check every source (20), M17 rows, M3 door, RE tag optional | KEEP | small and tested |
| Meta hears holds (`surface_held_items_once`) | CHANGED today | first version doubled the task window: it made a todo for task-bound holds and a ripple for tasks already `awaiting`. Now: task `awaiting` = already heard, surface nothing; task still `running` (waiting inside the gate) = one finding, no todo; NO task = finding + todo. |
| A Block on a call with no task | ADDED | `JurisdictionBlock` finding only when `task_id` is None; a block inside a walk fails the task and `TaskFailure` reports it |
| Call edges (`PartOf`, `JurisdictionScope`, summary, `call:unscoped`) | KEEP, with the scope-id lookup now cached 10 minutes | every MCP call passes there; it must not hit the store each time. Not yet: `CalledBy` to the task/step container (the container id is not on the call), the cited laws of a CLEAN allow |
| `allowed_shapes_only` label (16) | KEEP | honest only; law-driven asking is not built |
| Source registry (M14 slice 1) | KEEP as the seed | the graph layer of section 3 is the next build |

## 5. What is left, in the order I would build it
1. (done 2026-12-31: compiled, 60 tests passing, committed `60c98e31`) the no-doubling edit and the Block-without-task finding.
2. The capture walk: the meta starts a walk through `AppRuntime::orchestrate` (prepare, drop the guard, run), with the per-walk allowlist from `sources::allowed_hosts`, the text graphed (text modality), the hash recorded, `SourcedFrom` and `SimilarTo` edges across hosts (section 3), `LegalSourceFailure` on a failed host.
3. The judge that decides a rule change from captured official text (yes / no, strength-N, evidence = the captured text with its hash), and the write with a record and a kill switch.
4. `CalledBy` from a call to its step/task container; the cited laws of a clean allow recorded on the call.
5. Law-driven personal-data asking (a requirement or tag says it matters here); the vote model decision.
6. Registry content: every scope's official sources (the meta builds them); EEA layer for NO and IS; task, user and peer tags.
7. Finding 19 (evidence tiering) after a measured calibration run; finding 8 when a country first declares requirements.

## 6. Health to watch (all in `tools/health_probe.py`, `jurisdiction_and_meta`)
`awaiting_open` (by kind, age, attempts), `decision_log` (outcomes, `outbound_rows_shapes_only`, `full_gate_rows`, `mcp_call_rows`), `legal_review` (queue, reasons, checks ever logged), `meta_heard` (holds surfaced, closed, source failures, registry scopes), `chunk_verdict_cache`, `call_spans_last_write_age_s`. Readings are numbers and ages, no pass marks.
