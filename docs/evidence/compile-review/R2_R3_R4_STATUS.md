# Compile-review status — R2, R3, R4 (2026-11-13, finished by the parent without forks)

R1 is complete (R1_REPORT.md, commit 48266fb). R2 reached its full findings file before its fork stopped (R2_FINDINGS.md: 4 defects fixed + the requested node-event `trace_id` feature, 0 definite compile errors, 8 uncertain spots to check first at the real cargo check — copied below). R3 and R4 forks stopped before writing findings; the operator then asked to continue WITHOUT forks, so the parent ran the mechanical part of those reviews itself:

## R2 (from R2_FINDINGS.md)
Fixed: history `erase()` left the lazily built path→id map pointing at tombstoned items (reset); `enqueue_local_op` read /proc/meminfo on every enqueue (cached ≤ 250 ms); file beacon change detection used whole-second mtime + size so a same-size edit inside one second was never recorded (millisecond mtime); `graph_on_link::process_job` held one read guard on the outer `Arc<RwLock<TaskManager>>` across a pipeline await (minutes) starving its writers (fixed); node events carried no trace id → additive `trace_id` on `OrchestrationNodeEvent`, WS `node_event`, 25 modality pipelines, `runTrace.ts` (pipelines must be REBUILT).
Check first at cargo check: (1) `#[path = "file_reader.rs"] pub(crate) mod file_reader;` in a non-mod-rs file graphs.rs; (2) `retry_until_ok(.., || async { self.storage.read().await … })` non-move async block in an FnMut closure; (3) `json!({ variant: … })` variable keys / `if` values in file_reader.rs; (4) Send-ness of `run_link_pass` future for `tokio::spawn`; (5) `serde(default, skip_serializing)` on the non-Option f32 `Relation.confidence`; (6) call_graph tests set process-global `OZONE_ZSEI_DATA_DIR`; (7) history gear hash uses the low 13 bits of a left-shifting hash (fine, not a defect); (8) pipelines rebuilt for the trace_id header.

## R3 (host surface) — mechanical pass done by the parent
- All 111 changed `.rs` files since build8 (93ee8ec) parse under rustfmt.
- grpc/mod.rs: 109 `.route(` registrations; every handler named in a route exists as an `fn` in the file (0 missing); the only repeated paths are `/monitor/activity` and `/mcp/usage`, which are GET+POST pairs on different methods (pre-existing, valid for axum 0.7 MethodRouter merging).
- `Requirement`/`RequirementApplies` struct literals: only requirements.rs constructs them, both with `RequirementApplies::default()` (so the new `destinations` field is covered).
NOT done (needs a compiler or a deeper read than this pass): extractor ordering/Send-ness of every new handler, `auth/mod.rs` key-registry borrows and `decide_key` lock order, `pipeline_creds.rs` `blake3::keyed_hash` key type, `executor.rs invoke_pipeline` argument, the 24+35 modality/pipeline token-header insertions. These stay on the "check first at cargo check" lists in docs/evidence/security-final/REPORT.md and final-sweep/REPORT_REQUIREMENTS.md.

## R4 (UI + JS) — mechanical pass done by the parent
- All JS/MJS/CJS files changed since build8 pass `node --check` (0 failures).
- All 54 changed ui `.ts/.tsx` files transpile with 0 diagnostics; every relative import resolves to an existing file (0 missing); all 338 named/default relative imports resolve to an export (the single hit — `RunSelection` in TaskSelector.tsx — is a false positive: runTrace.ts re-exports it with `export type { RunSelection } from "../engineNav"`).
NOT done: real type checking (props/generics/hook order/R3F Suspense) — needs `tsc`; a `typecheck` script must exist in ui/package.json for the real gate (verify; add if missing).
