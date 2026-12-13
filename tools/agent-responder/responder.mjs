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
 *         RESPONDER_ENGINE_TIMEOUT_MS (1800000); RESPONDER_ZCODE_BIN (default: the built ZCode CLI under ~/Projects/ZCode);
 *         RESPONDER_ENGINE_ARGV (JSON array: a custom engine, prompt on stdin, answer on stdout — used by the tests).
 */
import { spawn } from "node:child_process";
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
      else finish({ ok: false, error: `${path.basename(cmd)} exited ${code}: ${err.trim().split("\n").slice(-3).join(" | ").slice(0, 600)}` });
    });
    if (stdin !== undefined) { child.stdin.on("error", () => {}); child.stdin.end(stdin); }
  });
}

const NEUTRAL_CWD = () => fs.mkdtempSync(path.join(os.tmpdir(), "agent-responder-"));


/** The ZCode CLI to run. The desktop app's own bundled CLI is preferred (it matches the app's login and provider files); it lives in the app's
 *  AppImage mount, so it exists only while the app runs. A built apps/zcode-cli copy is the fallback (older; its login can be stale: HTTP 401). */
export function zcodeBin() {
  if (process.env.RESPONDER_ZCODE_BIN) return process.env.RESPONDER_ZCODE_BIN;
  try {
    for (const d of fs.readdirSync("/tmp").filter((n) => n.startsWith(".mount_ZCode"))) {
      const f = path.join("/tmp", d, "resources/glm/zcode.cjs");
      if (fs.existsSync(f)) return f;
    }
  } catch { /* no /tmp listing */ }
  const built = path.join(os.homedir(), "Projects/ZCode/apps/zcode-cli/packages/cli/dist/zcode.cjs");
  return fs.existsSync(built) ? built : "";
}

/** The two provider-config files the desktop app hands its own CLI (ZCODE_BUILTIN_PROVIDER_CONFIG_FILE, ZCODE_PERSONAL_PROVIDER_CONFIG_FILE). */
export function zcodeEnv() {
  const env = { ...process.env };
  const root = path.join(os.homedir(), ".zcode/v2");
  if (!env.ZCODE_PERSONAL_PROVIDER_CONFIG_FILE && fs.existsSync(path.join(root, "provider_config.json"))) env.ZCODE_PERSONAL_PROVIDER_CONFIG_FILE = path.join(root, "provider_config.json");
  if (!env.ZCODE_BUILTIN_PROVIDER_CONFIG_FILE) {
    const base = path.join(root, "runtime/provider");
    let best = "", bestM = 0;
    const walk = (d, depth) => {
      let ents; try { ents = fs.readdirSync(d, { withFileTypes: true }); } catch { return; }
      for (const e of ents) {
        const f = path.join(d, e.name);
        if (e.isDirectory() && depth < 4) walk(f, depth + 1);
        else if (e.isFile() && e.name === "zcode-builtin.json") { const m = fs.statSync(f).mtimeMs; if (m > bestM) { bestM = m; best = f; } }
      }
    };
    walk(base, 0);
    if (best) env.ZCODE_BUILTIN_PROVIDER_CONFIG_FILE = best;
  }
  return env;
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
  /** ZCode CLI, headless: plan mode (read-only), Bash/Edit/Write removed; the whole prompt goes in an attached file (--prompt is an argv string). */
  async zcode(parts, { timeoutMs }) {
    const cwd = NEUTRAL_CWD();
    try {
      const file = path.join(cwd, "request.txt");
      fs.writeFileSync(file, buildPrompt(parts, { includeSystem: true }), { mode: 0o600 });
      const bin = zcodeBin();
      if (!bin) return { ok: false, error: "no ZCode CLI found: set RESPONDER_ZCODE_BIN (the running desktop app's resources/glm/zcode.cjs, or a built apps/zcode-cli/packages/cli/dist/zcode.cjs)" };
      const argv = [bin, "--prompt", "Answer the request in the attached file exactly as it instructs. Reply with the answer only, no preface and no commentary.",
        "--attach", file, "--mode", "plan", "--disallowed-tools", "Bash Edit Write", "--cwd", cwd, "--no-color"];
      const r = await runProcess(process.execPath, argv, { cwd, timeoutMs, env: zcodeEnv() });
      return r.ok ? { ok: true, text: r.text, ms: r.ms } : r;
    } finally { fs.rmSync(cwd, { recursive: true, force: true }); }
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

export async function processOnce({ mcp, agent, engine, timeoutMs, dryRun, seen }) {
  let rows;
  try { rows = JSON.parse(await mcp.tool("ozone_agent_requests", {})).requests ?? []; }
  catch (e) { log("poll_failed", { error: String(e.message).slice(0, 300) }); return { answered: 0, polled: false }; }
  let answered = 0;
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
    log("answering", { id: row.id, engine: engine.name, instruction_chars: parts.instruction.length, context_chars: parts.context.length });
    const r = await engine.run(parts, { timeoutMs });
    const result = shapeReport(r.ok ? r.text : "", r.ok ? undefined : r.error);
    try {
      await mcp.tool("ozone_agent_report", { id: row.id, result });
      seen.add(row.id); answered++;
      log("reported", { id: row.id, success: result.success !== false, answer_chars: result.response?.length ?? 0, ms: r.ms ?? null, error: result.error ?? undefined });
    } catch (e) {
      // completed is final: a second report is refused — do not answer it again either way
      seen.add(row.id);
      log("report_refused", { id: row.id, error: String(e.message).slice(0, 300) });
    }
  }
  return { answered, polled: true };
}

function parseArgs(argv) {
  const a = { agent: "", engine: "", once: false, dryRun: false };
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--agent") a.agent = argv[++i] ?? "";
    else if (argv[i] === "--engine") a.engine = argv[++i] ?? "";
    else if (argv[i] === "--once") a.once = true;
    else if (argv[i] === "--dry-run") a.dryRun = true;
    else { console.error(`unknown argument ${argv[i]}`); process.exit(2); }
  }
  return a;
}

async function main() {
  const a = parseArgs(process.argv.slice(2));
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
  log("started", { agent: a.agent, engine: engineName, pollMs, once: a.once, dryRun: a.dryRun });
  const stop = () => { log("stopping"); mcp.stop(); process.exit(0); };
  process.on("SIGINT", stop); process.on("SIGTERM", stop);
  do {
    await processOnce({ mcp, agent: a.agent, engine, timeoutMs, dryRun: a.dryRun, seen });
    if (a.once) break;
    await new Promise((r) => setTimeout(r, pollMs));
  } while (true);
  mcp.stop();
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((e) => { console.error(`agent-responder: ${e.message}`); process.exit(1); });
}
