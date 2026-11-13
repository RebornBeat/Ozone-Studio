# Per-jurisdiction requirements, opt-in usage limits, per-pipeline credentials, key approval — report (2026-11-13)

Commit d09a578 (parse-only: rustfmt, node --check, ts.transpileModule; nothing built or run; EU untouched; the fork held no real shared-context claims). Written by the parent from the fork's output. Checklist lines L340–L343 (in CHECKLIST.md); BUILD_AND_TEST_PLAN §19.

## 1. Per-jurisdiction requirements (NOT captured before: `Requirement` was instance-wide)
- Content files may declare `requirements[]` {enforcement: agreement|action|block|warn, applies: outbound / personal data / destination regions / entry points} plus an `extends` list (`src/orchestrator/jurisdiction/requirements.rs`).
- Effective set = instance policy requirements ∪ requirements of every applicable jurisdiction, de-duplicated by key, strictest enforcement wins. Applicable = `global` always (including agents on their own terms) + the instance region, its national prefix and whatever those extend; at walk entry also the scopes of the rules the gate loaded.
- Enforcement: an unaccepted `agreement` or `action` HOLDS the outbound call (or the walk when `applies.actions` lists `walk`); the hold runs before the allowed-region shortcut so it covers in-region calls too; creates an awaiting item; never allowed, never skipped. `block` denies (acceptance cannot lift it). `warn` logged once per jurisdiction+key+version and shown as a warning.
- Fail-closed: an unreadable requirements file yields a synthetic `<label>:requirements_unreadable` agreement that holds until fixed.
- Shipped examples (engineering acknowledgements, not legal advice): EU DPIA = `action` (personal data), EU records of processing = `warn`, GLOBAL privacy notice = `warn`. All 27 EU member-state files `extends: ["eu"]`. Process-wide region cell set at boot and on config change. Decision rows name `<jurisdiction>:<key>`. Jurisdiction panel groups requirements by jurisdiction (accept, mark done, blocked, notice).
- Not done: SOURCE_REGISTRY not regenerated (new requirement entries absent from it).

## 2. Opt-in usage limits (none by default)
`usage_limits.json` does not exist until saved: nothing counted, zero overhead. Separate keys for MCP tools, prefixes, `agent:<name>`, `server:<endpoint>`, and for non-MCP models, endpoint hosts, providers such as `cli:codex`; per hour and/or per day, rolling. When reached: the call is HELD with an `AWAITING_OPERATOR` message showing the reset time + a `usage_limit` awaiting item — never failed open, dropped, or moved to another provider; held calls are not counted; changing a limit wakes every held call. Applies to MCP calls and to model calls after the jurisdiction check (an MCP model counts on the MCP side); background actors are not throttled unless a limit names them. `GET/POST /usage/limits` + Settings → Advanced panel.

## 3. Per-pipeline scoped credentials
`/pipelines/register` issues one `ozp_…` credential per pipeline id, returned once; only its hash is stored (durable; an unreadable registry fails closed); a heartbeat never rotates it; unregister revokes. Accepted as `x-oz-pipeline` only on `/pipelines/register` for its own id, `/orchestration/`, `/zsei/query`, `/pipeline/execute`. Host-spawned custom pipelines get a derived `OZONE_PIPELINE_TOKEN` instead of the broad internal token; built-ins keep the internal token. Clients updated: engine bridge, zcode connector, browser plugin (heartbeats no longer need a session), shared `ozone_serve.rs`. Tool creation: created tools are stdio MCP rows the host never spawns → no credential.

## 4. Key approval finalized
The last approved operator key cannot be revoked or demoted; a trust-on-first-use key shows a "Check this key is yours" banner until re-approved ("This is my key" button); `OZONE_APPROVED_KEYS` runbook and the refusal on an unreadable key registry documented in SECURITY_CREDENTIAL_MATRIX.md.

## Check first at cargo check
`requirements.rs`: closure returning `Declared` in `read_declared`, `text_fn: &dyn Fn() -> String`; `policy.rs`: moved `region` on return paths, `text_fn` called twice; `jurisdiction.rs`: `held_req` block; `usage_limits.rs`: guard field borrows in `check_and_count`; `pipeline_creds.rs`: `blake3::keyed_hash` key type; `grpc/mod.rs`: extractor order in `register_remote_pipeline`; `executor.rs`: new `invoke_pipeline` argument; `ozone_serve.rs`: `read_to_end`.
Never exercised: requirement hold-accept cycle, limit hold + reset, credential issue/heartbeat/revoke, first-key banner. Probes `j8-requirements.mjs`, `12-usage-and-pipeline-creds.mjs` are syntax-checked only. The R1–R4 reviewers must re-review these hunks.
