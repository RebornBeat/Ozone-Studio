# R1 compiler-style review — jurisdiction + call gates (2026-11-13)

Scope read IN FULL against base `93ee8ec` (last compiled build): `jurisdiction/policy.rs`, `jurisdiction/requirements.rs`, `jurisdiction.rs`,
`adapters.rs`, `pipeline/mod.rs`, `pipeline/remote.rs`, `mcp.rs`, `tool_routing.rs`, `jurisdiction_search.rs`, `network/mod.rs`,
`agent_requests.rs`, `hardware_region.rs`, `assets/pipelines/general/prompt/main.rs`, `assets/jurisdiction/policy.default.json` and the shipped
`global.json` / `national/*.json` requirement schema, plus the new `usage_limits.rs`, `pipeline_creds.rs` and their call sites
(mcp.rs, adapters.rs, pipeline/mod.rs, pipeline/executor.rs). Method: types, borrows, guards across `.await`, moved values, closure kinds,
Send-ness, struct-literal completeness, match exhaustiveness, imports/paths, serde attrs, `include_str!` path; then semantics (fail closed,
no confidence, no caps, decision rows, own-terms shape check, mcp hop single judging). No build, no tests (operator).

## Defects found and fixed
| # | file:line | class | finding | fix |
|---|---|---|---|---|
| F1 | agent_requests.rs `ensure_loaded` (boot replay) and `report()` | liveness / logic | `watch::Sender::send` returns Err and does NOT store the value when no receiver exists. During boot replay the receiver is dropped at once, and a report arriving while no walk awaits had the same effect, so a resumed walk subscribed, saw `None`, and waited forever for an answer already on disk. | `send_replace` in both places (already captured in commit 95f984d). |
| F2 | policy.rs `classify_destination`, `check_outbound_to_agent`, `Egress::Endpoint` arm (3 sites) | gate bypass (security) | Provider rows matched by plain substring of the whole endpoint string: `https://evil.example/v1?u=localhost`, `http://localhost.evil.com`, `http://localhost@evil.com`, `http://127.0.0.1.evil.com` all classified `local` (first row) and bypassed agreements and the personal-data check. | New `row_matches` / `provider_region`: one-identity labels (`agent:` `cli:` `mcp:`) exact; a plain URL is matched on its HOST only (host == row or subdomain; port rows compare host:port; path rows are a host+path prefix); free-form labels keep containment. Unit test added. Behaviour change (fail closed): a partial-host row such as `openai` no longer matches; doc comment on `ProviderRule` says so. |
| F3 | policy.rs `check_outbound_to_agent` | gate bypass (security) | `agent:claude-code` row matched `agent:claude-code-evil`: any registrant whose name CONTAINS a listed one inherited `agent_own_terms`. | Exact match for `agent:` rows (part of F2). |
| F4 | policy.rs `unaccepted_requirements` | fail-open (semantic) | Instance-level requirements (jurisdiction "") held only when `enforcement` was `agreement`; an instance row saved with `action` or `block` was enforced nowhere (`outbound_effects` skips instance rows). | Every enforcement except `warn` holds at the instance level; `block` can never be accepted (`record_agreement` refuses), unknown labels strict (same as `requirements::rank`). |
| F5 | pipeline_creds.rs `owner_of` | hardening | `==` on the spawn MAC and on stored token hashes (early exit on first differing byte). | `ct_eq` constant-time compare for both. |
| F6 | network/mod.rs `sanitize_marketplace_message` (fetch_error) | doctrine | `.take(300)` truncated a peer's error reason although the module states no fixed limits. | Removed (shape check only; transport bounds the message). |

## Read and found sound (no change)
- policy.rs: task_local `scoped_passed`/`passed`, `held_backoff` (guard dropped before the `select!`), strength-N vote closure (`move ||` owns `prompt`/`model`, the async block copies `&dyn PipelineExecutor`), `check_outbound_inner` ordering (enabled → exempt/passed → egress → mcp hop → requirements → allowed region → no text → agreements → detection → approvals → action; unknown action word = hold), borrow of `action: &str` vs moved `region`/`kinds`, `JurisdictionPolicy` literal complete (22 fields), `include_str!("../../../assets/jurisdiction/policy.default.json")` resolves, `merge_shipped_defaults`, erasure + history hooks, `publish_kind_allowed_by`.
- requirements.rs: `Requirement` literals complete (8 fields); `read_declared` closure borrows end before the cache insert; `effective_requirements` get-then-insert is accepted by NLL; walk/outbound effects consistent with the module doc; shipped `global.json` / `eu.json` rows are scoped (`personal_data: true`, `actions: [outbound]`) so they do not hold every local call; all 30 national files and `extends` arrays validate against the schema (the two `elevation-queue/*.json` are not content files).
- usage_limits.rs: `check_and_count` guard/`times` borrows are flow-insensitive-safe (the hold path returns before `times` is used again), `normalise` disjoint-field `&mut` array, `Held`/`Verdict`; no limit by default; a held call is not counted.
- pipeline_creds.rs: `RngCore`/`hex`/`rand` present, `keyed_hash(&[u8;32], …)`, `then_some`, route scope.
- adapters.rs / pipeline/mod.rs / remote.rs / mcp.rs: `Some(self)` coerces to `Option<&dyn PipelineExecutor>`; `verdict.reason` moved after the borrowed backoff; `json!` borrows (no moves out of `call`); usage hold placed after the jurisdiction gate (a call held there is not counted) and not double-counted (`passed()` guard).
- prompt/main.rs: `PromptInput`/`PromptOutput`/`ModelConfig` fields match the new code, `PromptOutput: Default`, reqwest `json` feature present, spawn_blocking closure owns what it uses, the payload's `model_override_config` (which can carry a raw `api_key`) is REPLACED before it goes to the host.
- network/mod.rs: `withheld` captured mutably by an `FnOnce` filter, `read_object_file` is `pub(crate)`, `SyncPriority::Never` exists, removed `on_*_created`/`process_batch_sync` have no external callers; publish_kinds enforced on announce, on listing and on serve.

## Not fixed (observations for the operator)
1. `check_p2p_body` scans only fetched BODIES; catalog and notify MANIFESTS (name, keywords) are not scanned (they come from the operator's own methodologies/tools).
2. `/jurisdiction/outbound/check` is session-exempt by design (the spawned prompt binary has no session) but has side effects (decision rows, awaiting items). A local process can open awaiting items; it cannot clear one.
3. A model call that crosses the adapter is judged twice (adapter, then the prompt binary through the host): double decision rows; the second pass is deterministic-only (no vote), so it is never stricter than the first.
4. `usage_limits::current()` treats an unreadable config as "no limit" (documented: a limit is an operator preference, not a safety gate).
5. Provider-row matching change (F2) can hold calls that previously matched a partial-host row; the operator re-lists the full host. Saved policies are not rewritten.

## Check first at the real `cargo check` (read like a compiler, not proven)
- policy.rs: `row_matches` closures `|c: char|` with `str::find/split`; `check_outbound_inner` requirement block (`&text_fn` as `&dyn Fn() -> String`, `fx.deny.iter().map(super::requirements::tag)`); `held_backoff` (`1u64 << e.0.min(7)`, u32 shift).
- requirements.rs: `(|| -> Declared {…})()` closure with early `return`s; cache `if let … .get(&l)` temporary guard.
- usage_limits.rs: `check_and_count` — `times` (a `&mut` through the `MutexGuard`) live across the loop while `ev.held_ids` is used on the returning path; `drop(ev)` inside the loop.
- jurisdiction.rs: `held_req` block (`wr` partial moves, BTreeSet collect into `Vec<String>`), the `state.task_id.map(..).as_deref()` temporary.
- agent_requests.rs: `watch::Sender::send_replace` (tokio ≥ 1.35 ✓); the if-let/else with `s.by_id.get` then `insert` in `request_and_await`.
- pipeline_creds.rs: `spawn_mac` array copy `*blake3::hash(..).as_bytes()`.
- prompt crate (built by the pipelines script): `cli_spec` tuple type annotation, `execute_cli` `spawn_blocking` ownership, `mcp_reply_text` as fn item to `filter_map` / `and_then`.
