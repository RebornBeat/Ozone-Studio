#!/usr/bin/env node
/**
 * agent-responder — answers the host's `mcp:agent:<name>` MODEL CALLS without a chat session open (2026-12-12, operator order).
 *
 * WHY: an `mcp:agent:<name>` model is a tool row `agent_<name>`; pipeline 9 files a durable request on the host and waits, with no timeout,
 * until the agent reports (src/agent_requests.rs). The two MCP servers are pipes with no model, and neither client supports MCP sampling
 * (measured 2026-12-12), so a request is answered only by an agent running a turn. This daemon is that turn, started per request:
 *
 *     ozone-mcp (stdio, this daemon is its MCP client)  ->  ozone_agent_requests   (what awaits <agent>)
 *     headless engine, ONE per request                    ->  claude -p   |   zcode --prompt
 *     ozone-mcp                                           ->  ozone_agent_report  {response: <text>}   (completed is final)
 *
 * It talks to the host ONLY through the ozone-mcp server (device-key session handled there): no internal token, no direct HTTP.
 *
 * SCOPE — what it answers and what it leaves:
 *   * ANSWERS requests whose input.kind is "model_call" (instruction / system / context from pipeline 9). The engine runs WITHOUT TOOLS:
 *     it is the model, not an agent doing work — claude gets `--tools ""`, no MCP servers and no session file; zcode runs in `--mode plan`
 *     with Bash/Edit/Write removed.
 *   * LEAVES every other request (an agent-provider STEP that asks the agent to DO something) for a live session: it needs tools, claims and
 *     the operator's gates. It is logged once and left pending.
 *   * An engine failure is reported honestly as {success:false, error}; the host's chain then falls to the next model. It is never
 *     reported as an empty or invented answer.
 *
 * LOGS carry ids, sizes and durations, never the content of a request or an answer.
 *
 * USAGE   node tools/agent-responder/responder.mjs --agent claude-code [--engine claude] [--once] [--dry-run]
 *         node tools/agent-responder/responder.mjs --agent zcode        [--engine zcode]
 * ENV     OZONE_HOST, OZONE_CONTEXT_DIR, OZONE_MCP_LINK_ROOTS (passed to ozone-mcp); RESPONDER_POLL_MS (5000);
 *         RESPONDER_ENGINE_TIMEOUT_MS (1800000); RESPONDER_CONCURRENCY (1; engine runs at once, 1-8, each is a headless process); RESPONDER_ZCODE_BIN (default: the built ZCode CLI under ~/Projects/ZCode);
 *         RESPONDER_ENGINE_ARGV (JSON array: a custom engine, prompt on stdin, answer on stdout — used by the tests).
 */
import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const OZONE_MCP = path.resolve(HERE, "../ozone-mcp/server.mjs");

// ── pure pieces (exported for the tests) ────────────────────────────────────────────────────────────

/** Flatten any context shape pipeline 9 may send into text. Absent stays absent. */
export function contextText(c) {
  if (c === undefined || c === null) return "";
  if (typeof c === "string") return c.trim();
  if (Array.isArray(c)) return c.map(contextText).filter(Boolean).join("\n\n");
  return JSON.stringify(c, null, 1);
}

/** The model call's pieces from a request row's input. */
export function modelCallParts(input) {
  const i = input && typeof input === "object" ? input : {};
  return {
    instruction: typeof i.instruction === "string" ? i.instruction : contextText(i.instruction),
    system: typeof i.system === "string" ? i.system.trim() : "",
    context: contextText(i.context),
  };
}

/** The single prompt a headless engine receives: context first, the instruction last. */
export function buildPrompt(parts, { includeSystem }) {
  const out = [];
  if (includeSystem && parts.system) out.push(`System instructions:\n${parts.system}`);
  if (parts.context) out.push(`Context:\n${parts.context}`);
  out.push(parts.instruction);
  return out.filter((s) => s && s.trim()).join("\n\n");
}

/** What ozone_agent_report carries. The host reads `response` first (assets/pipelines/general/prompt/main.rs mcp_reply_text). */
export function shapeReport(text, error) {
  if (error) return { success: false, error: String(error).slice(0, 2000) };
  const t = (text ?? "").trim();
  if (!t) return { success: false, error: "the engine returned an empty answer" };
  return { response: t };
}

/** A request this daemon answers: addressed to us, still pending, and a model call. */
export function isAnswerable(row) {
  return !!row && typeof row.id === "string" && row.status === "pending" && row.input && row.input.kind === "model_call";
}

// ── the engines ─────────────────────────────────────────────────────────────────────────────────────

function runProcess(cmd, argv, { stdin, cwd, timeoutMs, env }) {
  return new Promise((resolve) => {
    const started = Date.now();
    let out = "", err = "", done = false;
    const child = spawn(cmd, argv, { cwd, env: env ?? process.env, stdio: [stdin === undefined ? "ignore" : "pipe", "pipe", "pipe"] });
    const finish = (r) => { if (!done) { done = true; clearTimeout(timer); resolve({ ...r, ms: Date.now() - started }); } };
    const timer = setTimeout(() => {
      child.kill("SIGTERM");
      setTimeout(() => child.kill("SIGKILL"), 5000).unref();
      finish({ ok: false, error: `the engine did not finish within ${Math.round(timeoutMs / 1000)} s and was stopped` });
    }, timeoutMs);
    child.stdout.on("data", (d) => { out += d; });
    child.stderr.on("data", (d) => { err += d; if (err.length > 20000) err = err.slice(-20000); });
    child.on("error", (e) => finish({ ok: false, error: `could not start ${cmd}: ${e.message}` }));
    child.on("close", (code) => {
      if (code === 0) finish({ ok: true, text: out });
      // BOTH streams: `claude -p` prints its usage-limit message on stdout, so keeping stderr alone recorded 371 failures as an empty reason (2026-12-12)
      else finish({ ok: false, error: `${path.basename(cmd)} exited ${code}: ${[err, out].map((x) => x.trim().split("\n").slice(-3).join(" | ").slice(0, 300)).filter(Boolean).join(" | ") || "no message on stderr or stdout"}` });
    });
    if (stdin !== undefined) { child.stdin.on("error", () => {}); child.stdin.end(stdin); }
  });
}

const NEUTRAL_CWD = () => fs.mkdtempSync(path.join(os.tmpdir(), "agent-responder-"));


// ── ZCode: portable launcher discovery, an explicit model selection, a private provider file ─────────

/** ZCode's own picker format, providerId/modelId[$reasoningLevel] (packages/shared model-selection), e.g. account:zai-individual-coding-plan/GLM-5.4$max */
export function parseZcodeSelection(value) {
  const v = String(value ?? "").trim();
  const slash = v.indexOf("/");
  if (slash <= 0 || slash === v.length - 1) throw new Error(`RESPONDER_ZCODE_MODEL must look like providerId/modelId or providerId/modelId$reasoningLevel (got "${v}")`);
  const providerId = v.slice(0, slash);
  const rest = v.slice(slash + 1);
  const d = rest.indexOf("$");
  if (d <= 0 || d === rest.length - 1) return { providerId, modelId: rest };
  return { providerId, modelId: rest.slice(0, d), options: { reasoningLevel: rest.slice(d + 1) } };
}

/** The responder's OWN personal provider file: no personal providers, only the chosen default model. The user's app settings are never read or written. */
export function privateProviderConfig(selection) {
  return {
    schemaVersion: 1,
    config: {
      providerConfigRules: { providerRules: [] },
      modelConfigRules: { providerModelRules: [], manualProviderModelRules: [] },
      defaultModelSelection: selection,
    },
  };
}

/** Where a ZCode desktop app keeps the bundled CLI (resources/glm/zcode.cjs) and the app executable that runs it as Node. Pure: all I/O injected. */
export function zcodeAppCandidates({ platform, env, home, readdir }) {
  const out = [];
  const add = (root, exe, cjs) => out.push({ exe, cjs: path.join(root, ...cjs), source: root });
  if (platform === "linux") {
    let mounts = []; try { mounts = readdir("/tmp").filter((n) => n.startsWith(".mount_ZCode")); } catch { /* none */ }
    for (const m of mounts) add(path.join("/tmp", m), path.join("/tmp", m, "zcode"), ["resources", "glm", "zcode.cjs"]);
    for (const r of ["/opt/ZCode", "/opt/zcode", "/usr/lib/zcode", path.join(home, ".local/share/ZCode"), path.join(home, "Applications/ZCode")]) add(r, path.join(r, "zcode"), ["resources", "glm", "zcode.cjs"]);
  } else if (platform === "darwin") {
    for (const r of ["/Applications/ZCode.app", path.join(home, "Applications/ZCode.app")]) add(r, path.join(r, "Contents/MacOS/ZCode"), ["Contents", "Resources", "glm", "zcode.cjs"]);
  } else if (platform === "win32") {
    const roots = [env.LOCALAPPDATA && path.join(env.LOCALAPPDATA, "Programs", "ZCode"), env.ProgramFiles && path.join(env.ProgramFiles, "ZCode")].filter(Boolean);
    for (const r of roots) add(r, path.join(r, "ZCode.exe"), ["resources", "glm", "zcode.cjs"]);
  }
  return out;
}

/** The command that starts the ZCode CLI. Order: RESPONDER_ZCODE_CMD (a JSON argv prefix) > the desktop app's bundled CLI run by the app's own
 *  executable as Node (ELECTRON_RUN_AS_NODE=1, exactly as the app runs it: the CLI's SQLite module is built for that Node, not the system one) >
 *  `zcode` on PATH. Returns null when none exists. */
export function zcodeLauncher({ platform = process.platform, env = process.env, home = os.homedir(), exists = fs.existsSync, readdir = fs.readdirSync, onPath = whichSync } = {}) {
  if (env.RESPONDER_ZCODE_CMD) {
    const argv = JSON.parse(env.RESPONDER_ZCODE_CMD);
    if (!Array.isArray(argv) || !argv.length) throw new Error("RESPONDER_ZCODE_CMD must be a non-empty JSON array");
    return { cmd: argv[0], prefix: argv.slice(1), env: {}, source: "RESPONDER_ZCODE_CMD" };
  }
  for (const c of zcodeAppCandidates({ platform, env, home, readdir })) {
    if (exists(c.exe) && exists(c.cjs)) return { cmd: c.exe, prefix: [c.cjs], env: { ELECTRON_RUN_AS_NODE: "1" }, source: `desktop app at ${c.source}`, appRoot: c.source };
  }
  const onp = onPath("zcode");
  if (onp) return { cmd: onp, prefix: [], env: {}, source: "zcode on PATH" };
  return null;
}

function whichSync(name) {
  const exts = process.platform === "win32" ? (process.env.PATHEXT || ".EXE;.CMD").split(";") : [""];
  for (const d of (process.env.PATH || "").split(path.delimiter)) for (const e of exts) { const f = path.join(d, name + e); try { if (fs.statSync(f).isFile()) return f; } catch { /* next */ } }
  return "";
}

/** The built-in provider file the app hands its own CLI: the env var if set, else the newest one the app wrote, else the one shipped in the app. */
export function zcodeBuiltinProviderFile({ env = process.env, home = os.homedir(), launcher } = {}) {
  if (env.ZCODE_BUILTIN_PROVIDER_CONFIG_FILE) return env.ZCODE_BUILTIN_PROVIDER_CONFIG_FILE;
  let best = "", bestM = 0;
  const walk = (d, depth) => {
    let ents; try { ents = fs.readdirSync(d, { withFileTypes: true }); } catch { return; }
    for (const e of ents) {
      const f = path.join(d, e.name);
      if (e.isDirectory() && depth < 4) walk(f, depth + 1);
      else if (e.isFile() && e.name === "zcode-builtin.json") { const m = fs.statSync(f).mtimeMs; if (m > bestM) { bestM = m; best = f; } }
    }
  };
  walk(path.join(home, ".zcode", "v2", "runtime", "provider"), 0);
  if (best) return best;
  if (launcher?.appRoot) for (const rel of [["resources", "config", "provider", "zcode-builtin.json"], ["Contents", "Resources", "config", "provider", "zcode-builtin.json"]]) { const f = path.join(launcher.appRoot, ...rel); if (fs.existsSync(f)) return f; }
  return "";
}

/** An actionable message for what ZCode's CLI prints when it cannot run a turn. */
export function classifyZcodeError(text, hint) {
  const t = String(text ?? "");
  if (/credential storage is unavailable/i.test(t)) return `NEEDS YOU: the system credential store is unavailable here (no unlocked Secret Service / keyring). Either unlock or install one (GNOME Keyring / KWallet / libsecret) and run again, or on a headless machine create the responder's own secret file with --secret-file (credentials are then as safe as that file's permissions)`;
  if (/Select a model before sending/i.test(t)) return `ZCode has no usable model for the selection (the coding-plan account provider does not exist until the CLI is signed in): ${hint}; then check RESPONDER_ZCODE_MODEL`;
  if (/\b401\b|unauthori[sz]ed|not signed in|login required/i.test(t)) return `ZCode refused the request (HTTP 401): its CLI is not signed in, or the sign-in expired: ${hint}`;
  if (/SQLite migration/i.test(t)) return "the ZCode CLI could not open its database: it is running under the wrong Node (use the desktop app's executable with ELECTRON_RUN_AS_NODE=1, which is what auto-discovery does) or another process holds it";
  if (/\b429\b|rate.?limit|quota|usage limit/i.test(t)) return `ZCode's plan is rate limited or out of quota: ${t.trim().split("\n").slice(-2).join(" | ").slice(0, 300)}`;
  return t.trim().split("\n").slice(-3).join(" | ").slice(0, 600);
}

const stateDir = () => path.join(process.env.XDG_STATE_HOME || (process.platform === "win32" ? (process.env.LOCALAPPDATA || os.homedir()) : path.join(os.homedir(), ".local", "state")), "ozone-agent-responder", "zcode");
const loginHint = (l) => `sign in once: ${l ? [l.cmd, ...l.prefix].map((x) => (/\s/.test(x) ? `"${x}"` : x)).join(" ") + " login zai" : "zcode login zai"}${l?.env?.ELECTRON_RUN_AS_NODE ? " (with ELECTRON_RUN_AS_NODE=1 in the environment)" : ""} — or: node tools/agent-responder/responder.mjs --agent zcode --login`;

/** The responder's OWN ZCode data folder: credentials (<dir>/.zcode/v2/credentials.json), database and sessions live here, never in the
 *  user's ~/.zcode. The desktop app's sign-in and database are never read, written or locked by this tool (the first attempt, which shared them,
 *  failed with a SQLite migration error against the database the app holds). The responder therefore signs in on its own, once. */
export const zcodeDataDir = () => path.join(stateDir(), "data");
export const zcodeSecretFile = () => path.join(stateDir(), "credential-secret");

/** Create the responder's credential-secret file (48 random bytes, base64, mode 0600) for a machine with no system keyring (headless servers).
 *  Only on request (--secret-file): it is a security decision, the credentials are then as safe as this file's permissions. Never overwrites. */
export function ensureSecretFile() {
  const f = zcodeSecretFile();
  if (!fs.existsSync(f)) { fs.mkdirSync(path.dirname(f), { recursive: true, mode: 0o700 }); fs.writeFileSync(f, randomBytes(48).toString("base64"), { mode: 0o600 }); }
  return f;
}

/** The environment every ZCode CLI invocation needs: the launcher's own (ELECTRON_RUN_AS_NODE), the built-in provider file the app gives its CLI,
 *  the responder's own data folder, and its secret file when one exists (unless the user set ZCODE_CREDENTIAL_SECRET / _FILE themselves: never both). */
export function zcodeBaseEnv(launcher, extra = {}) {
  const builtin = zcodeBuiltinProviderFile({ launcher });
  fs.mkdirSync(zcodeDataDir(), { recursive: true, mode: 0o700 });
  const userSecret = process.env.ZCODE_CREDENTIAL_SECRET || process.env.ZCODE_CREDENTIAL_SECRET_FILE;
  return {
    ...process.env, ...launcher.env,
    ...(builtin ? { ZCODE_BUILTIN_PROVIDER_CONFIG_FILE: builtin } : {}),
    ZCODE_DATA_BASE_DIR: process.env.ZCODE_DATA_BASE_DIR || zcodeDataDir(),
    ...(!userSecret && fs.existsSync(zcodeSecretFile()) ? { ZCODE_CREDENTIAL_SECRET_FILE: zcodeSecretFile() } : {}),
    ...extra,
  };
}

/** Run ONE headless ZCode prompt for `selection`. */
export async function runZcode(parts, { timeoutMs, selectionText, launcher = zcodeLauncher() }) {
  if (!launcher) return { ok: false, error: "no ZCode CLI found: install the ZCode desktop app or the zcode CLI, or set RESPONDER_ZCODE_CMD (a JSON argv prefix); try --doctor" };
  if (!selectionText) return { ok: false, error: "RESPONDER_ZCODE_MODEL is not set: name the model ZCode should answer with, in ZCode's picker format providerId/modelId[$reasoningLevel] (the /model list in the ZCode CLI shows them; e.g. account:zai-individual-coding-plan/GLM-5.4$max)" };
  let selection; try { selection = parseZcodeSelection(selectionText); } catch (e) { return { ok: false, error: e.message }; }
  const dir = path.join(stateDir()); fs.mkdirSync(dir, { recursive: true, mode: 0o700 });
  const cfg = path.join(dir, `provider_config.${Buffer.from(selectionText).toString("hex").slice(0, 40)}.json`);
  fs.writeFileSync(cfg, JSON.stringify(privateProviderConfig(selection)), { mode: 0o600 });
  const cwd = NEUTRAL_CWD();
  try {
    const file = path.join(cwd, "request.txt");
    fs.writeFileSync(file, buildPrompt(parts, { includeSystem: true }), { mode: 0o600 });
    const env = zcodeBaseEnv(launcher, { ZCODE_PERSONAL_PROVIDER_CONFIG_FILE: cfg });
    const argv = [...launcher.prefix, "--prompt", "Answer the request in the attached file exactly as it instructs. Reply with the answer only, no preface and no commentary.",
      "--attach", file, "--mode", "plan", "--disallowed-tools", "Bash Edit Write", "--cwd", cwd, "--no-color"];
    const r = await runProcess(launcher.cmd, argv, { cwd, timeoutMs, env });
    if (r.ok) return r;
    return { ok: false, ms: r.ms, error: classifyZcodeError(r.error, loginHint(launcher)) };
  } finally { fs.rmSync(cwd, { recursive: true, force: true }); }
}

export const ENGINES = {
  /** Claude Code, headless, as a bare model: no tools, no MCP servers, no skills, no session file. Prompt on stdin (no argv size limit). */
  async claude(parts, { timeoutMs }) {
    const cwd = NEUTRAL_CWD();
    try {
      const argv = ["-p", "--output-format", "text", "--tools", "", "--strict-mcp-config", "--mcp-config", '{"mcpServers":{}}',
        "--no-session-persistence", "--disable-slash-commands", "--max-turns", "1"];
      if (parts.system) argv.push("--system-prompt", parts.system);
      const r = await runProcess(process.env.RESPONDER_CLAUDE_BIN || "claude", argv, { stdin: buildPrompt(parts, { includeSystem: false }), cwd, timeoutMs });
      return r.ok ? { ok: true, text: r.text, ms: r.ms } : r;
    } finally { fs.rmSync(cwd, { recursive: true, force: true }); }
  },
  /** ZCode CLI, headless, as a bare model: plan mode (read-only) with Bash/Edit/Write removed; the whole prompt goes in an attached file. The model is
   *  RESPONDER_ZCODE_MODEL (providerId/modelId[$reasoningLevel]); the CLI is found by zcodeLauncher(). Sign in once with --login. */
  async zcode(parts, { timeoutMs }) {
    return runZcode(parts, { timeoutMs, selectionText: process.env.RESPONDER_ZCODE_MODEL });
  },
  /** A test double: RESPONDER_ENGINE_ARGV = JSON [cmd, ...args]; prompt on stdin, answer on stdout. */
  async custom(parts, { timeoutMs }) {
    const argv = JSON.parse(process.env.RESPONDER_ENGINE_ARGV || "[]");
    if (!argv.length) return { ok: false, error: "RESPONDER_ENGINE_ARGV is empty" };
    const r = await runProcess(argv[0], argv.slice(1), { stdin: buildPrompt(parts, { includeSystem: true }), cwd: os.tmpdir(), timeoutMs });
    return r.ok ? { ok: true, text: r.text, ms: r.ms } : r;
  },
};

// ── a minimal MCP stdio client for ozone-mcp ────────────────────────────────────────────────────────

export class McpClient {
  constructor(cmd, argv, env) {
    this.next = 1; this.pending = new Map(); this.buf = "";
    this.child = spawn(cmd, argv, { env, stdio: ["pipe", "pipe", "inherit"] });
    this.child.stdout.setEncoding("utf8");
    this.child.stdout.on("data", (d) => this.#data(d));
    this.child.on("close", () => { for (const [, p] of this.pending) p.reject(new Error("the MCP server closed")); this.pending.clear(); });
  }
  #data(d) {
    this.buf += d;
    let i;
    while ((i = this.buf.indexOf("\n")) >= 0) {
      const line = this.buf.slice(0, i).trim(); this.buf = this.buf.slice(i + 1);
      if (!line) continue;
      let m; try { m = JSON.parse(line); } catch { continue; }
      const p = this.pending.get(m.id);
      if (p) { this.pending.delete(m.id); m.error ? p.reject(new Error(m.error.message)) : p.resolve(m.result); }
    }
  }
  request(method, params) {
    const id = this.next++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
    });
  }
  notify(method, params) { this.child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method, params }) + "\n"); }
  async start() {
    await this.request("initialize", { protocolVersion: "2024-11-05", capabilities: {}, clientInfo: { name: "agent-responder", version: "0.1.0" } });
    this.notify("notifications/initialized", {});
  }
  /** The text of a tool result; an isError result throws. */
  async tool(name, args) {
    const r = await this.request("tools/call", { name, arguments: args });
    const text = (r?.content ?? []).map((c) => c.text ?? "").join("");
    if (r?.isError) throw new Error(text || `${name} failed`);
    return text;
  }
  stop() { try { this.child.stdin.end(); this.child.kill("SIGTERM"); } catch { /* already gone */ } }
}

// ── the loop ────────────────────────────────────────────────────────────────────────────────────────

const log = (event, o = {}) => console.log(JSON.stringify({ ts: new Date().toISOString(), event, ...o }));

export async function processOnce({ mcp, agent, engine, timeoutMs, dryRun, seen, concurrency = 1, keepAliveMs = 30_000 }) {
  let rows;
  try { rows = JSON.parse(await mcp.tool("ozone_agent_requests", {})).requests ?? []; }
  catch (e) { log("poll_failed", { error: String(e.message).slice(0, 300) }); return { answered: 0, polled: false }; }
  const work = [];
  for (const row of rows) {
    if (!row?.id || seen.has(row.id)) continue;
    if (!isAnswerable(row)) {
      seen.add(row.id);
      log("left_for_a_live_session", { id: row.id, tool: row.tool, kind: row.input?.kind ?? null });
      continue;
    }
    const parts = modelCallParts(row.input);
    if (!parts.instruction) { seen.add(row.id); log("skipped_empty_instruction", { id: row.id }); continue; }
    if (dryRun) { seen.add(row.id); log("would_answer", { id: row.id, instruction_chars: parts.instruction.length, context_chars: parts.context.length, engine: engine.name }); continue; }
    seen.add(row.id); // claimed now: a slow answer is not started a second time by the next poll
    work.push({ row, parts });
  }
  let answered = 0;
  // a small worker pool: up to `concurrency` engine runs at once (each is one headless process; mind the memory of the machine)
  const worker = async () => {
    while (work.length) {
      const { row, parts } = work.shift();
      log("answering", { id: row.id, engine: engine.name, instruction_chars: parts.instruction.length, context_chars: parts.context.length });
      const r = await engine.run(parts, { timeoutMs });
      const result = shapeReport(r.ok ? r.text : "", r.ok ? undefined : r.error);
      try {
        await mcp.tool("ozone_agent_report", { id: row.id, result });
        answered++;
        log("reported", { id: row.id, success: result.success !== false, answer_chars: result.response?.length ?? 0, ms: r.ms ?? null, error: result.error ?? undefined });
      } catch (e) {
        // completed is final: a second report is refused — it is never answered again either way
        log("report_refused", { id: row.id, error: String(e.message).slice(0, 300) });
      }
    }
  };
  // PRESENCE (2026-12-13): the host passes over an agent that stops asking for its requests, so keep asking while engines run. The rows
  // are not taken here; the next pass picks them up.
  const keepAlive = work.length ? setInterval(() => { mcp.tool("ozone_agent_requests", {}).catch((e) => log("keepalive_failed", { error: String(e.message).slice(0, 200) })); }, keepAliveMs) : null;
  try {
    await Promise.all(Array.from({ length: Math.max(1, Math.min(work.length, concurrency)) }, worker));
  } finally {
    if (keepAlive) clearInterval(keepAlive);
  }
  return { answered, polled: true };
}

function parseArgs(argv) {
  const a = { agent: "", engine: "", once: false, dryRun: false, doctor: false, login: "", probe: "", setup: false, apply: false, noOpen: false, secretFile: false };
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--agent") a.agent = argv[++i] ?? "";
    else if (argv[i] === "--engine") a.engine = argv[++i] ?? "";
    else if (argv[i] === "--once") a.once = true;
    else if (argv[i] === "--dry-run") a.dryRun = true;
    else if (argv[i] === "--doctor") a.doctor = true;
    else if (argv[i] === "--setup") a.setup = true;
    else if (argv[i] === "--apply") a.apply = true;
    else if (argv[i] === "--no-open") a.noOpen = true;
    else if (argv[i] === "--secret-file") a.secretFile = true;
    else if (argv[i] === "--login") a.login = argv[i + 1] && !argv[i + 1].startsWith("--") ? argv[++i] : "zai";
    else if (argv[i] === "--probe") a.probe = argv[i + 1] && !argv[i + 1].startsWith("--") ? argv[++i] : "-";
    else if (argv[i] === "--zcode-model") process.env.RESPONDER_ZCODE_MODEL = argv[++i] ?? "";
    else { console.error(`unknown argument ${argv[i]}`); process.exit(2); }
  }
  return a;
}

/** --doctor: what this machine has, no model call. */
function doctor() {
  const claude = process.env.RESPONDER_CLAUDE_BIN || whichSync("claude");
  let launcher = null, launcherErr = "";
  try { launcher = zcodeLauncher(); } catch (e) { launcherErr = e.message; }
  let selection = null, selErr = "";
  if (process.env.RESPONDER_ZCODE_MODEL) { try { selection = parseZcodeSelection(process.env.RESPONDER_ZCODE_MODEL); } catch (e) { selErr = e.message; } }
  const out = {
    platform: process.platform, node: process.version,
    claude: claude || "NOT FOUND (install Claude Code, or set RESPONDER_CLAUDE_BIN)",
    zcode: launcher ? { source: launcher.source, command: [launcher.cmd, ...launcher.prefix], env: launcher.env, builtin_provider_file: zcodeBuiltinProviderFile({ launcher }) || "NOT FOUND" } : (launcherErr || "NOT FOUND (install the ZCode desktop app or the zcode CLI, or set RESPONDER_ZCODE_CMD)"),
    zcode_model: selection ?? (selErr || "NOT SET (RESPONDER_ZCODE_MODEL or --zcode-model providerId/modelId[$reasoningLevel])"),
    signed_in: "unknown until a probe: --probe",
  };
  console.log(JSON.stringify(out, null, 2));
}

/** The first http(s) URL in a line of CLI output (the OAuth link `login --no-browser` prints). */
export function extractUrl(line) {
  const m = /https?:\/\/[^\s"'<>)]+/.exec(String(line ?? ""));
  return m ? m[0].replace(/[.,;]+$/, "") : "";
}

/** The platform's way to open a URL in the user's own browser (never driven or scripted: the account owner signs in there). */
export function openerFor(platform, url) {
  if (platform === "darwin") return { cmd: "open", argv: [url] };
  if (platform === "win32") return { cmd: "rundll32", argv: ["url.dll,FileProtocolHandler", url] };
  return { cmd: "xdg-open", argv: [url] };
}

/** --login [zai|bigmodel] [--no-open]: ZCode's own browser authorization. The CLI prints a link and waits (up to 5 minutes) while the ACCOUNT OWNER
 *  signs in in their browser; this opens the link, shows it (so it can be opened on another machine), waits, and says what happened. It never
 *  touches credentials: it does not drive the sign-in page. Credentials are saved by ZCode's own shared store. */
async function login(which, { open = true, secretFile = false } = {}) {
  if (secretFile) console.log(`Secret file for the responder's own credentials: ${ensureSecretFile()}`);
  const l = zcodeLauncher();
  if (!l) { console.error("no ZCode CLI found; try --doctor"); process.exit(1); }
  console.log(`Signing in to ZCode (${which}). A link will appear; sign in as the account that owns the plan. Waiting up to 5 minutes.`);
  const child = spawn(l.cmd, [...l.prefix, "login", which, "--no-browser"], { stdio: ["inherit", "pipe", "pipe"], env: zcodeBaseEnv(l) });
  let shown = false;
  const onLine = (chunk) => {
    for (const line of String(chunk).split("\n")) {
      if (!line.trim()) continue;
      console.log(line);
      const url = !shown && extractUrl(line);
      if (url) {
        shown = true;
        console.log(`\n>>> OPEN THIS LINK AND SIGN IN: ${url}\n`);
        if (open) { const o = openerFor(process.platform, url); try { spawn(o.cmd, o.argv, { stdio: "ignore", detached: true }).on("error", () => console.log("(could not open a browser here: open the link yourself)")).unref(); } catch { /* the link is printed */ } }
      }
    }
  };
  let all = "";
  child.stdout.on("data", (c) => { all += c; onLine(c); }); child.stderr.on("data", (c) => { all += c; onLine(c); });
  child.on("close", async (code) => {
    if (code !== 0) {
      const why = classifyZcodeError(all, loginHint(l));
      if (/^NEEDS YOU/.test(why)) { console.error(`\n${why}`); process.exit(3); }
      console.error(`sign-in did not complete (exit ${code}). Run it again; the link expires. ${why}`); process.exit(code ?? 1);
    }
    console.log("Signed in. Checking that a headless answer works...");
    if (process.env.RESPONDER_ZCODE_MODEL) await probe("zcode", "-"); else console.log("Set RESPONDER_ZCODE_MODEL (providerId/modelId[$reasoningLevel]) and run --probe to test a model.");
    process.exit(0);
  });
}

/** The TOML a host config needs so a walk can select this agent as a model (the shape of the 2026-11-15 live-surgery entry). */
export function hostModelEntry(agent) {
  return `[[models.available_models]]\nname = "${agent} (agent, subscription)"\nmodel_type = "mcp"\nidentifier = "${agent}"\ncontext_length = 200000\napi_endpoint = "mcp:agent:${agent}"\nprovider = "${agent}"\nis_free = false\n`;
}

/** --setup --agent <name>: every step a new user or machine needs, checked in order, each PASS / FAIL / TODO with the exact next action. Read-only unless --apply. */
async function setup(a) {
  const engineName = a.engine || (a.agent === "claude-code" ? "claude" : a.agent === "zcode" ? "zcode" : "");
  const steps = [];
  const step = (name, status, detail) => { steps.push({ name, status, detail }); console.log(`${status.padEnd(5)} ${name}${detail ? ` — ${detail}` : ""}`); };
  console.log(`agent-responder setup for agent "${a.agent}" (engine ${engineName || "?"})\n`);
  step("Node 18+", Number(process.versions.node.split(".")[0]) >= 18 ? "PASS" : "FAIL", process.version);
  if (engineName === "claude") {
    const bin = process.env.RESPONDER_CLAUDE_BIN || whichSync("claude");
    step("Claude Code CLI", bin ? "PASS" : "FAIL", bin || "install Claude Code, then sign in once with `claude` (its own login); or set RESPONDER_CLAUDE_BIN");
  } else if (engineName === "zcode") {
    let l = null; try { l = zcodeLauncher(); } catch (e) { step("ZCode CLI", "FAIL", e.message); }
    if (!l && !steps.some((x) => x.name === "ZCode CLI")) step("ZCode CLI", "FAIL", "install the ZCode desktop app or the zcode CLI, or set RESPONDER_ZCODE_CMD (JSON argv prefix)");
    if (l) {
      step("ZCode CLI", "PASS", `${l.source}`);
      step("ZCode built-in provider file", zcodeBuiltinProviderFile({ launcher: l }) ? "PASS" : "FAIL", zcodeBuiltinProviderFile({ launcher: l }) || "start the ZCode app once so it writes its provider files");
      let selOk = false;
      if (!process.env.RESPONDER_ZCODE_MODEL) step("ZCode model selection", "TODO", "set RESPONDER_ZCODE_MODEL (or --zcode-model) to providerId/modelId[$reasoningLevel], e.g. account:zai-individual-coding-plan/GLM-5.4$max; list yours with /model in the ZCode CLI; compare candidates with --probe a,b,c");
      else { try { parseZcodeSelection(process.env.RESPONDER_ZCODE_MODEL); selOk = true; step("ZCode model selection", "PASS", process.env.RESPONDER_ZCODE_MODEL); } catch (e) { step("ZCode model selection", "FAIL", e.message); } }
      if (selOk) {
        const r = await runZcode({ instruction: "Reply with exactly the single word: pong", system: "", context: "" }, { timeoutMs: 180000, selectionText: process.env.RESPONDER_ZCODE_MODEL, launcher: l });
        step("ZCode signed in and answering", r.ok ? "PASS" : (/NEEDS YOU|401|not signed in|Select a model/i.test(r.error) ? "YOU" : "FAIL"), r.ok ? `answered in ${r.ms} ms` : `${r.error}`);
      } else step("ZCode signed in and answering", "TODO", "needs a model selection first, then YOU sign in: node tools/agent-responder/responder.mjs --agent zcode --login");
    }
  }
  // the host, through the ozone-mcp server (the only door this tool uses)
  let mcp;
  try {
    mcp = new McpClient(process.execPath, [OZONE_MCP], { ...process.env, OZONE_AGENT_NAME: a.agent, OZONE_HOST: process.env.OZONE_HOST || "http://127.0.0.1:50051", OZONE_CONTEXT_DIR: process.env.OZONE_CONTEXT_DIR || path.resolve(HERE, "../../.ozone-context"), OZONE_MCP_LINK_ROOTS: process.env.OZONE_MCP_LINK_ROOTS || path.resolve(HERE, "../..") });
    await mcp.start();
    const who = await mcp.tool("ozone_whoami", {});
    step("ozone-mcp bound to this agent", JSON.parse(who).agent === a.agent ? "PASS" : "FAIL", who.replace(/\s+/g, " ").slice(0, 160));
    try { const h = JSON.parse(await mcp.tool("ozone_health", {})); step("Ozone-Studio host reachable", h.healthy ? "PASS" : "FAIL", `version ${h.version}, uptime ${h.uptime_secs}s`); }
    catch (e) { step("Ozone-Studio host reachable", "FAIL", `${String(e.message).slice(0, 160)} (start the host; OZONE_HOST=${process.env.OZONE_HOST || "http://127.0.0.1:50051"})`); }
    if (a.apply) {
      const r = await mcp.tool("ozone_agent_offer", { capabilities: [`answer model calls as ${a.agent} through the agent-responder (no tools)`], declared: { notes: "registered by agent-responder --setup --apply", source: "declared by the setup tool, not verified" } });
      step("agent provider registered (ozone_agent_offer)", "PASS", r.replace(/\s+/g, " ").slice(0, 140));
    } else step("agent provider registered (ozone_agent_offer)", "TODO", "run again with --apply to register agent_" + a.agent + " on the host");
  } catch (e) { step("ozone-mcp / host", "FAIL", String(e.message).slice(0, 200)); }
  finally { mcp?.stop(); }
  step("host model entry (config.toml)", "TODO", "the host needs this entry in the config it ACTUALLY reads (the one next to the binary it was started from); then restart the host or add it in Settings → Models. Printed below.");
  console.log("\n" + hostModelEntry(a.agent));
  console.log("Then start the responder:  node tools/agent-responder/responder.mjs --agent " + a.agent + (a.engine ? ` --engine ${a.engine}` : ""));
  const bad = steps.filter((x) => x.status === "FAIL").length, todo = steps.filter((x) => x.status === "TODO").length, you = steps.filter((x) => x.status === "YOU").length;
  console.log(`\n${bad} FAIL, ${you} need a PERSON (YOU), ${todo} TODO, ${steps.filter((x) => x.status === "PASS").length} PASS`);
  if (you) console.log("YOU = a step only the account owner can do (sign-in, unlocking a keyring). The tool never does these for you and never drives the sign-in page.");
  process.exit(bad ? 1 : 0);
}

/** --probe <sel1,sel2,...>: one trivial question per model selection (claude: one question), to test providers/models before using them. */
async function probe(engineName, list) {
  const parts = { instruction: "Reply with exactly the single word: pong", system: "You answer with one word only.", context: "" };
  const targets = engineName === "zcode" ? (list === "-" ? [process.env.RESPONDER_ZCODE_MODEL || ""] : list.split(",").map((x) => x.trim()).filter(Boolean)) : ["(claude)"];
  for (const t of targets) {
    const r = engineName === "zcode" ? await runZcode(parts, { timeoutMs: 180000, selectionText: t }) : await ENGINES.claude(parts, { timeoutMs: 180000 });
    console.log(JSON.stringify({ engine: engineName, model: t || null, ok: !!r.ok, ms: r.ms ?? null, answer: r.ok ? r.text.trim().slice(0, 80) : undefined, error: r.ok ? undefined : r.error }));
  }
}

async function main() {
  const a = parseArgs(process.argv.slice(2));
  if (a.doctor) return doctor();
  if (a.setup) return setup(a);
  if (a.login) return login(a.login, { open: !a.noOpen, secretFile: a.secretFile });
  if (a.probe) return probe(a.engine || (a.agent === "claude-code" ? "claude" : "zcode"), a.probe);
  if (!/^[A-Za-z0-9._-]{1,64}$/.test(a.agent)) { console.error("--agent <name> is required (the OZONE_AGENT_NAME this daemon answers for, e.g. claude-code or zcode)"); process.exit(2); }
  const engineName = a.engine || (a.agent === "claude-code" ? "claude" : a.agent === "zcode" ? "zcode" : "");
  if (!ENGINES[engineName]) { console.error(`--engine must be one of ${Object.keys(ENGINES).join(", ")}`); process.exit(2); }
  const env = {
    ...process.env,
    OZONE_AGENT_NAME: a.agent,
    OZONE_HOST: process.env.OZONE_HOST || "http://127.0.0.1:50051",
    OZONE_CONTEXT_DIR: process.env.OZONE_CONTEXT_DIR || path.resolve(HERE, "../../.ozone-context"),
    OZONE_MCP_LINK_ROOTS: process.env.OZONE_MCP_LINK_ROOTS || path.resolve(HERE, "../.."),
  };
  const mcp = new McpClient(process.execPath, [OZONE_MCP], env);
  await mcp.start();
  const engine = { name: engineName, run: ENGINES[engineName] };
  const pollMs = Number(process.env.RESPONDER_POLL_MS || 5000);
  const timeoutMs = Number(process.env.RESPONDER_ENGINE_TIMEOUT_MS || 1800000);
  const seen = new Set();
  const concurrency = Math.max(1, Math.min(8, Number(process.env.RESPONDER_CONCURRENCY || 1) || 1));
  log("started", { agent: a.agent, engine: engineName, pollMs, concurrency, once: a.once, dryRun: a.dryRun });
  const stop = () => { log("stopping"); mcp.stop(); process.exit(0); };
  process.on("SIGINT", stop); process.on("SIGTERM", stop);
  do {
    await processOnce({ mcp, agent: a.agent, engine, timeoutMs, dryRun: a.dryRun, seen, concurrency });
    if (a.once) break;
    await new Promise((r) => setTimeout(r, pollMs));
  } while (true);
  mcp.stop();
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((e) => { console.error(`agent-responder: ${e.message}`); process.exit(1); });
}
