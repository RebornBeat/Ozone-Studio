# Engines full-space, walk animations, deployment and guides — 2026-12-15

Every edit below is **EDITED, not compiled** (edit phase). The one check that was run: `ui/node_modules/.bin/tsc --noEmit -p ui` → exit 0 (type-check only, no emit). The Rust edits have not been through `cargo`.

## 1. A selected engine takes the whole space
Operator: "when we click on an engine it still shows the 3D file thing … an engine when selected should take up the whole space."
- `ui/src/components/ProjectWorkspaceViewer.tsx` — passes `fullSpace={section === 'engines'}` and `fullSpaceLabel` (the engine's name) to `GraphNativeWorkspace`.
- `ui/src/graphkit/GraphNativeWorkspace.tsx` — props `fullSpace`/`fullSpaceLabel`; `expanded = dockExpanded || (fullSpace && !worldPeek)`; the 3D world is **not drawn** while expanded; a **Graph world** button (and Esc) brings it back (`worldPeek`), the engine stays mounted so its state is kept; Inspector tab hidden while expanded (falls back to the lens view via `tab`); the close-dock X is hidden in full-space.
- `ui/src/App.css` — `.gnw-fullspace`, `.gnw-back`.
- History: a script of mine truncated this file to 0 bytes and a concurrent `git add -A` recorded it; restored byte-identical from `9ce57c8` (commit d6791d3) before the edits were re-applied. Nothing else was restored.

## 2. Walk animations (design: `UI_ANIMATION_DESIGN_2026-11-03.md`)
What the repo already had (design doc is partly stale): `[6.tools]`, `[7.0]`, `[8.1-3]`, `[8b]`, `[10.step]`, `[13.0]` markers **are emitted now** (stages.rs 1681, 2598, 3109/3288/3396, 400, 4014, 421) so E4 needed no edit; `prefers-reduced-motion` guard exists in App.css; `trace_id` was already on `node_event`.

Host (src/) — one new fire-and-forget `SignalHub` + `emit_signal(action, payload)` in `orchestration_events.rs`, forwarded verbatim by one block in `grpc/mod.rs` `handle_websocket`:
| id | frame | emitted from |
|---|---|---|
| E1 | `span_out` {task_id, step_index, trigger:"step", budget, tokens, fetched, budget_filled, fetch_cap_hit, frontier_left, items (no text, with fanout)} | `orchestrator/span_out.rs` end of `span_out_for_step` |
| E2 | `trace_id` on `orchestration_stage`; `trace_id`+`span_id` on `graph_event` (the Rust fields already existed) | `grpc/mod.rs` frames; `graph_events.rs` wire test now lists the two keys |
| E3 | `run_state` paused (step, real error) / awaiting (await_id) / resumed | `task/mod.rs` `pause_for_error`, `mark_awaiting`, `resume_paused`, `resume_awaiting` |
| E5 | `amt_growth` {amt_container_id, change:"deepened", source, route, trigger_detail, task_id} | `orchestrator/amt_loop.rs` at "branch deepened". No node ids are sent: the loop deepens by container and does not name a node |

UI: `graphEventClient.ts` (types, `onWalkSignal`), `hooks/useWalkFeed.ts` (the one honest feed: real frame counts, socket state, frozen last state when offline), `components/WalkAnimations.tsx` (**FanoutLens** replay + tray + budget gauge + frontier, **StepWave** with amber pause ring / blue awaiting ripple, **BlueprintForge** gather→tools→AMT→blueprint with the finale only on a successful stage 6, **AmtGrowth**), mounted collapsed in `OrchestrationPanels.tsx`; styles at the end of `App.css`.

## 3. NOT done (named, not hidden)
- Fan-out Lens is a 2D tray/replay; the GraphWorld3D instanced wave (per-instance `appearAt`, edge `uProgress`) and per-engine choreography (Code → CAD → 3D → kinematics) are not built.
- `run_state` has no `completed`/`failed` emitter and no jurisdiction-arch visual; the awaiting resolver kind (meta vs person) is not in the frame.
- E1 only for trigger `step`; `amt_reexpansion`, `i_loop`, `ripple` triggers not emitted. `amt_growth` for the stage-5 build and `branch_added` with node ids not emitted.
- E6 (modality pipelines posting `node_event` per typed edge) and E7 (`pipeline_location` forwarding) not done.
- Scope filtering still uses the hard-coded user/device ids; frames are shown unfiltered by project.
- Open design questions (replay vs incremental fetch frames, AMT per step) remain the operator's.

## 4. Rebuild and live checks (operator says when)
`cargo build --release` (host) → restart from the repo root → `cd ui && npm run build`. Then: `cargo test --lib graph_events` (wire test), run a walk and watch the panel counters (`frames: … span-out, run-state`), pause a step and see the amber ring.

## 5. Deployment and guides (fork-owned)
`.github/workflows/release.yml` (tag `v*`: pipelines + host + package + release-check + AppImage + SHA256SUMS + GitHub Release, optional rsync mirror to the website on secrets) and `ci.yml`; `docs/DEPLOYMENT_WHICH_IS_TRUE_2026-12-15.md` (corrections: installed layout already wins in the executor; build-pipelines built nothing on a fresh clone); `DEPLOY_WITH_OZONE_GUIDE.md` §1b-1d (release layout, absolute `data_dir`, bootstrap-peer procedure), `deploy/DEPLOY.md`, `deploy/ozone-studio.service`, `README.md` (download / build from source); `tools/calibration/DATA_SOURCES.md` + `data_manifest.tsv`; guide corrections (registry: auto-run is built; affinity, expansion, tools, test, remaining-work); CHECKLIST entry. Operator-only: fill `bootstrap_peers`, dry-run `release.yml` via workflow_dispatch, restart the host, push.
