// The CAD path: STEP --FreeCAD (headless)--> OBJ --viewer's own parser + topology--> compare with the STEP's exact volume. (FreeCAD AppImage starts slowly: ~1-2 min.)
// usage: node cad.test.mjs <file.step> [outDir]
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
const [step, outDir = path.join(os.tmpdir(), "ozone-cad-test")] = process.argv.slice(2);
fs.mkdirSync(outDir, { recursive: true });
const app = fs.readdirSync(path.join(os.homedir(), "Apps")).filter((n) => /^FreeCAD.*\.AppImage$/i.test(n)).map((n) => path.join(os.homedir(), "Apps", n)).sort().pop();
const obj = path.join(outDir, path.basename(step) + ".obj");
const t0 = Date.now();
const p = (await import("node:child_process")).spawnSync(app, ["--console", path.join(import.meta.dirname, "freecad_tessellate.py")], { env: { ...process.env, OZONE_CAD_FILE: step, OZONE_CAD_OUT: obj, OZONE_CAD_DEFLECTION: "0.005" }, stdio: "ignore", timeout: 600000, input: "" });
void p;
const truth = JSON.parse(fs.readFileSync(obj + ".json", "utf8"));
const { ObjByteParser } = await import("../../src/viewers/geom/meshModel.ts");
const { analyzeMesh } = await import("../../src/viewers/geom/meshTopology.ts");
const bp = new ObjByteParser(); bp.push(new Uint8Array(fs.readFileSync(obj))); const m = bp.finish(); const r = analyzeMesh(m);
console.log(`FreeCAD tessellation ${((Date.now() - t0) / 1000).toFixed(0)} s | ${truth.solids} solid(s), ${truth.brep_faces} B-rep faces → ${r.vertexCount} vertices, ${r.faceCount} triangles, ${m.groups?.length ?? 0} groups`);
console.log(`mesh: ${r.closed ? "watertight" : "OPEN"}, ${r.oriented ? "consistent winding" : "winding NOT consistent"}, volume ${r.volume?.toFixed(3)} | STEP exact volume ${truth.volume.toFixed(3)} | surface area mesh ${r.surfaceArea.toFixed(2)} vs exact ${truth.area.toFixed(2)}`);
const dv = r.volume != null ? Math.abs(r.volume - truth.volume) / truth.volume : NaN, da = Math.abs(r.surfaceArea - truth.area) / truth.area;
console.log(`volume error ${(dv * 100).toFixed(3)}% · area error ${(da * 100).toFixed(3)}%`);
process.exit(dv < 0.01 && da < 0.01 ? 0 : 1);
