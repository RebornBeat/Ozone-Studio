# Engine visual: call graphs in the 3D world, per-modality sites, task selector — report (2026-11-12)

Commit 453894c (docs, probe, UI, CSS); host/MCP hunks (grpc/mod.rs, orchestrator/call_graph.rs, ozoneClient.ts, tools/ozone-mcp/server.mjs) were swept into b0b6589. Parse-only; nothing compiled, rendered or run; EU untouched. The fork's shared-context file claims returned empty (`claimed: []`), so it held no real claims (the file_claim argument shape may differ). Written by the parent from the fork's output. Checklist lines: CHECKLIST_LINES.md (L280–L286). Design review: DESIGN_REVIEW.md.

## What existed
3D world: `graphkit/GraphWorld3D.tsx`, `layout3d.ts`, `GraphNativeWorkspace.tsx` (project root, one hub per modality graph with its nodes clustered around it, files, containers); WebSocket node-construction events pulse the exact node a modality pipeline just built for 5 s. Host served /callgraph/system|live|files, UI only a collapsible list (`CallGraphView`). Stage events and finished calls carry `trace_id`; the task record carries `inputs.trace_id`.
Missing: the world did not know the call graphs; no per-modality pipeline sites, ordered traversal or run list; events not scopeable to a task; the world trimmed itself to 2400 graph nodes / 300 containers / 300 files (a cap).

## Built
- Host: `GET /callgraph/runs[?since_ms]` (every recorded run, newest first, joined to its task id/status/progress); `GET /callgraph/events?task_id|trace_id&after_ms` (one run's stage events + finished calls after a cursor, time-ordered, `next` cursor). Both stream files with no row cap; session-protected on strict hosts; unit test for ordering/cursor.
- Layout (pure, `graphkit/callGraphLayout.ts`): walk/loops/routes graphs as stacked planes; one site pad per modality from the pipeline registry (ids 100–126 plus one pad for general/consciousness); lit state derived only from real events (call-site label, pipeline id, stage name) then upward over real edges; unplaceable stage names/calls are reported, never dropped.
- Engine region (`CallGraphWorld.tsx`, inside the existing canvas): instanced/batched nodes + edges; ran = brighter, failed = red, fired in the last 4 s = pulse; a traversal path with a travelling head replays event order; click-to-traverse as in the published explorer; clicking a pad solos that modality's graph in the project world.
- Project-world traversal (`WorldTrail.tsx`, `runTrace.ts`): the run's node events drawn in arrival order as a path through the modality graphs.
- Task selector (`TaskSelector.tsx`): "Global — every live run" or one run (keyboard-accessible native <select>); a cursor per trace so concurrent runs stay independent; last choice persists.
- Inspector (`CallGraphInspector.tsx`): file:line + Copy, leads-to / reached-from links, Back trail, per-node run stats, chronological event list in chunks of 200; classic `CallGraphView` docked below as the accessible fallback.
- Wiring: selector in the header, call-graph layer toggle, dock "Call graph" tab; camera flies to the region when the layer turns on. Layout `MAX_*` limits are now `Infinity`; fly-to distance and far plane widened.
- MCP/docs: `ozone_callgraph_runs`, `ozone_callgraph_events`; probe `tools/third-party-verify/10-engine-visual.mjs` (not run); GRAPH_NATIVE_UIUX_GUIDE §10; registry R59/R60.

## Limits (stated by the fork)
- Node events carry no trace id, so the construction path for a selected run is scoped by that run's time window; two runs building in the same project at the same moment share a window (the view says so). Fix: stamp `trace_id` on `OrchestrationNodeEvent` at `/orchestration/node-event`.
- A call is lit only when it finishes (the call row is written then). Routes plane has no run overlay. Stage matching is name-based (unmatched names are listed, not placed). The new host test sets the process-global `OZONE_ZSEI_DATA_DIR` (check interference at first test run). Large-substrate GPU performance is unverified, now that nothing is trimmed.

## Check first at UI type check / cargo check
Hook order in `GraphNativeWorkspace` (worldTrail placed below the `layout` memo); lazy `CallGraphRegion`/`WorldTrail` children of lazy `GraphWorld3D` under R3F Suspense; drei `Line` props (`transparent`, `opacity`, `depthTest`) and `.some` on the lighting typed arrays; `CallGraphView` props `taskId`/`follow`; host `list_tasks(None, None, usize::MAX, 0)`, `crate::task::TaskData` path, borrow in the by-trace loop.

## UPDATE 2026-11-13 (R2 compile review): node events now carry the trace id
`POST /orchestration/node-event` reads `x-ozone-trace` (the walk's trace id, the same header `/zsei/query` already receives; a body `trace_id` is accepted as a fallback), `OrchestrationNodeEvent` gained an additive `trace_id: Option<String>` (`#[serde(default)]`), the WebSocket `node_event` frame carries `trace_id`, and all 25 modality pipelines' node-event posts send `x-ozone-trace` from `OZONE_TRACE_ID`. `runTrace.ts` `trailForRuns` now scopes an event that carries a trace id EXACTLY by it; only an event with none (an older pipeline binary, a call outside a walk) falls back to the run's time window, and the HUD says how many were scoped each way (`trailDerivedCount`). The "limits" bullet above about the time window applies only to such events now. Pipelines must be rebuilt (the header is in their source) for events to carry the id.
