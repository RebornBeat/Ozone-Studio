# Tying simulation + consciousness + jurisdiction into one loop WITHOUT dropping or losing any work (operator 2026-11-15)
Companion to GATES_IN_SIMULATION_LOOP_2026-11-15.md. Rule: nothing that any of the three does today may be dropped, merged away or weakened. Method: **wrap, never rewrite** — the loop CALLS the existing stage functions unchanged, in the order they run today; the first pass through the loop is literally today's sequence; everything new is additive (typed outcome at the boundary, feedback carriage, an outer loop and a rework branch that only runs when a verdict restricts). Nothing is deleted from `stage_4_zero_shot_simulation`, `stage_5_consciousness_gate`, `stage_jurisdiction_gate` or `stage_jurisdiction_full_gate`.
Inventory read from src/orchestrator/stages.rs (7: 2307–2790; 8: 2791–3035; the loop site ~300–390) and jurisdiction.rs (stage 0: 369–590; full gate: 654–780).

## A. Simulation (stage 7, `stage_4_zero_shot_simulation`) — what it does today and what the loop does with it
| element (file:line) | in the loop |
|---|---|
| no AMT ⇒ returns Ok(()) (2325) | unchanged |
| RICH CONTEXT: AMT tree rendered in full then window-sized (cuts recorded), entities, classified file graphs, jurisdiction summary (shared `jurisdiction_summary`), methodologies block (every methodology, none capped), consciousness-gate state ("it RUNS AFTER this simulation"), traversal-backed related names (best-first, token-aware), host-computed PROVIDER STEP CHECKS (missing required provider ⇒ durable missing capability + ripple + methodology gap) | unchanged. The prompt's "consciousness gate runs after" note becomes "…and re-runs after any re-plan"; the jurisdiction summary now also receives the review's cited warnings |
| `metered_execute_resilient(.., "zero_shot_simulation")` (retry + fallback + capture + budget); an unreadable simulation is a FAILED stage, never `{}` | unchanged |
| clarifications: `clarifications_needed` ⇒ `state.clarification_points`, `needs_clarification` (blocking ambiguity only) | unchanged; on a re-simulation, points are DE-DUPLICATED, never dropped (finding #39: a clarification stop must still stop the walk) |
| step predictions: array shape, drifted `step_N` shape, non-object kept as a risk bucket (nothing dropped) | unchanged |
| `state.simulation_result` (SimulationOutcome incl. host checks), `record_stage_timed` | unchanged; each loop round replaces the result and adds a stage row labelled with its round (history of rounds kept in the thinking log) |
| `state.missing_capabilities.push(..)` per round | made idempotent by (kind, name, source) so a re-simulation does not duplicate rows — existing rows are kept |
| E15 feasibility re-plan loop (re-plan + re-simulate while LOW and improving; one blind re-design marker `__feasibility_replan__`) | KEPT as is; it becomes the first rework trigger of the same loop (feasibility is one of the three verdicts) |
| capability closure on the spot (`close_capability_gaps`) before re-plan | kept; also the action taken when a rework needs a capability |

## B. Consciousness gate (stage 8, `stage_5_consciousness_gate`)
| element | in the loop |
|---|---|
| runs only when `consciousness_enabled`; else a "Skipped (disabled)" row | unchanged |
| the FULL TRAVERSED PICTURE assembled once (AMT tree window-sized, blueprint, jurisdiction outcome, methodology rules, simulation self-critique) and carried unchanged across every model-switch attempt | unchanged; the same assembly function is shared with the jurisdiction review (G4) — it reads the same sources, so one assembly instead of two |
| `execute(39, …)` through the adapter, markers [8.1]/[8.2]/[8.3] | unchanged |
| doctrine (2026-11-01): decided ONLY by meta; cannot judge (error / rate limit / empty / ReviewPending / ReviewFailed / no decision) ⇒ durable awaiting item (`consciousness_gate`), `record_attempt`, backoff, hub wake; never fail open, never a human; cancelled ⇒ `Err("AWAITING:<id> cancelled")`; `mark_resolved`/`mark_applied` | unchanged — this is exactly the behaviour the jurisdiction review adopted |
| `state.gate_result = GateResult{decision, reasoning}` | unchanged; each round overwrites it and the earlier rounds are kept in `state.gate_history` (new, additive) |
| `Decline` ⇒ `Err("Consciousness gate declined: <reasoning>")` | the Err text is preserved verbatim as the Rework reason / the decisive-stop message; a Decline that survives re-planning with no progress ends the walk with the SAME text |
| `ProceedWithModifications`, post-execution consciousness (stage 12), consciousness review pass (meta) | unchanged (the loop does not touch stages 12 or the review pass) |

## C. Jurisdiction (stage 0 soft run + stage 8b full gate)
| element | in the loop |
|---|---|
| stage 0 intake: instance region resolution, rules from the graph (`rules_source`, compiled global fallback only when no Global rule exists), intake review (always runs now), unknown-region policy (`block` / `await_operator` / warn), per-jurisdiction REQUIREMENTS at walk entry (`walk_effects`: blocked / held agreements), `record_confirmation_awaiting`, append-only decision rows (`orchestrate_intake`), `state.jurisdiction_gate_result` | unchanged and stays BEFORE the loop (it is the soft run; the loop starts after the blueprint exists) |
| stage 8b full gate: resolved plan = every step description + sub-step + simulation + prompt; the always-run full-context review; decision row `orchestrate_full_gate`; merge into the carried intake result (matched / warnings / confirmations / pending / blocked); stage row 14; `Err(jurisdiction_block_message)` on a block | unchanged; on re-runs the merge DE-DUPLICATES warnings and confirmations (no loss) and the decision row records the round |
| walk-expansion re-run of the full gate (walk_expansion.rs:135) | unchanged; G6 sends new steps back through the same loop |
| step/call gates, outbound policy (agreements → destination → personal-data shapes → approvals), P2P serve, erasure | untouched |

## D. New, additive pieces (none replaces anything above)
`GateOutcome { Pass, Rework(reasons), Hold }` returned beside the existing Err text (G1); `state.gate_feedback` rendered into the planner's context when `state.replan` (G2, closes #40 — it also carries the simulation's own risks); the outer loop with progress-bounded rounds and the decisive-stop message (G3); one shared full-context assembly (G4); concurrent verdicts (G5, only after a read-only/apply split of each gate); the loop on expansion (G6).

## E. Equivalence + preservation tests (written BEFORE the loop is switched on; rows GL-P1…)
| row | proves |
|---|---|
| GL-P1 | with all three verdicts passing, the loop produces the SAME sequence of stage rows (7, 8, 14), the same `state` fields (simulation_result, gate_result, jurisdiction_gate_result, missing_capabilities, clarification_points) and the same number of model calls as today. **Recorded from a REAL walk on the live system (no mocks — operator doctrine)**; the mock-driven prefix test added on 2026-11-15 was REMOVED the same day |
| GL-P2 | the clarification stop still stops the walk, including when it appears on a re-simulation |
| GL-P3 | the consciousness await loop is unchanged: unjudged ⇒ awaiting item + backoff; cancelled ⇒ the same Err text; never fail-open |
| GL-P4 | a Decline / Block that re-planning cannot resolve ends the walk with the original reason text and cited law |
| GL-P5 | a re-simulation does not duplicate missing capabilities, clarifications, warnings or confirmations, and loses none |
| GL-P6 | stage-0 requirements holds, unknown-region policy and decision-log rows are unchanged |
| GL-P7 | the feasibility re-plan (E15) behaves exactly as today when only feasibility is low |
| GL-P8 | provider-step checks still capture the missing-capability gap durably (no loss on re-run) |
Order: record the golden run on today's code → add the additive pieces behind the existing first-pass sequence → run GL-P1…P8 → only then enable the rework branch.
