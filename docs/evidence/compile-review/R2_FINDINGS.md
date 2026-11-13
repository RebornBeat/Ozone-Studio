# R2 compiler-style review — history / graph / storage / walk (2026-11-13)

Base: `93ee8ec` (last compiled + deployed build8, lib 265/265) → HEAD. Parse-only (rustfmt / node --check / ts.transpileModule); NO cargo, NO tests, per the operator. Read IN FULL: src/history/{mod,diff}.rs, src/integrity/mod.rs (+tests), src/file_beacon.rs, src/zsei/{mod,storage,query}.rs diffs, src/types/container.rs diff, src/durable_write.rs, src/orchestrator/{graphs,walk_expansion,graph_on_link,file_reader,call_graph,instrumented}.rs, src/link_guard.rs, src/walk_feed.rs, and the stages.rs / orchestrator/mod.rs / types/modality.rs diffs. awaiting.rs has no diff since the base.

## Defects found and fixed
| # | file:line | class | finding | fix |
|---|---|---|---|---|
| 1 | src/history/mod.rs `erase()` | logic / cache | the lazily built path→id map (`by_path`) kept pointing at items whose tombstones had dropped their paths | map reset at the end of `erase` (lock order latest→by_path, as `record_with`) — in HEAD via 95f984d |
| 2 | src/zsei/storage.rs `enqueue_local_op` | efficiency | `crate::mem_below_floor()` (a /proc/meminfo read) ran on EVERY enqueue while the queue was non-empty = a file read per container write under a flood | `mem_below_floor_cached()` (≤ 250 ms stale; the wait loop re-checks) — in HEAD via 95f984d |
| 3 | src/file_beacon.rs `poll_once`, `poll_watch` | logic | change detection used whole-second mtime + size: a same-size edit inside one second was never recorded | millisecond mtime in both (`FileState.modified` is only compared) |
| 4 | src/orchestrator/graph_on_link.rs `process_job` | concurrency | ONE read guard on the outer `Arc<RwLock<TaskManager>>` was held across the whole pipeline `Analyze` / `CreateGraph` await (minutes for a large file). The two writers of that lock (assistant.rs:489, amt_loop.rs:415) would queue behind it and, the lock being fair, every later `read()` (task routes, walks) behind them | new `tick()` helper: each `complete_item` takes a short-lived read guard; no guard is held across a pipeline call (7 sites) |
| 5 | /orchestration/node-event, `OrchestrationNodeEvent`, WS `node_event`, 25 modality pipelines, `runTrace.ts` | feature (requested) | node events carried no trace id, so the engine visual scoped a run's construction path by time window | additive `trace_id`: `x-ozone-trace` header (body fallback) → event → WS frame; pipelines send `OZONE_TRACE_ID`; `trailForRuns` scopes events that carry a trace id exactly, falls back to the window only for events without one; HUD reports the split; docs/checklist L291 updated |

## Read and found sound (no defect)
- history: chunk boundaries cover the input exactly (and the min/max rules); dedupe by whole-content hash; index append + fsync; `by_path`/`latest` lock order has no inversion; `migrate_legacy` is idempotent (ts+reason match, dedupe by hash, marker only on full success); `erase` tombstones + reference-aware sweep under the writer lock; `restore_file` records `pre-restore`; diff.rs Myers (`d == max` slice bounds, backtrack indexing, prefix/suffix trim, coarse guard, hunk grouping) agrees with the git-mcp twin.
- integrity: `create_snapshot` / `rollback` / `analyze_impact` / `verify_container` types and `spawn_blocking` ownership; both tests compile against the new store (tamper test mutates the chunk object).
- zsei: `pre_write_snapshot` (let-else, raw-bytes path, `retry_until_ok` closures borrow shared refs only), `restore_container_version` → `ZSEIQuery::UpdateContainer` (struct literal complete; restores metadata/context/storage/hints; error for a deleted container), header-flush retry loop.
- walk/link: `run_link_pass` borrows (the `entry` &mut across `.await`, `ctx.clone()` in the FnMut closure, `store` shared-ref captures); `deliver_then_link` (wo_link child, journal open before spawn, done after tick), `resume_link_passes` (BTreeMap destructure, idempotent `complete_item`); `walk_expansion` (BlueprintStep literal has all 20 fields; `AMTNode::new` is module-private but visible to the child module); the new outer expansion `loop` in `stage_6_to_8_execute_steps` (no use of `steps` / `step_queue` after it, correct `break` targets, `std::ptr::eq` on clone refs); OrchestrationState literals in mod.rs and the amt.rs test have every field (checked programmatically).
- durable_write.rs: lock order queues→journal everywhere; worker guard moves (`wait_timeout` consumes `g`, all followed by `continue`); journal replay; `retry_until_ok` bounds; tests.
- graph_on_link.rs: ledger lock vs path lock order, `claim` shadowing (RHS resolves to the fn), `.await` in a match guard, worker retry/backoff shift arithmetic, task-id types.
- file_reader.rs / modality_ext include: `json!` with variable keys and `if` values, `&[u8] != b"LASF"`, `Prepared::Text` as a fn, readers vs the extension table.
- call_graph.rs: `running_rows` / `events_since` / `runs_view` / `loop_sites` (closure-by-value `label_of` is Copy; `Value == &str` comparisons) / `meta_events_since`; instrumented.rs start markers (same `span.fields()` destructure as the existing finished row).
- walk_feed.rs, link_guard.rs: all `Value == &str|u64` comparisons, guard scopes, `try_for_each`.
- stages.rs: `rule_gate_rounds` (`trim_matches(|c| …)` is the std-doc form; `none` closure types resolve from the return type; `cited` borrow ends before `doubtful.retain`), `audit_rule_refs` (disjoint-field borrows), `close_capability_gaps` / `create_tool_for_capability` (all `tool_creation`/`mcp`/`network` signatures checked), `normalize_step_indices`, history context block, `GateResult` / `DecisionReview` literals without `confidence`.

## Uncertain — check first at the real `cargo check`
1. `graphs.rs`: `#[path = "file_reader.rs"] pub(crate) mod file_reader;` inside a non-mod-rs file (resolves to src/orchestrator/file_reader.rs by the reference rule; used as `super::graphs::file_reader` from graph_on_link.rs).
2. `retry_until_ok(.., || async { self.storage.read().await… })` in zsei/mod.rs: non-move async block inside an FnMut closure capturing shared refs (expected fine; the "captured variable cannot escape FnMut" error appears only for owned captures).
3. `file_reader.rs` `json!({ variant: … })` variable keys and `"format": if … { } else { }` values (expected fine: key tokens go through `(key).into()`, values are `$value:expr`).
4. `run_link_pass`'s future must be `Send` for `tokio::spawn` (holds `Arc<dyn StoreAccess>` — the trait is `Send + Sync` — and `&mut` into `loaded` across awaits).
5. `serde(default, skip_serializing)` on the non-Option `f32` `Relation.confidence` (no bincode anywhere, so no field-count hazard).
6. call_graph tests set the process-global `OZONE_ZSEI_DATA_DIR` (can interfere with parallel tests).
7. history `chunk_bounds` uses only the low 13 bits of a left-shifting gear hash (the boundary depends on the last ~13 bytes — fine for chunking, not a defect).
8. trace_id stamping: pipelines must be REBUILT (header is in their source); `OrchestrationNodeEvent` is constructed only in `emit_node_event`.

## Counts
defects fixed 4 (logic/cache 1, efficiency 1, logic 1, concurrency 1) + 1 requested feature; definite compile errors found: 0; uncertain compile-class spots listed: 8.
