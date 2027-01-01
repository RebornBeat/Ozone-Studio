# Consciousness + jurisdiction gates inside the simulation loop (operator 2026-11-15) — design, comparison, plan.
STATUS 2026-12-31: G1 to G6 are in the code, not yet live. G1 to G3: `execute_stages`, `judge_plan`, `gate_feedback`. G4: `gate_context`, assembled once per judgement and read by both gates. G5: both gates judge at the same time from the unchanged state (`judge_resolved_plan`, `judge_consciousness`), and their outcomes are written after both answered. G6: `walk_expansion::expand_walk` takes the steps it adds through the same loop; the reasons become conditions on the NEW steps only, and a no that stays removes them and pauses the task.
Operator: simulation, consciousness and jurisdiction are all zero-shot call sites that can run together in the simulation loop — "the best place for both"; they are expansions and must follow the expansion/call-site guides; every edit captured.

## 1. How the walk is wired today (verified in src/orchestrator/stages.rs ~300–390)
Stage 6 blueprint (+ capability-closure loop) → **Stage 7 simulation** → E15 feasibility re-plan loop (re-plan + re-simulate while feasibility is LOW and improving; one blind re-design marker) → **Stage 8 consciousness gate** (`stage_5_consciousness_gate`, awaits meta, never fails open) → **Stage 8b jurisdiction full gate** (`stage_jurisdiction_full_gate`, stage key 14) → execute. Walk expansion mid-walk re-runs the jurisdiction full gate over the new plan (walk_expansion.rs:135). A restrictive verdict at 8/8b ends the walk with an Err (hard stop); it does NOT feed back into planning. The simulation's re-plan does not yet carry the simulation's own risks into the planner's context (finding #40).
Guide constraints (ZERO_SHOT_EXPANSION_GUIDE §1/§6, 2026-11-10 addendum): mechanical first; every site through the resilient metered path (retry + fallback + capture + budget); yes/no with strength-N, no confidence; zero-shot may RECOMMEND — only an ADD/DROP with unanimity or a human decision changes state; document every site in the four registries (done for the jurisdiction review: ZERO_SHOT_CALL_REGISTRY #35, CONTEXT_REGISTRY, CALL_ROUTE_REGISTRY R40).

## 2. The design
One **gate loop** around the plan: simulate → independent verdicts (feasibility from the simulation, consciousness, jurisdiction) over the SAME assembled full context → if any verdict restricts or feasibility is low, **re-plan carrying the reasons** (the verdict text + cited laws / alignment concern) and re-simulate → re-judge. Bounded by PROGRESS, not a count (another round only while the set of restricting verdicts shrinks). A restriction that survives a re-plan that made no progress is the decisive NO: the walk stops there with the cited reason. Meta always answers yes/no; "cannot judge" awaits, it is never a stop.
## 3. Compared with today
| | today (sequential, terminal) | gate loop |
|---|---|---|
| model calls per walk when everything is fine | simulation + consciousness (chunks × strength-N) + jurisdiction (chunks × strength-N) | the same calls — a loop adds NO calls when nothing restricts |
| when a gate says no | the walk ends | the plan is re-designed against the cited reason and re-judged; the walk ends only on a no that re-planning could not resolve |
| context assembly | assembled separately by each gate (AMT render, plan, methodology rules, simulation) | assembled ONCE (`render_full_review_context` + consciousness traversal + simulation context) and shared |
| latency | gates run one after the other | the independent verdicts can run concurrently on a read-only snapshot |
| independence of judgments | independent calls | unchanged — NOT merged into one prompt (merging weakens independent yes/no votes) |
So the gain is not fewer calls; it is (a) a lawful/aligned plan instead of a dead walk, (b) one context assembly, (c) lower latency, (d) one place where "increase feasibility" covers law and alignment as well as capability.

## 4. Plan (each stage: edit → compile → tests → live on the DR host with the agent as the model → ledger)
| stage | work | id |
|---|---|---|
| G1 | typed gate outcome (`Pass` / `Rework(reasons)` / `Hold`) instead of `Err(String)` for restrictive verdicts at stage 8 and 8b; `Hold` = awaiting | #555 |
| G2 | the re-plan carries the simulation's risks AND the gate reasons into the planner's context (closes #40) — `state.gate_feedback` rendered into the planning prompt when `state.replan` | #556 |
| G3 | the gate loop in stages.rs: after the simulation (and its feasibility loop) → verdicts → rework → re-simulate → re-judge, progress-bounded; the decisive NO message cites the law / concern | #557 |
| G4 | one shared full-context assembly passed to both gates (no second AMT render) | #558 |
| G5 | the two gates' verdicts computed concurrently from a read-only snapshot (needs the gate bodies split into read-only judge + state-applying apply) | #559 |
| G6 | the same loop on walk expansion (new steps re-enter simulate → gates) | #560 |
| T | tests: restrictive verdict ⇒ re-plan with reasons ⇒ passes; no-progress ⇒ decisive stop citing the reason; unjudged ⇒ awaiting; nothing restricts ⇒ no extra calls (call-count assertion) | rows GL-T1..T4 |
