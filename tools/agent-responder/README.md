# agent-responder

Answers the host's `mcp:agent:<name>` **model calls** without a chat session open (built 2026-12-12 on the operator's order).

## Why it exists

An `mcp:agent:<name>` model is the tool row `agent_<name>` (registered by `ozone_agent_offer`). Pipeline 9 files a durable request on
the host and **waits with no timeout** until the agent reports (`src/agent_requests.rs`, `assets/pipelines/general/prompt/main.rs`
`execute_mcp`). The two MCP servers (`ozone-mcp`, `ozone-shared-context`) are pipes with no model, and neither client supports MCP
sampling (measured 2026-12-12: Claude Code 2.1.346 declares only `roots` and `elicitation`; ZCode builds its client with no capabilities).
So a request was answered only by an agent running a turn in a chat. This daemon is that turn, started per request.

## How it works

```
responder.mjs  --MCP (stdio)-->  tools/ozone-mcp/server.mjs  --device-key session-->  host :50051
   ozone_agent_requests          what awaits <agent>
   engine, one headless run      claude -p  |  zcode --prompt        (no tools: a bare model)
   ozone_agent_report            {"response": "<text>"}              (completed is final)
```

It talks to the host **only through the ozone-mcp server** (no internal token, no direct HTTP).

* **Answers** a request whose `input.kind` is `"model_call"` (`instruction`, `system`, `context` from pipeline 9). The engine is the
  *model*, not an agent doing work: Claude gets `--tools ""`, no MCP servers, no session file, no skills, one turn; ZCode runs in
  `--mode plan` with Bash/Edit/Write removed. The prompt goes in on stdin (claude) or an attached file (zcode), so there is no argv size limit.
* **Leaves** every other request (an agent-provider *step* asking the agent to do something) for a live session: that needs tools, file
  claims and the operator's gates. It is logged once (`left_for_a_live_session`) and stays pending.
* A failing engine is reported honestly as `{success:false, error}`; the host's chain then falls to the next model. Never an empty or invented answer.
* Logs carry ids, sizes and durations, never request or answer content.

## Use

```
node tools/agent-responder/responder.mjs --agent claude-code            # engine: claude
node tools/agent-responder/responder.mjs --agent zcode                  # engine: zcode
node tools/agent-responder/responder.mjs --agent claude-code --dry-run  # list what it would answer, answer nothing
node tools/agent-responder/responder.mjs --agent claude-code --once     # one pass, then exit
```

Start it yourself (nothing starts it automatically). One daemon per agent; the agent's provider row must exist
(`ozone_agent_offer`) and the host must have the matching model entry (`mcp:agent:<name>`) in its config.
Env: `OZONE_HOST`, `OZONE_CONTEXT_DIR`, `OZONE_MCP_LINK_ROOTS` (passed to ozone-mcp), `RESPONDER_POLL_MS` (5000),
`RESPONDER_ENGINE_TIMEOUT_MS` (1800000), `RESPONDER_ZCODE_BIN`, `RESPONDER_CLAUDE_BIN`.

## Checked (2026-12-12)

* `node --test tools/agent-responder/test/responder.test.mjs`: **7 / 7** — prompt shape, report shape, answerable rule, one pass answers the
  model call and leaves the provider step, nothing answered twice, a failing engine is reported as a failure, a hung engine is stopped,
  `--dry-run` answers nothing. Fake host (a stdio MCP script) and fake engines: no model was called.
* **Claude engine, real:** one headless run with a one-word question returned `pong` in 1.65 s.

## NOT verified

* **ZCode engine: does not work yet.** Two real attempts, both with the daemon's exact flags:
  1. the built CLI (`apps/zcode-cli/packages/cli/dist/zcode.cjs`, 0.16.9): starts, then **HTTP 401** — its own login is stale or absent;
     `zcode login zai` (a browser OAuth) is the operator's step and has not been run;
  2. the running desktop app's bundled CLI (`/tmp/.mount_ZCode*/resources/glm/zcode.cjs`, 0.18.4, found automatically while the app runs):
     fails with `SQLite migration initialization failed for ~/.zcode/cli/db/db.sqlite` — the app holds that database. It was not retried
     or worked around; ZCode's live database is not touched.
* **No live end-to-end run.** The running host predates the model entries (`claude-code`, `zcode`) and needs a restart; a walk started
  with `model: claude-code` would then arrive here as a request. Not done.
* The daemon does not restart itself and has no service unit.
