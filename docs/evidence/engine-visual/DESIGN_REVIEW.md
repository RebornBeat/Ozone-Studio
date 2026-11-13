# Engine visual — design review (2026-11-12)

Scope: the dynamic 3D engine (the graph-native world) vs the operator's ask: *call graphs incorporated into the engine; each modality has its own site and traversal; a running prompt shows at its modality with animation through the traversal and context graphs; a selector to pick which running prompt/task to view; solid and up to par with the code call graphs.* Parse-only review of the working tree.

## 1. What existed (read in depth)
- **The 3D world** (`ui/src/graphkit/GraphWorld3D.tsx`, `layout3d.ts`, `GraphNativeWorkspace.tsx`; three + @react-three/fiber): one persistent world drawn from the GraphProvider substrate — project root, one hub per ModalityGraph container with its nodes clustered around it, files and other containers on outer shells; instanced meshes per shape, batched edge classes, camera fly-to, lenses (graph/files/fabric/hierarchy/engines-per-modality), solo-a-modality legend, inspector, dock with the classic views. Deterministic layout.
- **Live signal:** `graphEventClient` (WebSocket) delivers `graph_event`, `orchestration_stage`, `pipeline_progress`, `pipeline_location`, `node_event`; the provider turned `node_event` into 5-second construction PULSES on the exact node a modality pipeline just built (the only per-modality live visual).
- **The call graphs:** `/callgraph/system` (walk 14 stages → 17 functions → 15 call sites + 5 vote sites; 5 loops → 10 sites; 37 routes × 13 guardrails), `/callgraph/live` (one trace's finished calls and stage events), `/callgraph/files`. Their ONLY UI was `CallGraphView` (a collapsible LIST in TaskDetailPanel) and `FileGraphsView` — no 3D, no animation, no selector.
- **Run identity on the host:** every stage event and every finished call carries a `trace_id` (TRACE SPINE); the task record carries it in `inputs.trace_id`; `walk_feed` binds trace ↔ task ↔ participants.

## 2. What was missing vs the ask
| Ask | Gap found |
|---|---|
| call graphs incorporated into the engine | The call graphs lived only in a list view; the 3D world did not know them. |
| each modality has its own site | The world had a hub per modality GRAPH; it had no notion of a modality's *pipelines* (the code that works on it) or a place where a model call by that pipeline shows up. |
| animation through the traversal | Only construction pulses (node just built). No ordered traversal path, no stage/function/call-site lighting, no "currently active" state. |
| selector for multiple concurrent prompts | None: events were scoped by user/device or project only; the world could not be scoped to one task/trace; there was no list of runs. |
| up to par with the code call graphs | The call graphs had click-to-traverse (explorer) and file:line; the engine had neither for them. |
| hard facts | `/callgraph/live` is a point-in-time pull; there was no cursor-based events feed or run list. Node events carry no trace id (producers are pipeline subprocesses reporting by project). The world trimmed itself to 2400 graph nodes / 300 containers / 300 files (a cap, against the no-caps doctrine). `GraphWorld3D` fly-to and fog limits would have lost an off-origin region. |

## 3. What was built (all parse-only)
- **Host** (`src/orchestrator/call_graph.rs`, `src/grpc/mod.rs`): `GET /callgraph/runs[?since_ms]` — every recorded run (newest first) joined to its task (id, status, progress); `GET /callgraph/events?task_id|trace_id&after_ms` — one run's stage events + finished calls after a cursor, time-ordered, with `next`. Streams the files; no row cap; both session-protected on strict hosts; unit test for the cursor/ordering.
- **Layout** (`graphkit/callGraphLayout.ts`, pure): the walk/loops/routes graphs as stacked planes (barycentre column order, as the published explorer), plus a SITE pad per modality (from the pipeline registry: ids 100–126 + one pad for general/consciousness pipelines) on a ring; `computeLit` derives per-node run state from real events (call-site label match, pipeline id → pad node, stage name match; functions/stages/loops derived upward over the real edges); `traversalPath` = the nodes in event order. Unmatched stage names and unlabelled calls are REPORTED, never dropped.
- **Engine region** (`graphkit/CallGraphWorld.tsx`, drawn inside the existing canvas): instanced nodes, batched edges, lit/failed/active-pulse states, an animated traversal path with a travelling head, click-to-traverse (leads-to teal, reached-from amber, rest dims), pad click → solo that modality's graph in the project world.
- **Project-world traversal** (`graphkit/WorldTrail.tsx`, `runTrace.ts`): node events in arrival order drawn as a path through the modality graphs with a travelling head, next to the existing construction pulses. Scoped to the selected run by its TIME WINDOW (node events carry no trace id) — said on screen.
- **Selector + feed** (`graphkit/TaskSelector.tsx`, `runTrace.ts`): "Global — every live run" or one run (native `<select>`, keyboard accessible); per-trace cursors so concurrent runs stay independent; last choice persists (localStorage, optional). Polls `/callgraph/runs` (3 s) and the watched runs' events (1.5 s).
- **Inspector + accessible fallback** (`graphkit/CallGraphInspector.tsx` + the existing `CallGraphView` docked beneath): file:line + Copy, applies-at/detail, registry status, leads-to / reached-from links, transitive counts, Back trail, per-node run stats, chronological event list rendered in chunks of 200 (every event reachable).
- **Workspace wiring** (`GraphNativeWorkspace.tsx`): header selector, call-graph layer toggle (persisted), dock "Call graph" tab, HUD lines (what is watched, events, path length, unresolved), camera fly-to to the region.
- **No caps:** `layout3d` MAX_* set to Infinity (nothing is trimmed); GraphWorld3D fly-to/max-distance/far plane widened for the off-origin region.
- **MCP:** `ozone_callgraph_runs`, `ozone_callgraph_events` read tools (so agents follow a run the same way the view does). **Probe:** `tools/third-party-verify/10-engine-visual.mjs` (read-only; added to run-all).

## 4. What is still not there (honest)
- Node events have no trace id: the construction path of a selected run is scoped by time window, so two runs building in the same project at the same moment share a window. Fix = stamp `trace_id` on `OrchestrationNodeEvent` (producers are pipeline subprocesses; the host handler for `/orchestration/node-event` could stamp the current trace from the request envelope) — not done.
- A call row is written when the call FINISHES: a call in flight is not yet lit (it appears via `pipeline_progress`, which the engine view does not yet fold into the sites).
- Stage-name → graph-stage matching is name-based; stages whose event name does not normalise to a stage function name are listed, not placed.
- The routes plane is static (no run events map to routes).
- Real-GPU behaviour with very large substrates is unverified; nothing here was compiled or rendered.

> UPDATE 2026-11-13: the "node events have no trace id" fact above is closed by the R2 review — see REPORT.md "UPDATE 2026-11-13".
