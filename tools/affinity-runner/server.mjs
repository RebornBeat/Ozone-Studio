// Ozone-Studio affinity runner — the AUTO-RUN pass of docs/DESIGNED_NOT_BUILT_REGISTRY.md §7 / docs/MODALITY_ENGINES_STACKING_AND_VIEWERS_2026-11-18.md.
// It reads the modality -> tool AFFINITY table (host GET /modality/affinity) and runs the tools assigned to a modality ON a file, each call going through the host's
// /mcp/call (metered, jurisdiction-reviewed) — it never executes anything itself. The tools record their own studies into the graph (tools/shared/study_record.mjs).
//   affinity_status {}                         → settings, table summary (which tools are registered), runner state, what the scan would run
//   affinity_run    {path, modality?, tools?}  → start a BACKGROUND job running the row's tools on ONE file (modality inferred from the extension when omitted; `tools` limits which); returns a job id
//   affinity_job    {job_id}                   → job state: running | done | failed, per-tool results, progress lines
//   (background scan)                          → ONLY when <data_dir>/tool_settings/affinity-runner.json has enabled:true AND a row/tool has autostart:"scan": for each watch dir
//                                                {dir, modality?} new files (path+mtime+size not seen before) are run through the `scan` tools, at most `max_per_tick` per tick,
//                                                `spacing_s` seconds between tool calls (quota protection). Defaults: enabled false, every table row autostart "none" — nothing runs unasked.
// Camera/microphone SOURCES are never auto-run (they are not in the table's tools). Per-device settings: { enabled:false, watch:[], interval_s:60, max_per_tick:2, spacing_s:5 }.
// Env: OZONE_AFFINITY_PORT (3287), OZONE_HOST, OZONE_ZSEI_DATA_DIR.
import { createServer } from "node:http";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { guardOk, internalTokenValue } from "../shared/guard.mjs";

const PORT = Number(process.env.OZONE_AFFINITY_PORT ?? 3287);
const HERE = path.dirname(fileURLToPath(import.meta.url));
const DATA = process.env.OZONE_ZSEI_DATA_DIR ?? path.join(HERE, "..", "..", "zsei_data");
const HOST = process.env.OZONE_HOST ?? "http://127.0.0.1:50051";
const DEFAULTS = { enabled: false, watch: [], interval_s: 60, max_per_tick: 2, spacing_s: 5 };
const MAX_B64 = 20 * 1024 * 1024;
const statePath = path.join(DATA, "affinity_runner_state.json");

const settings = () => { try { return { ...DEFAULTS, ...JSON.parse(fs.readFileSync(path.join(DATA, "tool_settings", "affinity-runner.json"), "utf8")) }; } catch { return { ...DEFAULTS }; } };
const loadState = () => { try { return JSON.parse(fs.readFileSync(statePath, "utf8")); } catch { return { done: {} }; } };
const saveState = (s) => { try { fs.mkdirSync(path.dirname(statePath), { recursive: true }); fs.writeFileSync(statePath, JSON.stringify(s)); } catch { /* best effort */ } };
const jobs = new Map();
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// node:http, not fetch: fetch (undici) cuts a request off after a 5-minute headers timeout, and a reviewed /mcp/call can legitimately wait longer for its jurisdiction
// review (found live: the second affinity job died with "fetch failed" while the review was pending). 30-minute ceiling.
function hostJson(route, body) {
  return new Promise((resolve, reject) => {
    const tok = internalTokenValue();
    const url = new URL(route, HOST);
    const payload = body ? JSON.stringify(body) : null;
    const req = http.request({ hostname: url.hostname, port: url.port, path: url.pathname, method: body ? "POST" : "GET", timeout: 30 * 60 * 1000,
      headers: { "content-type": "application/json", ...(payload ? { "content-length": Buffer.byteLength(payload) } : {}), ...(tok ? { "x-oz-internal": tok } : {}) } }, (res) => {
      const chunks = [];
      res.on("data", (c) => chunks.push(c));
      res.on("end", () => { try { resolve(JSON.parse(Buffer.concat(chunks).toString("utf8"))); } catch { resolve({}); } });
    });
    req.on("timeout", () => { req.destroy(new Error("host call timed out after 30 minutes")); });
    req.on("error", reject);
    if (payload) req.write(payload);
    req.end();
  });
}
async function table() { const j = await hostJson("/modality/affinity"); if (!j?.success) throw new Error(j?.error ?? "could not read /modality/affinity"); return j.table; }
const extOf = (p) => path.extname(p).slice(1).toLowerCase();
function rowFor(tbl, p, modality) {
  const e = extOf(p);
  return (tbl.rows ?? []).find((r) => (modality ? r.modality === modality : (r.extensions ?? []).includes(e)));
}
function fill(template, file) {
  const out = {};
  for (const [k, v] of Object.entries(template)) {
    if (v === "$path") out[k] = file;
    else if (v === "$basename") out[k] = path.basename(file);
    else if (v === "$base64") { if (fs.statSync(file).size > MAX_B64) throw new Error("file is over the 20 MB limit for base64 tools"); out[k] = fs.readFileSync(file).toString("base64"); }
    else out[k] = v;
  }
  return out;
}
async function runTools(file, row, { only, scanOnly, job }) {
  const results = [];
  for (const t of row.tools ?? []) {
    if (only && !only.includes(t.tool)) continue;
    if (scanOnly && t.autostart !== "scan") continue;
    if (!t.input) { results.push({ tool: t.tool, skipped: "no input template" }); continue; }
    if (!t.registered) { results.push({ tool: t.tool, skipped: "not registered on this installation" }); continue; }
    if (t.extensions && !t.extensions.includes(extOf(file))) { results.push({ tool: t.tool, skipped: `does not take .${extOf(file)} files` }); continue; }
    try {
      if (job) job.progress.push(`${new Date().toISOString()} calling ${t.tool}`);
      console.error(`[affinity-runner] calling ${t.tool} on ${path.basename(file)}`);
      const r = await hostJson("/mcp/call", { tool: t.tool, agent: "affinity-runner", input: fill(t.input, file), context: { source: "affinity-runner", modality: row.modality }, session_token: "" });
      const out = r?.output ?? r;
      results.push({ tool: t.tool, success: r?.success !== false && !r?.error, recorded_container_id: out?.recorded_container_id ?? out?.output?.recorded_container_id ?? null, error: r?.error ?? out?.error ?? null });
    } catch (e) { results.push({ tool: t.tool, success: false, error: String(e?.message ?? e).slice(0, 200) }); }
  }
  return results;
}
const fingerprint = (p) => { const st = fs.statSync(p); return `${p}|${st.mtimeMs}|${st.size}`; };

async function handle(tool, input) {
  if (tool === "affinity_status") {
    const tbl = await table().catch((e) => ({ error: String(e.message ?? e) }));
    const s = settings(), st = loadState();
    const scan = (tbl.rows ?? []).flatMap((r) => (r.tools ?? []).filter((t) => t.autostart === "scan").map((t) => `${r.modality}:${t.tool}`));
    return { success: true, output: { settings: s, processed_files: Object.keys(st.done).length, scan_tools: scan, would_scan: s.enabled && scan.length > 0 && s.watch.length > 0, rows: (tbl.rows ?? []).map((r) => ({ modality: r.modality, tools: r.tools.map((t) => `${t.tool}${t.registered ? "" : " (not registered)"}${t.autostart === "scan" ? " [scan]" : ""}`) })), table_error: tbl.error ?? null } };
  }
  if (tool === "affinity_run") {
    // ASYNCHRONOUS: each tool call goes through the host's jurisdiction review and can take minutes; the host's tool-call timeout would otherwise cut the caller off (found live:
    // the first synchronous version timed out while the inner calls waited). Returns a job id at once; poll `affinity_job`.
    const file = path.resolve(String(input.path ?? ""));
    if (!fs.existsSync(file) || !fs.statSync(file).isFile()) throw new Error("`path` must be an existing file");
    const tbl = await table();
    const row = rowFor(tbl, file, input.modality);
    if (!row) return { success: false, error: `no affinity row for ${input.modality ?? "." + extOf(file)} (extensions are listed per row in /modality/affinity)` };
    const id = `aj-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
    const job = { id, modality: row.modality, file: path.basename(file), state: "running", started_at: Date.now(), results: [], progress: [] };
    jobs.set(id, job);
    if (jobs.size > 50) jobs.delete(jobs.keys().next().value);
    (async () => {
      try {
        job.results = await runTools(file, row, { only: Array.isArray(input.tools) ? input.tools : null, scanOnly: false, job });
        job.state = "done";
      } catch (e) { job.state = "failed"; job.error = String(e?.message ?? e).slice(0, 200); }
      job.finished_at = Date.now();
      console.error(`[affinity-runner] job ${id} ${job.state}`);
    })();
    return { success: true, output: { job_id: id, modality: row.modality, file: job.file, note: "running in the background — poll affinity_job {job_id}; each tool call is metered and jurisdiction-reviewed" } };
  }
  if (tool === "affinity_job") {
    const job = jobs.get(String(input.job_id ?? ""));
    if (!job) return { success: false, error: "unknown job_id (jobs are kept in memory, the last 50)" };
    return { success: true, output: job };
  }
  return { success: false, error: "unknown affinity tool (affinity_status, affinity_run, affinity_job)" };
}

let busy = false;
async function scanTick() {
  const s = settings();
  if (busy || !s.enabled || !s.watch.length) return;
  busy = true;
  try {
    const tbl = await table();
    if (!(tbl.rows ?? []).some((r) => (r.tools ?? []).some((t) => t.autostart === "scan"))) return;   // nothing assigned to scan: do nothing
    const st = loadState();
    let ran = 0;
    for (const w of s.watch) {
      let names; try { names = fs.readdirSync(w.dir); } catch { continue; }
      for (const n of names) {
        if (ran >= Number(s.max_per_tick)) break;
        const f = path.join(w.dir, n);
        let isFile = false; try { isFile = fs.statSync(f).isFile(); } catch { /* gone */ }
        if (!isFile) continue;
        const row = rowFor(tbl, f, w.modality);
        if (!row) continue;
        const fp = fingerprint(f);
        if (st.done[fp]) continue;
        const results = await runTools(f, row, { only: null, scanOnly: true });
        st.done[fp] = { at: Date.now(), tools: results.map((r) => r.tool) };
        saveState(st); ran++;
        await sleep(Math.max(1, Number(s.spacing_s)) * 1000);
      }
    }
  } catch (e) { console.error("[affinity-runner] scan tick failed:", String(e?.message ?? e).slice(0, 200)); } finally { busy = false; }
}
let lastTick = 0;
setInterval(() => { if (Date.now() - lastTick >= Math.max(10, Number(settings().interval_s)) * 1000) { lastTick = Date.now(); scanTick(); } }, 5000).unref();

const reply = (res, code, body) => { res.writeHead(code, { "Content-Type": "application/json" }); res.end(JSON.stringify(body)); };
const server = createServer((req, res) => {
  if (!guardOk(req, res)) return;
  if (req.method === "GET" && (req.url ?? "").startsWith("/status")) { handle("affinity_status", {}).then((o) => reply(res, 200, o)).catch((e) => reply(res, 200, { success: false, error: String(e.message ?? e) })); return; }
  if (req.method !== "POST" || !(req.url ?? "").startsWith("/call")) { reply(res, 404, { error: "POST /call or GET /status" }); return; }
  const chunks = []; let size = 0;
  req.on("data", (c) => { size += c.length; if (size > 1024 * 1024) { req.destroy(); return; } chunks.push(c); });
  req.on("end", async () => {
    let tool = "", input = {};
    try { const b = JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}"); tool = String(b?.tool ?? ""); input = b?.input ?? {}; } catch { reply(res, 400, { success: false, error: "invalid JSON body" }); return; }
    try { reply(res, 200, await handle(tool, input)); } catch (e) { reply(res, 200, { success: false, error: e instanceof Error ? e.message : String(e) }); }
  });
});
server.on("error", (e) => console.error(e.code === "EADDRINUSE" ? `[affinity-runner] :${PORT} in use` : e));
server.listen(PORT, "127.0.0.1", () => console.error(`[affinity-runner] /call on 127.0.0.1:${PORT} — affinity_status, affinity_run (scan: ${settings().enabled ? "ENABLED" : "off"})`));
