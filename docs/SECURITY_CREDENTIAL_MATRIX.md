# Credential matrix — who presents what to the host (2026-11-12; parse-only, never run)

Strict-session mode (`OZONE_REQUIRE_SESSION`, default ON; stands down only while first-run setup is incomplete) protects the route families below.
A request is accepted with EITHER credential:
- **device session** — ed25519 device-key challenge (`POST /auth/challenge` + `/auth/authenticate`) → `session_token`, presented as
  `Authorization: Bearer <hex>` (or `x-oz-session`). Used by anything acting as a paired device/agent.
- **internal token** — `<data_dir>/.internal_token` (0600, 32 random bytes hex, reused across restarts), presented as `x-oz-internal`. A
  FILE-PERMISSION boundary: a browser page cannot read it, a same-user local process can. Used by processes the host spawned or that live on the
  same machine and cannot pair (tool servers, spawned pipelines, the shared-context server).

## Protected prefixes (grpc/mod.rs `session_gate`)
`/config/set` `/mcp/tools` `/mcp/call` `/chat/` `/context/` `/ripple/` `/marketplace/` `/network/` `/task/` `/consciousness/reviews/resolve`
`/capture/ingest_image` `/capture/ingest_uidocument` `/pipelines/register` `/walk/` `/agent/` `/jurisdiction/` `/history/` and, added in the credentials
pass: `/pipelines/unregister` `/orchestration/` `/consciousness/review_pass` `/pipeline/cancel`; and, added in the security-final pass (2026-11-12): `/devices/keys` `/pipeline/execute` `/zsei/query`; mutating-only (non-GET): `/monitor/activity`.
Exempt: `/jurisdiction/outbound/check` (spawned prompt binary has no session; read-only check).
Handler-level: `/orchestrate` now REQUIRES a credential on a strict host — a valid body `session_token`, OR a valid Bearer/`x-oz-session` header, OR
`x-oz-internal` (a missing credential is refused; an invalid body token is still refused). `/pipeline/execute` and `/zsei/query` now need a HEADER credential at
the gate (device session or internal token) and still validate a body token when one is sent.

## Who uses what
| Caller | Credential | Notes |
|---|---|---|
| Electron UI main process (`ui/electron/main.js`) | device session, as body `session_token` AND `Authorization: Bearer` on every non-public call | `PUBLIC_PATHS` = /health, /auth/, /pairing/, /pair/ |
| Browser/renderer fetch (`ozoneClient.ts`) | pairing session token (`Authorization: Bearer`) | from QR pairing |
| `tools/ozone-cli` | device session (body + header via `areq`) | chat/capture/order/mcp now send the header |
| `tools/e2e`, `tools/third-party-verify` | device session (`http()` auto-adds the Bearer once a session exists; `orchestrate()` sends body token) | `/auth/*` and `/health` excluded |
| `tools/ozone-mcp` (agents) | per-agent device-key session; never the internal token | read tools + orchestrate/link/agent tools; history/held-call READ tools added |
| Spawned modality pipelines (24) → `/orchestration/node-event` | `x-oz-internal` from `OZONE_INTERNAL_TOKEN` (set by `pipeline/executor.rs`) | `.header("x-oz-internal", ...)` added at all 24 sites |
| Spawned prompt binary → `/jurisdiction/outbound/check` | none (exempt route) | host unreachable = provider request not sent |
| Tool servers (git-mcp restore, others) → host | `x-oz-internal` via `tools/shared/guard.mjs::internalHeaders()` | token lookup: `OZONE_INTERNAL_TOKEN`, `OZONE_INTERNAL_TOKEN_FILE`, `$OZONE_DATA_DIR/.internal_token`, repo `target/release/zsei_data/.internal_token`, `zsei_data/.internal_token` |
| `tools/zcode-connector` (register/unregister/activity) | device-key session (rewritten by the ZCode/CC integration review, commit b8b3b22) | was sending nothing: failed on strict hosts; my interim internal-token hunk was superseded by that rewrite |
| `tools/ozone-shared-context` | `x-oz-internal` (own reader) | unchanged |
| Browser plugin (`tools/browser-plugin`) | paired device session (`POST /pairing/start` → operator approves out of band → `GET /pairing/status` releases the token; kept in `chrome.storage.local`; popup "Pair this browser") | never auto-approved; a 401 opens a new pairing |
| Spawned modality / general pipelines → `/zsei/query`, `/pipeline/execute` | `x-oz-internal` from `OZONE_INTERNAL_TOKEN` | added at 35 header sites + the depth raw-HTTP request + file_link |
| Host-internal loops | in-process (no HTTP) | not affected |

## Device-key approval (security-final, 2026-11-12)
`POST /auth/authenticate` used to create a user and device for ANY unknown ed25519 key on first use, so a strict-session session only proved "a key signed".
Now (`src/auth/mod.rs`, durable `<keystore>/key_registry.json`; the in-memory user table is rebuilt every boot, so approval lives on disk):
- **Strict host with setup complete** (`OZONE_REQUIRE_SESSION` on and both setup flags set): an unknown key is recorded `pending` and refused with
  `PENDING_APPROVAL: …` (no session) until an operator approves it. Already-approved keys keep working across restarts. A revoked key gets `KEY_REVOKED` and its live sessions end.
- **First run / non-strict host:** an unknown key is enrolled `approved` (the first key ever seen is an operator key).
- **Upgrade from the auto-enrol build:** a strict host whose registry has NO approved key lets the FIRST key in as the operator (trust-on-first-use, logged as a warning) so the
  operator is never locked out; every later unknown key is pending. Pre-seed operator keys with `OZONE_APPROVED_KEYS=<pubhex>,<pubhex>` (no UI needed).
- **Who approves:** `GET /devices/keys`, `POST /devices/keys/decide {key, approve, name?, operator?}` accept the host's internal token or a session of an approved
  `operator` key only (an approved agent key is not an operator; pairing sessions are not operators). UI: Pairing → Device keys. CLI: `ozone devices [keys] | approve <prefix> [--operator] | revoke <prefix>`.
- Unreadable registry = the host refuses to start (never "no keys known"); a registry write failure refuses the authentication.
- Clients explain themselves: ozone-cli, ozone-mcp, zcode-connector and e2e/third-party scripts print the pending-approval message with the key prefix.
- Per-agent keys (ozone-mcp `--init-key`) are separate host users and therefore start pending; the operator approves them once. The shared operator key stays enrolled.

## Open
- `/orchestrate/status`, `/order/*`, `/callgraph/*`, `/capability/gaps`, `/methodology/refinement`, `/config/get`, `/quota`, `/model-ledger-summary` stay outside the
  protected list (read paths). The EU host binds 127.0.0.1 and CORS is a predicate, so exposure = same-machine processes. Extend only with a caller trace.
- Key approval never ran; the Electron main process shows its own generic auth error for `PENDING_APPROVAL` (the first operator key is TOFU on an empty registry).
- `tools/walk-scorecard` makes no HTTP calls (reads files).


## Final sweep (2026-11-13)
**Per-pipeline scoped credentials** (`src/pipeline_creds.rs`). A remote / self-registered pipeline gets ONE credential at first `/pipelines/register` (session or internal token required there): `ozp_<64 hex>` returned ONCE (`credential` in the response; stored by the registrant 0600 — engine-bridge `~/.ozone-pipelines/`, zcode-connector `~/.ozone-cli/agents/<name>/`, browser plugin `chrome.storage.local`, `ozone_serve.rs` `$OZONE_PIPELINE_CRED_DIR|~/.ozone-pipelines/`); the host stores only its blake3 hash (`pipeline_credentials.json`, durable; an unreadable file fails closed). A heartbeat never rotates it (`credential_exists: true`); a lost credential = unregister (revokes) + register. Presented as `x-oz-pipeline`; accepted ONLY on `/pipelines/register` (own id only), `/orchestration/`, `/zsei/query`, `/pipeline/execute`. Host-spawned CUSTOM (non built-in) pipelines receive `OZONE_PIPELINE_TOKEN` (`ozs_<id>_<mac>`, derived from the internal token, same routes) instead of `OZONE_INTERNAL_TOKEN`; built-in pipelines keep the internal token. Tool-created tools (`tool_creation.rs`) are stdio MCP rows the host never spawns and never pipelines: they receive no credential. `GET /pipelines/credentials` lists holders (never a token or hash).
**Usage limits** (`/usage/limits`, protected prefix `/usage/`): operator setting; none by default.
**Key approval, final**: unknown key on a strict host = PENDING; first key on a strict host with an empty registry = trust-on-first-use (UI banner "Check this key is yours" until the operator re-approves it as operator: "This is my key"); `OZONE_APPROVED_KEYS` (comma-separated public-key hex) pre-seeds operator keys before first boot and removes the TOFU case; the LAST approved operator key cannot be revoked or demoted (approve another operator key first); revoking a key ends its live sessions; an unreadable `key_registry.json` refuses to start with an actionable message.
