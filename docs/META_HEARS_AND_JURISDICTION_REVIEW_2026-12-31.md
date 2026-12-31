# What the meta and consciousness hear, where the jurisdiction gate runs, whether anything is doubled, and a verdict on the recent work (2026-12-31)

> **The finalized design is in docs/JURISDICTION_SETUP.md, "How it works (finalized 2026-12-31)".** This file is the review that led to it: sections 3 and 5 (official sources, what to build next) are superseded by that text.

Status: read in code at `c5862955` plus the working-tree edit named in section 5; counts are from this instance's data directory. Built-not-live means: edited, compiled, tests passing, but the running host is older and must be rebuilt and restarted (the operator's step).
Prompted by the operator's questions: does the meta already hear all calls, MCP and logs; the tasks are its window; is jurisdiction part of that or are we going through it twice; what does "backup" mean for official sources.

## 1. What the meta and the consciousness actually hear (verified)

| Source | Reaches the meta? | How (verified) |
|---|---|---|
| A TASK changing state | YES, first | `ripple_class::classify`: `Task`, `TaskContext`, `TaskExecutionState` are META ripples. `task/mod.rs::emit_task_ripple` is the single site; it also wakes the assistant. |
| A task that FAILS (a step that cannot continue; since section 7, a walk blocked by a gate) | YES | `actors::TaskFailedActor` turns `status == failed` into a `TaskFailure` finding (a meta ripple) with the error text. (CORRECTED: at `c5862955` a blocked walk had no task to fail, because the task was created after every gate; the block reached the I-Loop only through the chat-turn signal.) |
| A task parked on a gate | YES | `mark_awaiting` sets status `awaiting` + `await_id` and emits the `run_state` signal; the status change is a Task ripple. |
| A walk that waits INSIDE a gate (Stage 0 / 8b review, `wait = true`) | NO at `c5862955`, YES since section 7 | CORRECTED: I wrote that "the task stays `running`". There was no task: it was created at Stage 9, after both legal checks. The one finding ripple carried no content and no loop could read the hold behind it, so nothing was heard. |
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
| **`mcp::call_global`** (tool steps INSIDE a walk via `tool_routing.rs:307/512`, the consciousness proposals `proposals.rs:625`, the sensor ticks `actors.rs:1226`) | **The Block replay (`check_call_gate`) and, for HTTP/SSE tools, the outbound policy; no payload review of its own.** (CORRECTED TWICE 2026-12-31: first I wrote that a tool step is re-judged as a payload at the call, which is true only over HTTP `/mcp/call`; then I overstated the opposite as "the biggest gap". CORRECTED A THIRD TIME, same day: "tool routing sends only the step text" was false. A provider step sends its structured `args` when it has any, with results of earlier steps and session handles filled in, and Stage 8b was never shown them. And the Block replay could never match: it stored one text and looked up another. Both are fixed, see section 7.) | walk-bound |
| `/mcp/call` over HTTP (agents, external callers, the prompt pipeline's model hop) | the ACTUAL call input, in full, against the call's own project scopes; clean allows are cached for a TTL | walk-bound when the call carries its task (it now reads it), otherwise not |
| `/pipeline/execute` | the same, only for pipelines 9, 12, 14, 32, 56 | no |
| Outbound seam (policy) | agreements, personal-data shapes, operator approvals, destination region | both |
Over HTTP `/mcp/call` it is NOT the same review twice: a call is judged as the real PAYLOAD (what it sends), a different content from the plan text of Stage 8b. A tool step that runs in a walk goes through `call_global`: since section 7 it is ENSURED when it sends exactly what the plan review covered, and reviewed at the call when it sends anything else. The overlap over HTTP is by design (operator 11-15: every call is reviewed or ensured) and the clean-allow cache keeps it cheap. A call that is not a walk (an agent, a loop, the UI) gets the call layer and the outbound seam only, no Stage 0 / 8b, because there is no walk. The reviewer's own model call is ENSURED against the review in flight (not skipped, recorded). The one true duplication risk was in MY new signals, fixed below (4).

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
| Walk requirements (7), re-check every source (20), M17 rows, M3 door, RE tag optional | KEEP | small and tested |
| AWAITING_OPERATOR as a decision (18) | WRONG, undone in section 7 | it turned a held walk from a resumable pause into a lost request |
| Meta hears holds (`surface_held_items_once`) | CHANGED today | first version doubled the task window: it made a todo for task-bound holds and a ripple for tasks already `awaiting`. Now: task `awaiting` = already heard, surface nothing; task still `running` (waiting inside the gate) = one finding, no todo; NO task = finding + todo. |
| A Block on a call with no task | ADDED | `JurisdictionBlock` finding only when `task_id` is None. (The rest of this row said a block inside a walk fails its task; that became true only with section 7.) |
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

## 7. The second review and what it changed (2026-12-31, operator: "fix all properly")
Source: the operator's messages, the code at `b62da5d0`, the live data directory. BUILT means compiled with tests passing; none of it runs live until the host is rebuilt and restarted.

| What was wrong | What it is now (BUILT) |
|---|---|
| A walk's task was created at Stage 9, after the intake review, the consciousness gate and the full legal gate: the window showed nothing of planning, a wait or a block | `open_walk_task` opens it at intake, running. A failure or a hold before the first step pauses it, a block or decline fails it with the reason, a question to the user pauses it (`settle_before_steps`). While a gate waits the task is `awaiting` (`mirror_gate_waits_once`) |
| A walk held by policy before Stage 9 was returned as a failure and its request lost (my finding-18 change); a walk paused at a gate with a drafted plan resumed straight into its steps, past the simulation and both gates (older) | A hold is a resumable pause again. A pause before the first step re-runs the request from the start, under the same task, through every gate; a pause inside the steps has its plan judged again before it continues |
| My legal to-dos were queued prompts the auto-executor would have run as walks; the executor never marked anything done (a missing `.await`), so one stress-test item ran 18 times | `task::executor_may_run` decides; the queued record is completed after its walk |
| A restrictive verdict ended the walk (the 2026-11-15 design, G1 to G3, was never built and was missing from the 12-30/31 plans) | The gate loop in `execute_stages`: the plan goes back to the planner with both gates' reasons and the cited laws, is simulated and judged again in full; it ends only on a no that re-planning did not resolve. The legal gate now runs before the consciousness gate, which is shown its result |
| The Block replay compared two different texts and never matched | A blocked call is remembered under the text the call gate looks up; tested through that gate |
| An in-process call with arguments was not reviewed | `mcp::ensure_or_review`: ensured when a review covered exactly that content today, otherwise reviewed; the plan review is now shown each step's provider, tool and arguments |
| A saved Allow had no date | Valid for its day, like a Block |
| Graph edges pointed at the keyword candidates | Edges, decision rows and the chat turn carry the laws the review CITED |
| I had called the I-Loop a reader of legal holds | It is not one (operator 2026-12-31): it is the self-question bank tied to identity, not a judge or a legal reviewer. A feed drafted for it was removed the same day; a hold is heard through its task, its finding and its order item |
| A hold that came back after a restart stayed silent; `jurisdiction_unknown_region` was never surfaced; the to-do named the wrong panel for a confirmation | Each opening is surfaced; the kind is included; the text names the right place |
| Tags fed the gate from the project only, and the one writer wrote free text on a container the gate did not read | Project, workspace and the target a call names are read; `re_target_create` takes scope codes and, separately, a declared basis in words |
| The digits after a decimal point counted as a card number | They do not. (A second judge for pattern hits was drafted the same day and REMOVED: a new model call site is the last resort of the expansion guide's review-before-judge rule, and correcting the pattern was the fix.) |

Added after that review, same day (the finalized design in docs/JURISDICTION_SETUP.md), BUILT:

| What | Where |
|---|---|
| Every judged decision is a `JurisdictionDecision` node under `/Jurisdiction`, kept indefinitely, with edges to the laws it cited; the final reviews made before this join once, marked as imported and without laws | `jurisdiction/decisions.rs` |
| The meta keeps the laws current: one due source at a time as a normal task, its capture judged (call site #96), a changed law = a proposal for the operator | `jurisdiction/law_check.rs`, `POST /jurisdiction/law_change`, two buttons in the Jurisdiction panel |
| The consciousness reviews the new decisions as they become nodes, and writes an insight citing each one that restricted or that the operator took | `consciousness/review.rs::review_jurisdiction_decisions` |
| A changed rule file is a `LegalChange` ripple while the host runs | `src/lib.rs` |
| Each law is loaded once (duplicate rule-set containers made 57 laws load as 114) | `jurisdiction.rs` |
| A saved chunk verdict that cannot be read is judged again (it read as Allow) | `decision_review.rs` |
| Decisions never enter another walk's prompt context | `span_out.rs`, context_aggregation pipeline |

NOT built: gates G4 to G6 (one shared context, concurrent verdicts, the same loop for steps added mid-walk: those are re-checked, and a restriction pauses the task); per-user jurisdiction (there is no user entity on the graph to carry a scope: a design decision); the captured text as the judge's evidence, and the source registry's content; law-driven asking for personal data; requirements over methodologies and listings; the four fixture walks J-T1 to J-T4.

## 6. Health to watch (all in `tools/health_probe.py`, `jurisdiction_and_meta`)
`awaiting_open` (by kind, age, attempts), `decision_log` (outcomes, `outbound_rows_shapes_only`, `full_gate_rows`, `mcp_call_rows`), `legal_review` (queue, reasons, checks ever logged), `meta_heard` (holds surfaced, closed, source failures, registry scopes), `chunk_verdict_cache`, `call_spans_last_write_age_s`. Readings are numbers and ages, no pass marks.
