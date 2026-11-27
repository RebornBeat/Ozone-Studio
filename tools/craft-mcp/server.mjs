// Ozone-Studio craft-study MCP — guide-derived studies for the modalities that have no dedicated tool yet (video, geospatial, dna, kinematics, control, network, thermal, … see STUDIES in
// craft_study.py). READ-ONLY on local files (path validated by extension, size-capped); fixed argv; numpy via the Ears venv python (OZONE_CRAFT_PYTHON). Every study is RECORDED into the graph through
// tools/shared/study_record.mjs (`record:false` disables). Sources, what each guide did NOT cover and what is NOT computed are in each studies/*.py header and in
// docs/MODALITY_CRAFT_KNOWLEDGE_CAPTURE_2026-11-18.md.
//   craft_modalities {}                 → the modalities this tool can study and the file types each accepts
//   craft_study {modality, path}        → run that modality's study on a local file
// Env: OZONE_CRAFT_PORT (3288; 3287 is the affinity runner), OZONE_CRAFT_PYTHON (default ~/ozone-models/ears/ears-venv/bin/python).
import { createServer } from "node:http";
import { execFile } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { guardOk } from "../shared/guard.mjs";
import { recordStudy } from "../shared/study_record.mjs";
import { assertFitsInMemory } from "../shared/mem_guard.mjs";

const PORT = Number(process.env.OZONE_CRAFT_PORT ?? 3288);
const HERE = path.dirname(fileURLToPath(import.meta.url));
const PY = process.env.OZONE_CRAFT_PYTHON ?? path.join(os.homedir(), "ozone-models", "ears", "ears-venv", "bin", "python");
const TOOLS = ["craft_modalities", "craft_study"];
// modality -> accepted extensions, graph modality for the record
const MODS = {
  video: { ext: [".mp4", ".mkv", ".webm", ".mov", ".avi", ".m4v"], graph: "image" },
  geospatial: { ext: [".geojson", ".json", ".gpx"], graph: "structured" },
  dna: { ext: [".fa", ".fasta", ".fna", ".txt"], graph: "structured" },
  kinematics: { ext: [".urdf", ".json"], graph: "structured" },
  control: { ext: [".json"], graph: "structured" },
  control_io: { ext: [".npz"], graph: "structured" },
  network: { ext: [".csv", ".json", ".txt", ".gml"], graph: "structured" },
  thermal: { ext: [".csv", ".npy"], graph: "image" },
  radar: { ext: [".npz"], graph: "structured" },
  sonar: { ext: [".npz"], graph: "audio" },
  imu: { ext: [".csv", ".npz"], graph: "structured" },
  eeg: { ext: [".csv", ".npz"], graph: "structured" },
  eeg_spectral: { ext: [".npy"], graph: "structured" },
  haptic: { ext: [".npz"], graph: "structured" },
  chemistry: { ext: [".xyz"], graph: "structured" },
  proteomics: { ext: [".fa", ".fasta", ".faa"], graph: "structured" },
  depth: { ext: [".csv", ".npy"], graph: "image" },
  hyperspectral: { ext: [".npz"], graph: "image" },
  electromagnetic: { ext: [".csv"], graph: "structured" },
  tolerance: { ext: [".json"], graph: "structured" },
};
Object.assign(MODS, JSON.parse(fs.existsSync(path.join(HERE, "modalities.extra.json")) ? fs.readFileSync(path.join(HERE, "modalities.extra.json"), "utf8") : "{}"));

const run = (args, timeout = 300000) => new Promise((res) => execFile(PY, args, { timeout, encoding: "utf8", maxBuffer: Infinity /* 2026-11-27: no fixed output cap (a large output failed the call) */ }, (e, so, se) => res({ ok: !e, out: String(so ?? ""), err: String(se ?? e?.message ?? "").slice(-300) })));
function facts(o, depth = 0, prefix = "") {
  // readable sentences from a study result: scalar facts and short nested ones (no raw arrays of numbers)
  const out = [];
  for (const [k, v] of Object.entries(o ?? {})) {
    if (k === "not_computed") continue;
    if (v == null) continue;
    if (["string", "number", "boolean"].includes(typeof v)) out.push(`${prefix}${k.replace(/_/g, " ")}: ${v}`);
    else if (!Array.isArray(v) && typeof v === "object" && depth < 1) out.push(...facts(v, depth + 1, `${prefix}${k.replace(/_/g, " ")} / `));
    else if (Array.isArray(v) && v.length <= 8 && v.every((x) => ["string", "number"].includes(typeof x))) out.push(`${prefix}${k.replace(/_/g, " ")}: ${v.join(", ")}`);
  }
  return out;
}
async function handle(tool, input) {
  if (tool === "craft_modalities") return { success: true, output: { python: PY, python_present: fs.existsSync(PY), modalities: Object.fromEntries(Object.entries(MODS).map(([k, v]) => [k, v.ext])) } };
  if (tool !== "craft_study") return { success: false, error: `unknown craft tool '${tool}' (${TOOLS.join(", ")})` };
  const mod = String(input.modality ?? "");
  const spec = MODS[mod];
  if (!spec) return { success: false, error: `unknown modality '${mod}' (${Object.keys(MODS).join(", ")})` };
  const abs = path.resolve(String(input.path ?? ""));
  if (!spec.ext.includes(path.extname(abs).toLowerCase()) || !fs.existsSync(abs) || !fs.statSync(abs).isFile()) throw new Error(`\`path\` must be an existing ${mod} file (${spec.ext.join(" ")})`);
  assertFitsInMemory(fs.statSync(abs).size, "craft_study");   // 2026-11-27: was a fixed 512 MB refusal
  const r = await run([path.join(HERE, "craft_study.py"), mod, abs]);
  const line = r.out.split("\n").reverse().find((l) => l.trim().startsWith("{"));
  if (!line) return { success: false, error: `study produced no result: ${r.err}` };
  const o = JSON.parse(line);
  let rec = null;
  if (input.record !== false) rec = await recordStudy({ modality: spec.graph, kind: `${mod}_study`, subject: path.basename(abs), summary: [`${mod} study of ${path.basename(abs)}.`, ...facts(o).slice(0, 11)], metrics: o });
  return { success: true, output: o, recorded_container_id: rec?.id ?? null };
}
const reply = (res, code, body) => { res.writeHead(code, { "Content-Type": "application/json" }); res.end(JSON.stringify(body)); };
const server = createServer((req, res) => {
  if (!guardOk(req, res)) return;
  if (req.method === "GET" && (req.url ?? "").startsWith("/status")) { handle("craft_modalities", {}).then((o) => reply(res, 200, o)); return; }
  if (req.method !== "POST" || !(req.url ?? "").startsWith("/call")) { reply(res, 404, { error: "POST /call or GET /status" }); return; }
  const chunks = []; let size = 0;
  req.on("data", (c) => { size += c.length; if (size > 1024 * 1024) { req.destroy(); return; } chunks.push(c); });
  req.on("end", async () => {
    let tool = "", input = {};
    try { const b = JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}"); tool = String(b?.tool ?? ""); input = b?.input ?? {}; } catch { reply(res, 400, { success: false, error: "invalid JSON body" }); return; }
    try { reply(res, 200, await handle(tool, input)); } catch (e) { reply(res, 200, { success: false, error: e instanceof Error ? e.message : String(e) }); }
  });
});
server.on("error", (e) => console.error(e.code === "EADDRINUSE" ? `[craft-mcp] :${PORT} in use` : e));
server.listen(PORT, "127.0.0.1", () => console.error(`[craft-mcp] /call on 127.0.0.1:${PORT} — ${TOOLS.join(", ")} — modalities: ${Object.keys(MODS).join(", ")}`));
