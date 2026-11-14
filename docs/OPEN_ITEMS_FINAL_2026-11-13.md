# Open items — final ledger (2026-11-13)

Operator: "capture all open items left from all runs; no open item should be left; decisions are yours." The weekly Claude usage limit was reached on 2026-11-13 (resets 2026-11-15 19:00 America/Santo_Domingo) and stopped every fork mid-work. Their partial edits are saved in the tree/commits; nothing is lost. Everything below is PARSE-ONLY (rustfmt / node --check / ts.transpileModule); nothing compiled, run or deployed; EU untouched except the earlier approved duplicate deletes; nothing pushed (backup branch `backup-2026-11-11-pre-build` local).

## 1. Interrupted forks — resume with SendMessage after the limit resets (their work so far is saved)
| Agent id | Work | State when stopped |
|---|---|---|
| ab3911dbaa8d1a67e | Engine visual: Meta pane (MetaPortion, 30% width, SHARES the window with the engine) icon → opens engine with call-graph layer on the run(s) from the Meta prompt; per-transcript-entry icon opens that run; I-Loop icon → loops plane filtered to i_loop; shared selection between Meta pane and engine | base engine work committed (453894c); Meta-icon work not landed |
| af489d2e91cd0643d | R1 compiler-style review: jurisdiction + call gates (+ re-review of new feature hunks) | no findings file committed yet |
| a9394ac551fac4e4b | R2 review: history/graph/storage/walk + `trace_id` stamp on node events | partial fixes in tree (history by_path reset after erasure; storage mem-floor cache) |
| ac5a194de757e7b9e | R3 review: grpc/auth/lib/config/supervisor/pipeline mains (+ re-review of new hunks) | partial |
| abe283f983807ee7f | R4 review: UI type-check-by-reading + JS tools + `typecheck` script | partial |
| aebf7de300a17fe02 | Per-jurisdiction requirements (NOT captured before: `Requirement` was instance-wide), opt-in usage limits (MCP vs non-MCP, default none, held when reached), per-pipeline scoped credentials for remote/self-registered/tool-created pipelines, key-approval finalization (TOFU banner etc.) | not landed |
| afc7a5f727a1e0715 | Sweep 2: helper-wrapper swallowed writes + JS writeFileSync sweep; explicit "merge new shipped defaults" for saved policies; in-flight call 'started' rows; routes-plane overlay; deep links (#held-calls, #history, #devices, #jurisdiction); ZCode handleModelCall decision; bridges leftovers; DECISIONS_2026-11-13.md; checklist L360+ | not landed |
Resume order: R-forks can run together; run ab3911dbaa8d1a67e and aebf7de300a17fe02 first (feature), then R1–R4 (they must re-review the feature hunks), then afc7a5f727a1e0715.

## 2. Rulings in force (all implemented or assigned above)
- Agents (claude-code, zcode) carry their own terms; only GLOBAL (UN-level) jurisdiction rules apply; shape check still logged. [implemented b0b6589]
- Against automatic quota gating (confirmed). Operator-established limits ARE allowed for MCP vs non-MCP, default none established; when reached the call is held (pause/await), never dropped. [assigned: aebf7de300a17fe02]
- Per-jurisdiction requirements: a jurisdiction may require an agreement/acknowledgement, a block, an action or a warning; effective set = instance ∪ applicable jurisdictions, strictest wins, acceptance per (key, version). [assigned: aebf7de300a17fe02]
- MCP as a model: model-chain provider [implemented b0b6589]. Key approval + TOFU [implemented; finalization assigned]. History store, bridges break-off, engine visual [implemented; see reports].
- Meta = the META section (MetaPortion); it shares the window with the engine; icon opens engine on its call graphs. [assigned: ab3911dbaa8d1a67e]

## 3. Decisions made now (final)
- G1 in-region vote model: no default model; shapes-only + await_operator; the operator names a model in policy `vote_model`/`vote_model_region`. Final.
- G8 retention: no automatic rotation (logs/history never rotate); `older_than_days` is an operator-triggered erasure-plan filter. Final (implemented 54ca3af).
- Sensor raw-input modalities: DEFERRED by the operator; captured in the plan; no work.
- ZCode handleModelCall(): stays unsupported (desktop app, no headless CLI); MCP/agent provider is the route. Final.
- Retired bridges consoles' OpenAI Responses-API features and Google native function calling: accepted gap (adapter wire protocols are the supported surface); the place to add them is config::VENDOR_PRESETS + the prompt crate.
- `/pipeline/execute` etc. credentials, key approval: implemented; first key to authenticate on an upgraded strict host becomes operator (TOFU) — verify it is yours or pre-seed OZONE_APPROVED_KEYS.

## 4. Gated on the operator (cannot be done under "no build, no test, local first")
1. Unlock the build gate: cargo check → build → lib tests → pipelines → UI type check (`typecheck` script from R4) — expect compile fixes; the "check first" lists are in every docs/evidence/*/REPORT.md and BUILD_AND_TEST_PLAN §3.0/§16–§18.
2. Deploy (local first; diff EU vs local; sync EU). First boot holds third-country outbound calls until agreements are accepted; first-key TOFU; add `agent:*` rows are shipped (own terms).
3. One real walk; third-party + MCP + jurisdiction + creds + engine suites (tools/third-party-verify, `run-all.sh`).
4. EU apply phase in order: methodology-final (docs/evidence/methodology-final/APPLY_ORDER via FINAL_INDEX; apply.mjs creates-then-updates, ledger) → rule fixes (needs crate ≥ 88d700a deployed) → container-coherence runbook (before-copies, verify, six merges, repoint, delete the seven drafts, not 40084) → hand-validate the 248 keywords (PENDING) → tag backfills → strict-search flip.
5. `git rm --cached tools/bridges` done; push only after 1–3 and operator go.
6. Marketplace two-host test; GPU performance of the engine view with nothing trimmed.

## 5. Update 2026-11-13 (later): all forks finished or closed out; nothing is waiting on a fork
- Landed since §1: engine Meta-pane icons + loops plane (a2cfef2, REPORT_META.md); sweep 2 (8e33c94, REPORT_SWEEP2.md); per-jurisdiction requirements, opt-in usage limits, per-pipeline credentials, key approval finalization (d09a578, REPORT_REQUIREMENTS.md); R1 review (48266fb, R1_REPORT.md); R2 findings (R2_FINDINGS.md); R3/R4 mechanical passes done by the parent (compile-review/R2_R3_R4_STATUS.md).
- Done by the parent without forks: `applies.destinations` (per-jurisdiction requirements can target tools/MCPs/agents/providers — where the 2026-11-04 design's `jurisdiction_tags[]`/`requires{}` on tool and offer manifests had never been implemented), usage limits keep last-known-good when the file is damaged, `ozone_callgraph_meta` MCP tool, `typecheck` npm script.
- Remaining and decided: the deep halves of R3/R4 (axum extractor ordering/Send-ness, auth borrows, pipeline token insertions; real tsc type check) need the compiler: they are the first items of the real gate (cargo check, `npm run typecheck`). Marketplace offer manifests still carry no `jurisdiction_tags` — decision: the enforced path is the jurisdiction-declared `applies.destinations`; manifest tags stay a doc-level idea unless the operator wants offers classified by jurisdiction in the marketplace UI.
- Still gated on the operator: build gate, deploy, one real walk + suites, EU apply phase (methodology-final, container-coherence runbook, 248 keywords), marketplace two-host test, push.
