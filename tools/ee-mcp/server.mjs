// Ozone-Studio Electrical-engineering MCP — KiCad (open source) as a TOOL: ERC, DRC and a guide-derived PCB study. READ-ONLY on the user's project: every call works on a COPY
// in a private temp dir, so no lock/report/backup files appear next to the user's files. Fixed argv; only .kicad_sch / .kicad_pcb paths that exist are accepted.
//   ee_status    {}            → KiCad AppImage found? version
//   ee_erc       {path}        → kicad-cli sch erc on a copy of a .kicad_sch → violation list summary
//   ee_drc       {path}        → kicad-cli pcb drc on a copy of a .kicad_pcb → violations + unconnected items
//   ee_pcb_study {path}        → tools/ee-mcp/pcb_study.py (layers, track widths, via count, right-angle vs 45° corners, ground plane, 100 nF decoupling distances) — see that file for sources
// Env: OZONE_EE_PORT (3285), OZONE_KICAD_APPIMAGE (default: newest ~/Apps/kicad-*.AppImage).
import { createServer } from "node:http";
import { execFile } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { guardOk } from "../shared/guard.mjs";
import { recordStudy, summaries } from "../shared/study_record.mjs";
import { assertFitsInMemory } from "../shared/mem_guard.mjs";

const PORT = Number(process.env.OZONE_EE_PORT ?? 3285);
const HERE = path.dirname(fileURLToPath(import.meta.url));
const TOOLS = ["ee_status", "ee_erc", "ee_drc", "ee_pcb_study"];
function kicad() {
  if (process.env.OZONE_KICAD_APPIMAGE) return process.env.OZONE_KICAD_APPIMAGE;
  const dir = path.join(os.homedir(), "Apps");
  try { return fs.readdirSync(dir).filter((n) => /^kicad.*\.AppImage$/i.test(n)).map((n) => path.join(dir, n)).sort().pop() ?? null; } catch { return null; }
}
const run = (cmd, args, timeout = 240000, cwd) => new Promise((res) => execFile(cmd, args, { timeout, cwd, encoding: "utf8", maxBuffer: Infinity /* 2026-11-27: no fixed output cap (a large output failed the call) */ }, (e, so, se) => res({ ok: !e, out: String(so ?? ""), err: String(se ?? e?.message ?? "").slice(0, 300) })));
function checkFile(p, ext) {
  const abs = path.resolve(String(p ?? ""));
  if (!abs.toLowerCase().endsWith(ext) || !fs.existsSync(abs) || !fs.statSync(abs).isFile()) throw new Error(`\`path\` must be an existing ${ext} file`);
  assertFitsInMemory(fs.statSync(abs).size, "ee-mcp");   // 2026-11-27: was a fixed 64 MB refusal
  return abs;
}
function workCopy(abs) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "ozone-ee-"));
  const dst = path.join(dir, path.basename(abs));
  fs.copyFileSync(abs, dst);
  const pro = abs.replace(/\.kicad_(sch|pcb)$/i, ".kicad_pro");   // the project file carries the rule settings — copy it too when present
  if (fs.existsSync(pro)) fs.copyFileSync(pro, path.join(dir, path.basename(pro)));
  return { dir, dst };
}
async function handle(tool, input) {
  const k = kicad();
  switch (tool) {
    case "ee_status": {
      if (!k) return { success: true, output: { kicad: null, note: "no KiCad AppImage found in ~/Apps (set OZONE_KICAD_APPIMAGE)", pcb_study: fs.existsSync(path.join(HERE, "pcb_study.py")) } };
      const v = await run(k, ["kicad-cli", "version"], 60000);
      return { success: true, output: { kicad: k, version: v.out.trim() || null, pcb_study: true } };
    }
    case "ee_erc": case "ee_drc": {
      if (!k) return { success: false, error: "KiCad is not installed (no AppImage in ~/Apps)" };
      const erc = tool === "ee_erc";
      const abs = checkFile(input.path, erc ? ".kicad_sch" : ".kicad_pcb");
      const { dir, dst } = workCopy(abs);
      try {
        const out = path.join(dir, "report.json");
        const r = await run(k, ["kicad-cli", erc ? "sch" : "pcb", erc ? "erc" : "drc", "--format", "json", "--severity-all", "-o", out, dst], 280000, dir);
        if (!fs.existsSync(out)) return { success: false, error: `kicad-cli produced no report: ${r.err}` };
        const rep = JSON.parse(fs.readFileSync(out, "utf8"));
        if (erc) {
          const v = (rep.sheets ?? []).flatMap((s) => s.violations ?? []);
          const by = {}; for (const x of v) by[x.type] = (by[x.type] ?? 0) + 1;
          const o = { violations: v.length, by_type: by, sample: v.slice(0, 10).map((x) => ({ type: x.type, severity: x.severity, text: x.description })) };
          const rec = input.record === false ? null : await recordStudy({ modality: "electronics", kind: "erc", subject: path.basename(abs), summary: summaries.rules("ERC", o), metrics: { violations: o.violations, by_type: by } });
          return { success: true, output: o, recorded_container_id: rec?.id ?? null };
        }
        const v = rep.violations ?? []; const by = {}; for (const x of v) by[x.type] = (by[x.type] ?? 0) + 1;
        const o = { violations: v.length, by_type: by, unconnected_items: (rep.unconnected_items ?? []).length, schematic_parity: (rep.schematic_parity ?? []).length, sample: v.slice(0, 10).map((x) => ({ type: x.type, severity: x.severity, text: x.description })) };
        const rec = input.record === false ? null : await recordStudy({ modality: "electronics", kind: "drc", subject: path.basename(abs), summary: summaries.rules("DRC", o), metrics: { violations: o.violations, by_type: by, unconnected_items: o.unconnected_items } });
        return { success: true, output: o, recorded_container_id: rec?.id ?? null };
      } finally { fs.rmSync(dir, { recursive: true, force: true }); }
    }
    case "ee_pcb_study": {
      const abs = checkFile(input.path, ".kicad_pcb");
      const r = await run("python3", ["-I", path.join(HERE, "pcb_study.py"), abs], 60000);
      if (!r.ok) return { success: false, error: r.err || "pcb_study failed" };
      const o = JSON.parse(r.out);
      const rec = input.record === false ? null : await recordStudy({ modality: "electronics", kind: "pcb_study", subject: path.basename(abs), summary: summaries.pcb(o), metrics: o });
      return { success: true, output: o, recorded_container_id: rec?.id ?? null };
    }
    default: return { success: false, error: `unknown ee tool '${tool}' (${TOOLS.join(", ")})` };
  }
}
const reply = (res, code, body) => { res.writeHead(code, { "Content-Type": "application/json" }); res.end(JSON.stringify(body)); };
const server = createServer((req, res) => {
  if (!guardOk(req, res)) return;
  if (req.method === "GET" && (req.url ?? "").startsWith("/status")) { handle("ee_status", {}).then((o) => reply(res, 200, o)); return; }
  if (req.method !== "POST" || !(req.url ?? "").startsWith("/call")) { reply(res, 404, { error: "POST /call or GET /status" }); return; }
  const chunks = []; let size = 0;
  req.on("data", (c) => { size += c.length; if (size > 1024 * 1024) { req.destroy(); return; } chunks.push(c); });
  req.on("end", async () => {
    let tool = "", input = {};
    try { const b = JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}"); tool = String(b?.tool ?? ""); input = b?.input ?? {}; } catch { reply(res, 400, { success: false, error: "invalid JSON body" }); return; }
    try { reply(res, 200, await handle(tool, input)); } catch (e) { reply(res, 200, { success: false, error: e instanceof Error ? e.message : String(e) }); }
  });
});
server.on("error", (e) => console.error(e.code === "EADDRINUSE" ? `[ee-mcp] :${PORT} in use` : e));
server.listen(PORT, "127.0.0.1", () => console.error(`[ee-mcp] /call on 127.0.0.1:${PORT} — ${TOOLS.join(", ")}`));
