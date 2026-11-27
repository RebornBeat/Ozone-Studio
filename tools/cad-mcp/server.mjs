// Ozone-Studio CAD MCP — FreeCAD (open source) as a TOOL: guide-derived study of a CAD file (sketch constraint state, solid properties). READ-ONLY: works on a COPY in a temp dir.
//   cad_status {}          → FreeCAD AppImage found?
//   cad_study  {path}      → tools/cad-mcp/freecad_study.py run inside FreeCAD on a .FCStd / .step / .stp / .iges / .brep: per sketch (geometry, geometric vs dimensional constraints,
//                            fully constrained?, conflicting/redundant), per solid (volume, area, faces by surface type, validity, bbox, closed shell). Startup is SLOW (AppImage, ~1-2 min under load).
// Env: OZONE_CAD_PORT (3286), OZONE_FREECAD_APPIMAGE (default: newest ~/Apps/FreeCAD*.AppImage).
import { createServer } from "node:http";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { guardOk } from "../shared/guard.mjs";
import { recordStudy, summaries } from "../shared/study_record.mjs";
import { recordGraph } from "../shared/graph_record.mjs";
import { execFile } from "node:child_process";
import { assertFitsInMemory } from "../shared/mem_guard.mjs";

const PORT = Number(process.env.OZONE_CAD_PORT ?? 3286);
const HERE = path.dirname(fileURLToPath(import.meta.url));
const TOOLS = ["cad_status", "cad_study", "mesh_study", "cad_graph", "cad_tessellate"];
const MESH_EXT = [".obj", ".stl", ".ply", ".gltf", ".glb"];
const THREED = process.env.OZONE_THREED_PIPELINE ?? path.join(HERE, "..", "..", "target", "pipelines", "release", "3D");
const EXT = [".fcstd", ".step", ".stp", ".iges", ".igs", ".brep", ".brp"];   // 2026-11-26: .brp (OCC text BRep) — the same Part.read path as .brep
function freecad() {
  if (process.env.OZONE_FREECAD_APPIMAGE) return process.env.OZONE_FREECAD_APPIMAGE;
  const dir = path.join(os.homedir(), "Apps");
  try { return fs.readdirSync(dir).filter((n) => /^FreeCAD.*\.AppImage$/i.test(n)).map((n) => path.join(dir, n)).sort().pop() ?? null; } catch { return null; }
}
function runFreecad(app, env, script = "freecad_study.py") {
  return new Promise((resolve) => {
    const child = spawn(app, ["--console", path.join(HERE, script)], { env: { ...process.env, ...env }, stdio: ["ignore", "ignore", "ignore"] });
    const t = setTimeout(() => child.kill("SIGKILL"), 600000);
    child.on("close", () => { clearTimeout(t); resolve(); });
    child.on("error", () => { clearTimeout(t); resolve(); });
  });
}
async function handle(tool, input) {
  const app = freecad();
  if (tool === "cad_status") return { success: true, output: { freecad: app, note: app ? "FreeCAD runs headless through its AppImage; startup is slow" : "no FreeCAD AppImage found in ~/Apps (set OZONE_FREECAD_APPIMAGE)" } };
  if (tool === "mesh_study") {
    // 3D modality (pipeline 109) StudyMesh on a mesh file — read-only; the pipeline reads the file itself
    const abs = path.resolve(String(input.path ?? ""));
    if (!MESH_EXT.includes(path.extname(abs).toLowerCase()) || !fs.existsSync(abs) || !fs.statSync(abs).isFile()) throw new Error(`\`path\` must be an existing mesh file (${MESH_EXT.join(" ")})`);
    if (!fs.existsSync(THREED)) return { success: false, error: `the 3D pipeline binary is missing (${THREED})` };
    const stdout = await new Promise((resolve, reject) => execFile(THREED, ["--input", JSON.stringify({ type: "StudyMesh", data: { FromFile: { file_path: abs, object_name: null } } })], { timeout: 120000, maxBuffer: Infinity /* 2026-11-27: no fixed output cap (a large output failed the call) */, encoding: "utf8" }, (e, so) => (so ? resolve(so) : reject(e ?? new Error("no output")))));
    const r = JSON.parse(stdout);
    if (!r.success) return { success: false, error: r.error ?? "StudyMesh failed" };
    const studies = r.query_result;
    const ids = [];
    if (input.record !== false) for (const m of studies) ids.push((await recordStudy({ modality: "3d", kind: "mesh_study", subject: `${path.basename(abs)} / ${m.name}`, summary: summaries.mesh(m), metrics: m })).id);
    return { success: true, output: { studies }, recorded_container_ids: ids };
  }
  if (tool === "cad_tessellate") {
    // CAD -> MESH bridge (freecad_tessellate.py): exact B-rep tessellated to OBJ so mesh_study can study it; optional mesh_study of each result. (edit-phase 2026-11-22, untested)
    if (!app) return { success: false, error: "FreeCAD is not installed (no AppImage in ~/Apps)" };
    const abs = path.resolve(String(input.path ?? ""));
    if (!EXT.includes(path.extname(abs).toLowerCase()) || !fs.existsSync(abs) || !fs.statSync(abs).isFile()) throw new Error(`\`path\` must be an existing CAD file (${EXT.join(" ")})`);
    const defl = Number(input.deflection ?? 0.1); if (!(defl > 0)) throw new Error("`deflection` must be > 0");
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "ozone-cadt-"));
    const objDir = input.out_dir ? path.resolve(String(input.out_dir)) : path.join(os.homedir(), "ozone-data", "derived", "cad_tessellate");
    fs.mkdirSync(objDir, { recursive: true });
    try {
      const dst = path.join(dir, path.basename(abs)); fs.copyFileSync(abs, dst); const out = path.join(dir, "out.json");
      await runFreecad(app, { OZONE_CAD_FILE: dst, OZONE_CAD_OUT: out, OZONE_CAD_OBJ_DIR: objDir, OZONE_CAD_DEFLECTION: String(defl), HOME: process.env.HOME }, "freecad_tessellate.py");
      if (!fs.existsSync(out)) return { success: false, error: "FreeCAD produced no tessellation (timed out or crashed)" };
      const r = JSON.parse(fs.readFileSync(out, "utf8")); if (!r.success) return r;
      if (input.study) for (const m of r.output.meshes) { try { m.mesh_study = (await handle("mesh_study", { path: m.obj, record: input.record })).output; } catch (e) { m.mesh_study_error = String(e.message ?? e); } }
      return r;
    } finally { fs.rmSync(dir, { recursive: true, force: true }); }
  }
  if (tool === "cad_graph") {
    // CAD GRAPH (freecad_graph.py): the document's dependency graph (sketch -> feature -> body, constraints, geometry) for .FCStd, the B-rep face adjacency graph for STEP / IGES / BREP
    if (!app) return { success: false, error: "FreeCAD is not installed (no AppImage in ~/Apps)" };
    const abs = path.resolve(String(input.path ?? ""));
    if (!EXT.includes(path.extname(abs).toLowerCase()) || !fs.existsSync(abs) || !fs.statSync(abs).isFile()) throw new Error(`\`path\` must be an existing CAD file (${EXT.join(" ")})`);
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "ozone-cadg-"));
    try {
      const dst = path.join(dir, path.basename(abs)); fs.copyFileSync(abs, dst); const out = path.join(dir, "out.json");
      await runFreecad(app, { OZONE_CAD_FILE: dst, OZONE_CAD_OUT: out, HOME: process.env.HOME }, "freecad_graph.py");
      if (!fs.existsSync(out)) return { success: false, error: "FreeCAD produced no graph (timed out or crashed)" };
      const r = JSON.parse(fs.readFileSync(out, "utf8")); if (!r.success) return r;
      const g = r.output; const res = { nodes: g.nodes.length, edges: g.edges.length, summary: g.summary };
      if (input.record !== false) { const rec = await recordGraph({ modality: "cad", kind: "cad_graph", subject: path.basename(abs), nodes: g.nodes, edges: g.edges, summary: g.summary, analysis: g.analysis, entry_points: g.analysis?.entry_points }); res.recorded_container_id = rec.id; res.graph_file = rec.file ?? null; if (!rec.id) res.record_note = rec.reason; }
      return { success: true, output: res };
    } finally { fs.rmSync(dir, { recursive: true, force: true }); }
  }
  if (tool !== "cad_study") return { success: false, error: `unknown cad tool '${tool}' (${TOOLS.join(", ")})` };
  if (!app) return { success: false, error: "FreeCAD is not installed (no AppImage in ~/Apps)" };
  const abs = path.resolve(String(input.path ?? ""));
  if (!EXT.includes(path.extname(abs).toLowerCase()) || !fs.existsSync(abs) || !fs.statSync(abs).isFile()) throw new Error(`\`path\` must be an existing CAD file (${EXT.join(" ")})`);
  assertFitsInMemory(fs.statSync(abs).size, "cad_study");   // 2026-11-27: was a fixed 256 MB refusal
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "ozone-cad-"));
  try {
    const dst = path.join(dir, path.basename(abs)); fs.copyFileSync(abs, dst);
    const out = path.join(dir, "out.json");
    await runFreecad(app, { OZONE_CAD_FILE: dst, OZONE_CAD_OUT: out, HOME: process.env.HOME });
    if (!fs.existsSync(out)) return { success: false, error: "FreeCAD produced no result (timed out or crashed)" };
    const r = JSON.parse(fs.readFileSync(out, "utf8"));
    if (r.success && input.record !== false) { const rec = await recordStudy({ modality: "cad", kind: "cad_study", subject: path.basename(abs), summary: summaries.cad(r.output), metrics: r.output }); r.recorded_container_id = rec.id ?? null; }
    return r;
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
}
const reply = (res, code, body) => { res.writeHead(code, { "Content-Type": "application/json" }); res.end(JSON.stringify(body)); };
const server = createServer((req, res) => {
  if (!guardOk(req, res)) return;
  if (req.method === "GET" && (req.url ?? "").startsWith("/status")) { handle("cad_status", {}).then((o) => reply(res, 200, o)); return; }
  if (req.method !== "POST" || !(req.url ?? "").startsWith("/call")) { reply(res, 404, { error: "POST /call or GET /status" }); return; }
  const chunks = []; let size = 0;
  req.on("data", (c) => { size += c.length; if (size > 1024 * 1024) { req.destroy(); return; } chunks.push(c); });
  req.on("end", async () => {
    let tool = "", input = {};
    try { const b = JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}"); tool = String(b?.tool ?? ""); input = b?.input ?? {}; } catch { reply(res, 400, { success: false, error: "invalid JSON body" }); return; }
    try { reply(res, 200, await handle(tool, input)); } catch (e) { reply(res, 200, { success: false, error: e instanceof Error ? e.message : String(e) }); }
  });
});
server.on("error", (e) => console.error(e.code === "EADDRINUSE" ? `[cad-mcp] :${PORT} in use` : e));
server.listen(PORT, "127.0.0.1", () => console.error(`[cad-mcp] /call on 127.0.0.1:${PORT} — ${TOOLS.join(", ")}`));
