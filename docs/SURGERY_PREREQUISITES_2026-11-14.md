# Surgery prerequisites — credentials, claims, gates, decisions (2026-11-14, cc) — PREPARATION ONLY, nothing built/run

Companion to `LIVE_SURGERY_TEST_PLAN_2026-11-14.md`. Capture of everything the surgery protocol needs BEFORE the first wave. Credential VALUES are never written anywhere in this repo; this lists names, holders, scopes and how each is obtained.

## 1. Operator rulings captured this turn (authoritative for the plan)
0. **DIRECTION RULE (operator 2026-11-14, clarified after an overreach):** meta may call non-meta; non-meta may NOT call into meta/consciousness. The consciousness hooks in `task_manager` and the consciousness layer in `context_aggregation` are the meta integration and are KEPT (a removal done earlier this day was reverted; nothing was lost — the removed text is archived in the session scratchpad and git HEAD). Do not delete or re-scope consciousness code on a reading of this rule without the operator's say; ask first. Edits #520/#521 are WITHDRAWN.
1. **Meta-only consciousness.** Nothing that is not meta may call consciousness. Consciousness-category pipelines (ids 39–54) are internal meta: reachable only from host-internal meta/core code paths (the stage-8 gate, the meta loops, jurisdiction reviews via the in-process executor), never through an external contract. See §4 for the current enforcement and the doors still open (edits #513–516).
2. **Consciousness pipelines ARE in scope** where needed (resolves #502: they may be edited under the surgery protocol; the meta-only rule above still applies to every test of them — consciousness tests run as meta, not through external routes).
3. **Host does not restart; pipelines may.** The surgery protocol therefore swaps rebuilt pipelines in place (stop → rebuild crate → spawn/re-register) and does NOT restart `ozone-studio` between waves. Consequence: host-crate edits (`src/**`) cannot be proven by a pipeline swap alone — see §5 for what that means for Wave A (host-side security edits) and the "no restart" promise.
4. Build and surgery protocol are GO in principle ("yes build and we do the surgery protocol"); THIS turn is edits-only: **no build, no tests**. Each wave still needs the operator's go at its own apply step (outward-facing actions stay confirmed).

## 2. Credential and identity inventory (names only)
| credential | holder / source | scope | used for | note |
|---|---|---|---|---|
| Device session token (`ozone_session_token`) | paired device (UI/Electron), issued at pairing | human operator session | operator-only routes: `/history/*` (restore), `/config/set`, `/jurisdiction/*`, `/devices/keys/decide`, `/usage/*` | agents must not hold it; operator-approved actions only |
| Device key (TOFU) | `src/auth` `key_registry.json`; first use = PENDING_APPROVAL | one device | pairing CC/ZCode as devices; first-key check is an operator action | pending until the operator approves |
| Internal token (`OZONE_INTERNAL_TOKEN`, header `x-oz-internal`) | host env; read by spawned pipelines and `tools/shared/guard.mjs` tools | host-internal | pipeline registration (first time), tool servers calling the host | broad; never given to a custom/remote pipeline |
| Per-pipeline scoped credential (`ozp_…`, header `x-oz-pipeline`) | issued once at `/pipelines/register`, stored hashed in `pipeline_credentials.json`; pipeline keeps its copy under `OZONE_PIPELINE_CRED_DIR` (default `$HOME/.ozone-pipelines`) | ONE pipeline id; `ALLOWED_ROUTES`: `/pipelines/register`, `/orchestration/`, `/zsei/query`, `/pipeline/execute` | modality/tool pipelines | revoked by `/pipelines/unregister`; fails closed if the registry is unreadable |
| `OZONE_PIPELINE_TOKEN` | custom spawned pipelines | that pipeline | registration without the broad internal token | |
| Agent identity (`OZONE_AGENT_NAME=claude-code`) via `ozone-mcp` / `ozone-shared-context` | `.mcp.json` | agent terms: only global (UN-level) jurisdiction applies | `ozone_orchestrate`, `ozone_agent_*`, `ozone_walk_*`, claims/notes | agent identity is a claim, not a proof until D-86 (identity binding) lands |
| `OZONE_MCP_LINK_ROOTS` | `.mcp.json` | filesystem roots `ozone_link` may reference | linking repo files into a walk | currently the repo root only |
| OpenRouter API key | `config.toml` `[…]` on each host (local files chmod 600 done; EU is 644) | provider | the real model calls | NEVER printed; EU `chmod 600` is an operator action, local first |
| EU ssh (`root@161.97.114.105`) | operator | EU host | read-only diff before any sync; writes only with explicit go | local first, then EU; diff EU vs local before deploy |
| NEW — `Finding` writer credential | to be issued (edit #517) | a pipeline-scoped credential allowed to write only `Finding` / evidence containers via `/zsei/write` | recording findings + evidence on the graphs | does not exist yet; without it Findings stay in markdown (test T-G1) |
| NEW — surgery apply authority | operator | per wave | approving a history apply (`/history` restore/apply) | one explicit operator go per wave; recorded in the wave ledger |

Credential hygiene edits that the plan depends on (all in the edit tables): #509 pipeline `/execute` auth, #511 credential file 0600-at-creation, #60/#61 config.toml atomic + 0600, #67 auth hygiene, #77 pipeline credential scope (DeleteContainer/Rollback must not be allowed on `/zsei/query`), #86 identity binding, #93–#95 /ws, CORS, MCP guard.

## 3. File-claim protocol for the surgery
- `context_summary` first; `file_claim` every file in the wave; `file_release` after the wave's rows are green; `note_add` handoff.
- Stale claims found today (all mine, holder not live, 36–46 h old, from the R2/R3/R4 compile reviews): src/history/{mod,diff}.rs, src/zsei/{mod,storage}.rs, src/file_beacon.rs, src/orchestrator/{graphs,stages,mod,call_graph,instrumented}.rs, src/orchestration_events.rs, src/grpc/mod.rs, src/auth/mod.rs, src/config/mod.rs, src/lib.rs, src/pipeline_creds.rs, ui files, tools/{browser-plugin,zcode-connector,engine-bridge}. They are stale (not blocking). First action of the surgery: release them so no ghost claim blocks a later agent.
- ZCode is not live now; Parallel agents may appear — a refusal means another live agent holds it: coordinate, never overwrite.

## 4. Meta-only consciousness — current enforcement and open doors (verified by reading)
Enforced today: (a) `/pipeline/execute` (grpc/mod.rs ~1483) refuses `category_of(id) == "consciousness"` for every external caller; (b) a blueprint step naming a consciousness-category pipeline is rewritten to pipeline 9 with a `SECURITY` warning (stages.rs ~1972, "core/meta-only operations" — a loud substitution, not a refusal; decide whether it should instead pause/refuse under the no-skip doctrine); (c) `/consciousness/reviews/resolve` and `/consciousness/review_pass` are session/internal-token protected.
Open doors found while capturing this (NOT yet fixed — edits #513–#516 below):
- `/consciousness/state`, `/consciousness/reviews/pending`, `/consciousness/responses` are not in the PROTECTED list: any local process can read consciousness state (non-meta read).
- `/zsei/query` with a per-pipeline credential can address `/Consciousness/*` containers (consciousness spheres) — the scoped credential is not path-restricted.
- `/mcp/call` / the MCP tool surface: no check that a tool call cannot reach consciousness stores (and agents like CC/ZCode must be refused outright; they are non-meta by definition).
- The pipelines' own local `/execute` servers (FP-6, #509) can be called directly, bypassing the host's consciousness gate entirely.
Rule for implementation: consciousness access is by CALLER ROLE = meta/core only (host-internal in-process executor or a meta-loop credential), not by route list — so new routes cannot reopen it.

## 5. What "host never restarts, pipelines may" means for the wave design
- Pipeline edits (assets/pipelines/**, tools/** servers): rebuild + swap in place; proof per wave without a host restart. Waves are ordered so the pipeline-layer fixes (#504 snapshot, #506 task_manager, #509–#512 shared/ozone_serve, #316 code graph writes, #313 math proof, FP-1..4) land first and are proven live.
- Host edits (`src/**`: #93–#95, #57, #59, #86, #108, #110, #114, …): a Rust host change takes effect only in a new host binary. Without a restart these are written, compiled (`cargo check`/build) and unit-tested, but do not go LIVE until the operator decides the activation moment (a restart, or a graceful re-exec if one exists). This plan does not promise live host hot-swap. Open question for the operator: acceptable activation point for host-binary waves (batch them for a single activation, or drop the no-restart rule for those).
- Kill -9/resume (#69 checkpoint gaps) still must be tested before relying on resume across any activation.

## 6. Pre-surgery capture checklist (all must be true before wave 1; none verified yet)
- [ ] stale claims released; no live claim on wave files
- [ ] backup branch `backup-2026-11-11-pre-build` exists (local only) and `/history/status` baseline captured
- [ ] local host at current build (old-binary DR box is brought up first); EU diff taken (read-only)
- [ ] paired-device session for the operator; CC device key approved (TOFU) by the operator; `ozone_whoami` shows the bound identity
- [ ] `Finding` writer credential issued OR T-G1 recorded as "markdown-only"
- [ ] per-wave RED rows identified in `TEST_ROWS_PER_EDIT.md` (§ plan §5.2)
- [ ] operator go for wave 1

## 7. Edits added by this capture (numbered from #513; NOT made unless marked)
| # | edit | where | pri |
|---|---|---|---|
| 513 | Protect ALL `/consciousness/*` routes (reads included) — meta/core callers only; UI reads go through a meta-served view | grpc/mod.rs PROTECTED + route table | P1 |
| 514 | `/zsei/query` and `/zsei/write` refuse `/Consciousness/*` paths and Consciousness container types for per-pipeline credentials and for any non-meta caller | grpc/mod.rs zsei routes, pipeline_creds.rs | P1 |
| 515 | `/mcp/call` and MCP-tool dispatch refuse targets that resolve to consciousness stores/pipelines; agent identities (claude-code, zcode, *) are non-meta by definition | mcp.rs, grpc/mod.rs mcp route | P1 |
| 516 | Caller-role field in the executor path (meta/core vs external) so consciousness access is decided by role, not by a route list; pipeline 39 un-wrapped refuses (with #501) | orchestrator executor, decision_review.rs | P1 |
| 517 | Issue + document a `Finding`/evidence writer credential (scoped to Finding containers) | pipeline_creds.rs, registry row v2 (#84) | P2 |
| 518 | Pipeline hot-swap procedure (stop → rebuild → spawn → re-register, credential retained) as a tested operator/CLI action | ozone-cli / executor | P2 |
| 519 | Release the stale R2/R3/R4 claims (administrative) | shared-context | P3 |

| 520 | (WITHDRAWN) remove task_manager consciousness hooks | task_manager/main.rs | — |
| 521 | (WITHDRAWN) context_aggregation no longer reads consciousness | context_aggregation/main.rs | — |

## 8. Operator design captured 2026-11-15 (not yet built)
- **The surgery protocol is a METHODOLOGY for meta**, and it must be followed and captured: drafted as methodology #58 "Meta Self-Surgery: Edit a Clone, Claim, Prove, Capture, Keep a Way Back" (docs/evidence/methodology-final/drafts/58_*.json; 11 rules; docs only — nothing applied to any store, local or EU; applying stays operator-gated like the other 57 drafts). It is the code-side twin of draft 39 (live DATA changes).
- **Meta Ozone-Studio workspace (meta-only):** the app auto-creates its own Ozone-Studio workspace at boot (idempotent, marked meta-owned) in which meta works on a clone/copy of its source through the native history store; a user may create their own Ozone-Studio workspace separately. Operator decision pending: what a user may do with the meta workspace (default proposed: read-only visibility, writes only via meta through the gates). Edit rows #525 (auto-create + marker + scoping + UI filter), #526 (meta edits land on the clone via history store, promoted only after the wave's rows pass), #527 (clone/copy mechanism: git worktree or directory copy under the data dir — decision needed).
- **Confetti is an internal meta log:** `model_calls/confetti_catch.jsonl` is fed to the meta loop like methodology gaps/reviews (ripple event + shared-context mirror); meta acts on it (edit #528; supersedes the open question about a separate review queue; #523b becomes "meta review outcome marks the item resolved/pending").

## 9. Decisions made 2026-11-15 and what is where
- **Instance:** the surgery runs on the LOCAL host, which is the DR instance, on the REAL local store with a pre-surgery backup (~/ozone-backups/pre-surgery-2026-11-15: zsei_data 782 files, data, config.toml 0600, git head; code backup = local branch backup-2026-11-11-pre-build). EU stays untouched until local is verified (read-only diff first). Open: P2P/mDNS stay ON (operator's config) unless told otherwise.
- **MCP as the model:** the subscription class (own switch, default ON, not paid, selectable only). The agent (claude-code) is IN the walk as an agent-provider/MCP model and sees every feed through ozone-mcp (walk feed, call graph, held calls, work order, gaps, refinement); no extra watcher tool (a redundant one was removed).
- **Methodologies:** all 58 final drafts are to be APPLIED (none left as drafts): rehearsal on a copy → real local store with before-copies → duplicate merges/removals (one at a time, before-copies, never a bare delete) → EU only after local, read-only diff first. Tooling: tools/methodology-from-prompts/apply.mjs (fail-closed crate check now satisfied), container-coherence tools.
- **Doctrines in force:** consciousness direction rule (meta→non-meta only), confetti never dropped, no skip, local first then EU, never DeleteContainer/Rollback/erasure on a real store without explicit go, report at the level done.
