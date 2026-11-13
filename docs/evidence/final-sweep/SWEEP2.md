# Final sweep 2 — remaining small open items (2026-11-13)

Parse-only (rustfmt / node --check / ts.transpileModule). Nothing compiled, run or deployed; EU untouched. Decisions are the operator-delegated ones recorded in docs/evidence/final-decisions/DECISIONS_2026-11-13.md.

## 1. No-skip sweep part 3 (wrappers that ignore errors; JS swallows)
Searched: every Rust helper that wraps fs/serde writes (`append_*`, `save_*`, `persist*`, `write_*`), every `let _ = … fs::…` / `.ok()` after a write, and every JS `writeFileSync` / `appendFileSync` / `promises.writeFile` in `tools/` and `ui/electron`.
**Converted**
- `src/openrouter_quota.rs::persist` — tokio write that only `warn!`ed on failure → `durable_write::replace` (retried until written; newest snapshot supersedes a queued older one).
- `src/model_windows.rs` catalog live copy — same (it only `warn!`ed) → `durable_write::replace`.
- `src/zsei/storage.rs` global header flush (`let _ = mmap.flush()` after bumping the id counter) → retried until it succeeds (loud `error!`, 250 ms between attempts, storage lock held: the allocator must never hand out an id whose counter is not on disk).
- `tools/zoom-mcp`, `tools/gcal-mcp` `saveSyncMap` (`catch {}`) — the sync map is the idempotency record that stops an order creating a second task → loud stderr + a 5 s retry timer until the write lands.
- `tools/ozone-mcp/server.mjs` — the three swallowed catches (coordination note, walk index, done marker) now log to stderr (the note failure still returns `note_id:null`, never hides the result; index and marker are derived mirrors rewritten on the next feed read).
- `ui/electron/main.js` — the device private key was written with the default file mode → `mode: 0o600`.
**Verified already durable (no change):** keyword_program append_line, network `append_*` / `save_paired_peers`, model_ledger `append_line`, consciousness proposals/store, meta_loop `append_jsonl`, awaiting, amt_candidates, peer_import, graph_on_link, call_graph registry, run_spans, entry_gate, decision_review (all go through `durable_write`).
**Justified, left as is**
- `create_dir_all` before a write that reports its own error (lib.rs bootstrap copies, adapters.rs, network key file, jurisdiction.rs, review.rs, awaiting.rs, graph_on_link.rs, call_graph.rs, policy.rs): the write that follows returns or logs the real failure.
- Host-log rotation/rename/write in lib.rs (~L2035–2062): this IS the log sink; a failure to log a logging failure cannot be reported anywhere else (stdout still carries the line).
- Test cleanup (`remove_dir_all` in tests), `cli.rs` probe-file removal, `decision_review` chunk-cache removal (a cache; the next call rebuilds it).
- Tools that write a deliverable file and let the exception propagate (scorecard, keyword-measure, apply/repoint scripts: atomic temp+rename or a loud die) — not swallowed.
- `tools/bridges/*` is untracked and retired.
**Not found / not covered by grep:** helper wrappers that discard inside macros, and writes in the retired consoles.

## 2. Merge new shipped defaults (explicit operator action)
`policy::merge_shipped_defaults(preview, by)`: adds only shipped `providers` (by `endpoint_contains`), `tool_egress` (by `tool_prefix`, only when the saved policy carries an explicit list — `None` already means "shipped rows apply") and `requirements` (by `key`) that the saved policy lacks; never overwrites, reorders or removes an operator row; one versioned history row (`origin: merge_defaults`) via `save_policy`. `POST /jurisdiction/policy/merge_defaults {preview?: bool (default true), by?}` (under the protected `/jurisdiction/` prefix). UI: `MergeDefaultsCard` in the Jurisdiction panel — Preview shows the diff, then "Merge into policy". A newly added requirement is unaccepted until accepted (it holds outbound calls until then). Never automatic.

## 3. In-flight call lighting
`InstrumentedExecutor::execute` appends a START marker (`capture/call_starts.jsonl`: ts, ts_ms, pipeline_id, call_site, input_bytes + the span's trace fields) BEFORE the call; the finished row in `call_spans.jsonl` is unchanged (additive, no behaviour change, no cap, durable append, never rotated). `call_graph::events_since` and `meta_events_since` return `kind:"call_running"` rows (`running` / `interrupted`) for starts without a finished row of the same `span_id`; a start older than this process (`instrumented::boot_ms()`) is `interrupted` — it can never finish and is never shown as running. UI: `CallGraphRunEvent` / `CallGraphMetaFeedEvent` unions, `computeLit` fills `running[]` (derived upward like `runs`), the engine pulses a running node until the finished call arrives; the inspector lists "running…" / "interrupted" rows; `traversalPath` ignores running rows. Unit test: `running_rows_report_unfinished_starts…`.

## 4. Routes plane overlay (real data only)
`ui/src/graphkit/routeSignals.ts`: a route / guardrail lights ONLY from (a) the append-only jurisdiction decision log (`orchestrate_intake`/`orchestrate_full_gate` → G3; `mcp-global` → R7+G4; `pipeline-execute` → R5+G4; `pipeline-execute-review` → R5+G5; `mcp-call` → R6+G5; `p2p_serve`/`policy-share` → R32), (b) the call index of a watched walk (→ R1 and R2 together — the index cannot tell them apart, and the view says so — and G12), (c) meta loop calls (→ R3, G12). Routes/guardrails no source can ever light are listed in the inspector as "no live signal — static graph only, never a guess"; decision-log entries with no node (outbound, agreement, requirement rows) are counted, not placed. Wired in `GraphNativeWorkspace` (`useDecisionSignals` + `overlayRouteSignals`) and shown in `CallGraphInspector`.

## 5. Deep links
`ui/src/deepLinks.ts`: `#held-calls` and `#jurisdiction` → Marketplace → Jurisdiction, `#history` → History tab, `#devices` → Devices (pairing + Device keys). `openDeepLink(name)` sets the hash and navigates through the existing bus; `useHashDeepLinks()` (mounted in `ThemeArea`) follows the hash on load and on change and leaves other hashes (the engine view's) alone; Marketplace takes its sub-view via `takePendingSubView` / `onSubView`. Entry points that now open them: the status-bar `HeldCallsChip` (now a button), a new `PendingKeysChip` (device keys awaiting approval → `#devices`), and `AwaitingBadge` for human-resolved jurisdiction/outbound/requirement items (→ `#held-calls`).

## 6. ZCode handleModelCall
Decision: stays UNSUPPORTED (desktop app, no headless CLI as of 2026-09-06). `connect.js whoami` now returns `model_role: "unsupported"` with the note; header comment and docs/AGENT_INTEGRATION_ZCODE_CC.md say: when a headless ZCode appears, register it in the HOST as a `cli` model (`model_type "cli"`, endpoint `cli:zcode`, `OZONE_CLI_ZCODE_COMMAND`) rather than wiring this function.

## 7. Bridges leftovers
OpenAI Responses-API features and Google native function calling: accepted, reversible gaps, recorded in docs/evidence/bridges-incorporation/CAPABILITY_INVENTORY.md with the exact places to add them (`WireProtocol` enum + `parse` in the prompt crate, `execute_api` selection, `config::VENDOR_PRESETS` wire field, K-registry family member, real-key probe).

## 8. Decisions
docs/evidence/final-decisions/DECISIONS_2026-11-13.md lists every ruling of 2026-11-12/13 and where each is implemented.

## Check first at cargo check / UI type check
`call_graph.rs::running_rows` (borrows of `s["span_id"]`), the `finished_rows` iterate-then-consume order in `events_since`, `json!(lp)` with `Option<String>` in `meta_events_since`; `instrumented.rs` start-marker block (the `span.fields()` merge); `policy.rs::merge_shipped_defaults` (struct clones; the `Requirement` struct gained fields from the requirements fork — clones only); `storage.rs` flush loop inside the `&mut self` allocator; `CGLit` literal now needs `running` wherever a `CGLit` is constructed by hand; the widened `CallGraphMetaFeedEvent` consumers; `routeSignals.ts` hook (`useMemo` over a mutable ref), `deepLinks.ts` handlers vs `ThemeArea` mount order.
