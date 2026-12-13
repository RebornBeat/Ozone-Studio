# agent-responder

Answers the host's `mcp:agent:<name>` **model calls** without a chat session open.

## Why it exists

An `mcp:agent:<name>` model is the tool row `agent_<name>` (registered by `ozone_agent_offer`). Pipeline 9 files a durable request on the
host and **waits with no timeout** until the agent reports (`src/agent_requests.rs`, `assets/pipelines/general/prompt/main.rs`
`execute_mcp`). The two MCP servers (`ozone-mcp`, `ozone-shared-context`) are pipes with no model, and neither client supports MCP
sampling (measured 2026-12-12: Claude Code 2.1.346 declares only `roots` and `elicitation`; ZCode builds its client with no capabilities).
So a request was answered only by an agent running a turn in a chat. This daemon is that turn, started per request.

```
responder.mjs  --MCP (stdio)-->  tools/ozone-mcp/server.mjs  --device-key session-->  host :50051
   ozone_agent_requests          what awaits <agent>
   engine, one headless run      claude -p  |  zcode --prompt        (no tools: a bare model)
   ozone_agent_report            {"response": "<text>"}              (completed is final)
```

It talks to the host **only through the ozone-mcp server** (no internal token, no direct HTTP).

* **Answers** requests whose `input.kind` is `"model_call"`. The engine is the *model*, not an agent doing work: Claude gets `--tools ""`,
  no MCP servers, no session file, one turn; ZCode runs in `--mode plan` with Bash/Edit/Write removed.
* **Leaves** every other request (a provider *step* asking an agent to do something) for a live session (tools, claims, the operator's gates).
* A failing or hung engine is reported as `{success:false, error}`; the host's chain then falls to the next model. Never an invented answer.
* Logs carry ids, sizes and durations, never request or answer content.

## Set up (any user, any machine)

Run the checker first. It reads, never changes, and tells you what is done and what only **you** can do:

```
node tools/agent-responder/responder.mjs --setup --agent claude-code     # or: --agent zcode
```

Each line is `PASS`, `FAIL` (something to fix), `TODO` (a step to do) or **`YOU`** (a step only the account owner can do: signing in to an
account, unlocking a keyring). The tool never does a `YOU` step for you and never drives a sign-in page. In order:

1. **An engine.** Claude Code installed (`claude`) or ZCode (desktop app or the `zcode` CLI). Found automatically; override with
   `RESPONDER_CLAUDE_BIN` / `RESPONDER_ZCODE_CMD` (a JSON argv prefix). `--doctor` shows what was found.
2. **Sign in to the engine, once.**
   * **Claude:** the Claude Code login you already have is used.
   * **ZCode (YOU):** `node tools/agent-responder/responder.mjs --agent zcode --login` prints and opens ZCode's own authorization link and waits
     up to 5 minutes while **you** sign in as the account that owns the plan; it then saves the sign-in and runs a check. Use `--no-open`
     to only print the link (to open on another machine). Add `--secret-file` on a machine with no unlocked system keyring (see Security).
3. **Pick the ZCode model** in ZCode's own picker format `providerId/modelId[$reasoningLevel]`, e.g.
   `account:zai-individual-coding-plan/GLM-5.4$max`, with `RESPONDER_ZCODE_MODEL` or `--zcode-model`. Compare candidates before choosing:
   `--agent zcode --probe 'sel1,sel2,sel3'` asks each one a one-word question and prints answer, time or error.
4. **Register the agent on the host:** `--setup --agent <name> --apply` (calls `ozone_agent_offer`).
5. **Add the model to the host's config** (the file the host was *started from*; `--setup` prints the exact `[[models.available_models]]` entry)
   and restart the host, or add it in Settings → Models. Only then can a walk (`model: <name>`) or a chain entry reach the agent.
6. **Start the responder** (nothing starts it for you):

```
node tools/agent-responder/responder.mjs --agent claude-code            # engine: claude
node tools/agent-responder/responder.mjs --agent zcode                  # engine: zcode
   --dry-run   list what it would answer, answer nothing        --once   one pass, then exit
```

Keep it running with your service manager. `service/ozone-agent-responder@.service` is a systemd **user** unit template (instance = agent
name); on macOS use a launchd agent and on Windows a Task Scheduler task that runs the same command at logon.

Env: `OZONE_HOST`, `OZONE_CONTEXT_DIR`, `OZONE_MCP_LINK_ROOTS` (passed to ozone-mcp), `RESPONDER_POLL_MS` (5000),
`RESPONDER_ENGINE_TIMEOUT_MS` (1800000), `RESPONDER_CONCURRENCY` (1; 1 to 8 answers at once, each a headless process, mind the memory), `RESPONDER_ZCODE_MODEL`, `RESPONDER_ZCODE_CMD`, `RESPONDER_CLAUDE_BIN`, `XDG_STATE_HOME`.

## How the ZCode engine is isolated (and why)

The ZCode CLI runs the way the desktop app runs it: the app's own executable as Node (`ELECTRON_RUN_AS_NODE=1`), because the CLI's SQLite module is
built for that Node (under a different Node it fails with "SQLite migration initialization failed"). It runs against **the responder's own data
folder** (`ZCODE_DATA_BASE_DIR` = `$XDG_STATE_HOME/ozone-agent-responder/zcode/data`, default `~/.local/state/...`): its own credentials, database
and sessions, with a private provider file that holds no personal providers, only the chosen default model. The desktop app's sign-in,
database and settings are **never read, written or locked** by this tool. The price: the responder signs in on its own (step 2).

## Security notes

* The sign-in happens in your browser, by you. The tool captures only the authorization link the CLI prints.
* ZCode's credential cipher needs a secret. A desktop session normally supplies one; a plain-Node CLI cannot reach it, and a headless server
  has none. `--secret-file` creates the responder's own (`credential-secret`, 48 random bytes, mode 0600, never overwritten) and the credentials are
  then as safe as that file's permissions and this user account. It is a choice you make; nothing creates it unless you pass the flag.
* An engine runs with **no tools**: it cannot read files, run commands or edit anything; it only returns text. Request content is sent to that
  engine's provider (Anthropic for Claude, Z.ai for ZCode) under the agent's own terms; the host's jurisdiction gate judged it first.

## Checked (2026-12-12)

* `node --test tools/agent-responder/test/responder.test.mjs`: **13 / 13** — prompt and report shape, the answerable rule, a full pass against a
  fake host and fake engine (answers the model call, leaves the provider step, nothing twice), failure and timeout reported as failures,
  `--dry-run`, ZCode model parsing, the private provider file, launcher discovery on Linux / macOS / Windows / PATH / override, the error
  messages (including the person-only ones), the sign-in link extraction and opener, data-folder isolation, the host model entry.
* **Claude engine, real:** a headless run answered a one-word question in ~1.7 s.
* **ZCode engine, real:** signed in through the browser flow as the account owner; **GLM-5.4 at reasoning level `max` answered in 17 s**
  through the app's bundled CLI in the responder's own data folder (probe results of the other models: see the commit message).

## Measured live (2026-12-12, restarted host)

* The host sends **about 40 or more model calls for a one-line prompt** (text normalisation, methodologies, votes, graph work), and each is a separate headless
  answer (about 2 to 7 s for Claude, longer for a large prompt on GLM-5.4 max), so a walk through this path takes minutes, not seconds. Run two
  answers at once with `RESPONDER_CONCURRENCY=2` (a timing test shows two 700 ms answers overlap). Calls that exclude `claude-code` by design
  (the text votes) fall to ZCode, so a ZCode responder on a max-reasoning model answers every one of them: pick the model with that in mind
  (`--probe` compares them).

## Not verified

* **No live end-to-end walk**: the running host predates the `claude-code` / `zcode` model entries and needs a restart to read them.
* macOS and Windows discovery paths are written from the app layout and unit-tested with injected file systems; **not run on those systems**.
* The BigModel (China) coding-plan provider was not signed in or tested here.
* The daemon does not restart itself; the systemd unit is a template, not installed.
