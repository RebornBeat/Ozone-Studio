# R1 compiler-style review — jurisdiction + call gates — report (2026-11-13)

Commit 48266fb (parse-only; no build, no tests). Scope read in full against 93ee8ec (build8, last compiled state), incl. requirements.rs, usage_limits.rs, pipeline_creds.rs. Findings: R1_FINDINGS.md. Written by the parent from the fork's output. No definite compile error found by reading; the "check first" spots below could not be proven without a compiler.

## Defects fixed (6)
- Gate bypass (2): provider rows matched by SUBSTRING of the whole endpoint, so `https://evil.example/v1?u=localhost`, `http://localhost.evil.com`, `http://localhost@evil.com`, `http://127.0.0.1.evil.com` classified as `local` and skipped agreements and the personal-data check. Rows now match the URL's host (or a subdomain of it); labels `agent:`, `cli:`, `mcp:` match exactly (so `agent:claude-code-evil` no longer inherits `agent_own_terms`); unit test added (policy.rs, three sites).
- Fail-open (1): an instance requirement saved with enforcement `action` or `block` was enforced nowhere (only `agreement` held). Now every enforcement except `warn` holds; a `block` can never be accepted.
- Liveness (1): `watch::Sender::send` stores nothing without a receiver → a resumed walk waited forever for an answer already on disk; now `send_replace` (already captured in 95f984d).
- Hardening (1): `pipeline_creds.rs` compared token hashes with `==`; now constant-time.
- Doctrine (1): `network/mod.rs` still truncated a peer's `fetch_error` reason to 300 chars (no-caps); removed.
BEHAVIOUR CHANGE: a partial-host provider row such as `openai` no longer matches `api.openai.com`; such a call takes the unlisted-endpoint region and is HELD (fail closed) until the operator lists the full host. Saved policies are not rewritten.
Read and sound: the rest listed in R1_FINDINGS.md; notably the shipped `global.json`/`eu.json` requirements are scoped to personal data on outbound calls, so they do not hold every local call.

## Observations, not fixed (decisions)
- `check_p2p_body` scans fetched bodies, not catalog/notify manifests (manifests are name+hash by doctrine; leave).
- `/jurisdiction/outbound/check` is session-exempt yet writes decision rows and opens awaiting items → follow-up: rate-bound by loopback + internal-token optional; leave, noted for the real run.
- A model call that crosses the adapter is judged twice; the second pass is deterministic-only (accepted).
- `usage_limits::current()` treats an unreadable config as "no limit" — contradicts fail-closed for an operator-established limit → FOLLOW-UP: make an unreadable existing `usage_limits.json` hold with an actionable message (queued for the finalizer pass).

## Check first at the real cargo check
`|c: char|` closures in `row_matches` (`str::find`/`str::split`); `check_outbound_inner` requirements block (`&text_fn` as `&dyn Fn() -> String`); `held_backoff` `1u64 << e.0.min(7)`; `requirements.rs` `read_declared` closure with early returns; `usage_limits.rs::check_and_count` (`times` borrowed through the guard across the loop while `ev` is used on the return path); `jurisdiction.rs` `held_req` partial moves; prompt crate (built via the pipelines script): `cli_spec` tuple annotation, `execute_cli` `spawn_blocking` ownership, `mcp_reply_text` as fn item in `filter_map`/`and_then`.
