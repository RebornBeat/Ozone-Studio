// Viewer-side mesh parsing + topology, cross-checked against the 3D PIPELINE's own StudyMesh on the SAME files.
// Run:  node --experimental-strip-types ui/tests/viewers/mesh.test.ts      (needs `blender` and target/pipelines/release/3D; the cross-check is skipped, loudly, when they are absent)
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parseMeshBuffer, parseObjText, parseStl, parsePly, parseGltf, ObjAccumulator, ObjByteParser } from "../../src/viewers/geom/meshModel.ts";
import { analyzeMesh, triangulate } from "../../src/viewers/geom/meshTopology.ts";

let passed = 0;
const t = (name: string, fn: () => void) => { fn(); passed++; console.log("ok -", name); };

// ── known-answer unit cases ──
const CUBE = `v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv 0 0 1\nv 1 0 1\nv 1 1 1\nv 0 1 1\nf 1 4 3 2\nf 5 6 7 8\nf 1 2 6 5\nf 3 4 8 7\nf 2 3 7 6\nf 4 1 5 8\n`;
t("cube: 6 quads, watertight, oriented, symmetric, volume 1", () => {
  const m = parseObjText(CUBE); const r = analyzeMesh(m);
  assert.equal(r.faceCount, 6); assert.equal(r.quadFaces, 6); assert.ok(r.closed && r.oriented);
  assert.equal(r.boundaryEdges.length, 0); assert.ok(r.symmetry.every((s) => s > 0.99)); assert.ok(Math.abs((r.volume ?? 0) - 1) < 1e-9);
  assert.equal(triangulate(m).length, 12 * 3);
});
t("OBJ streamed in awkward slices equals the whole-string parse (lines split across slices)", () => {
  const acc = new ObjAccumulator();
  for (let i = 0; i < CUBE.length; i += 7) acc.push(CUBE.slice(i, i + 7));
  const a = acc.finish(), b = parseObjText(CUBE);
  assert.deepEqual(Array.from(a.faceIndex), Array.from(b.faceIndex)); assert.deepEqual(Array.from(a.positions), Array.from(b.positions));
});
t("byte-level OBJ parser == the string parser (positions bit-identical, faces, UVs) on awkward input", () => {
  const text = "# c\r\nv 1.5 -2.25e1 3\nv 0.1 0.2 0.30000000000000004\nv  -0.0 +4 5.\nv 1e-3 2E+2 1234567890123456789\nvt 0.5 .25\nvt 1 1\nvt 0 1\nvn 0 0 1\nf 1/1/1 2/2/1 3/3/1\nf -4 -3 -2 -1\no named\nf 1//1 2//1 3//1\n";
  const a = parseObjText(text);
  const bp = new ObjByteParser(); const bytes = new TextEncoder().encode(text);
  for (let i = 0; i < bytes.length; i += 5) bp.push(bytes.subarray(i, i + 5)); // 5-byte slices: lines split everywhere
  const b = bp.finish();
  assert.equal(b.positions.length, a.positions.length);
  for (let i = 0; i < a.positions.length; i++) assert.ok(Object.is(a.positions[i], b.positions[i]) || (a.positions[i] === b.positions[i]), `position ${i}: ${a.positions[i]} vs ${b.positions[i]}`);
  assert.deepEqual(Array.from(b.faceIndex), Array.from(a.faceIndex)); assert.deepEqual(Array.from(b.faceStart), Array.from(a.faceStart));
  assert.deepEqual(Array.from(b.cornerUV ?? []), Array.from(a.cornerUV ?? [])); assert.equal(b.name, a.name);
});
t("OBJ keeps its structure: objects/groups, material runs, line and point elements (relationships are data)", () => {
  const text = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv 2 0 0\nv 2 1 0\no left\nusemtl red\nf 1 2 3 4\no right\nusemtl blue\nf 2 5 6 3\nl 1 2 3\np 4\n";
  const bp = new ObjByteParser(); bp.push(new TextEncoder().encode(text)); const m = bp.finish();
  assert.deepEqual(m.groups, [{ name: "left", faceStart: 0, faceEnd: 1 }, { name: "right", faceStart: 1, faceEnd: 2 }]);
  assert.deepEqual(m.materialRuns, [{ name: "red", faceStart: 0 }, { name: "blue", faceStart: 1 }]);
  assert.deepEqual(Array.from(m.lineIndex ?? []), [0, 1, 1, 2]); assert.deepEqual(Array.from(m.pointIndex ?? []), [3]);
});
t("glTF: triangle strip + fan become triangles, line and point primitives are kept (not skipped)", () => {
  const pos = new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 1, 0]); const bin = new Uint8Array(pos.buffer.slice(0));
  const prim = (mode: number) => ({ attributes: { POSITION: 0 }, mode });
  const g = { asset: { version: "2.0" }, scenes: [{ nodes: [0, 1, 2, 3] }], scene: 0,
    nodes: [{ mesh: 0, name: "strip" }, { mesh: 1, name: "fan" }, { mesh: 2, name: "lines" }, { mesh: 3, name: "pts" }],
    meshes: [{ primitives: [prim(5)] }, { primitives: [prim(6)] }, { primitives: [prim(1)] }, { primitives: [prim(0)] }],
    buffers: [{ byteLength: bin.length, uri: "data:application/octet-stream;base64," + Buffer.from(bin).toString("base64") }],
    bufferViews: [{ buffer: 0, byteOffset: 0, byteLength: 48 }], accessors: [{ bufferView: 0, componentType: 5126, count: 4, type: "VEC3" }] };
  const m = parseGltf(new TextEncoder().encode(JSON.stringify(g)).buffer as ArrayBuffer);
  assert.equal(m.faceStart.length - 1, 4, "2 strip triangles + 2 fan triangles"); assert.equal((m.lineIndex?.length ?? 0), 4); assert.equal((m.pointIndex?.length ?? 0), 4);
  assert.deepEqual(m.groups?.map((x) => x.name), ["strip#0", "fan#0"]); assert.ok(!m.notes.some((n) => /skipped/.test(n)), "nothing is skipped silently");
});
t("symmetry is exact over every vertex (no sampling) and unreferenced vertices are ignored", () => {
  // 30 000-vertex strip, mirror-symmetric in x except one moved vertex; plus 5 stray vertices no face uses
  let s2 = ""; const n = 30000; for (let i = 0; i < n; i++) s2 += `v ${i} ${(i % 7)} 0\n`;
  for (let i = 0; i < 5; i++) s2 += `v ${1e6 + i} 0 0\n`;
  for (let i = 0; i + 2 < n; i += 3) s2 += `f ${i + 1} ${i + 2} ${i + 3}\n`;
  const bp = new ObjByteParser(); bp.push(new TextEncoder().encode(s2)); const r = analyzeMesh(bp.finish());
  assert.equal(r.unreferencedVertices, 5); assert.equal(r.symmetrySampled, n, "all referenced vertices tested, not a 20 000 sample");
  assert.ok(Math.abs(r.dimensions[0] - (n - 1)) < 1e-9, "stray vertices do not stretch the bounding box");
});
t("negative OBJ indices and v/vt/vn corners parse", () => {
  const m = parseObjText("v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\nvn 0 0 1\nf -3/1/1 -2/2/1 -1/3/1\n");
  assert.equal(m.faceStart.length - 1, 1); assert.deepEqual(Array.from(m.faceIndex), [0, 1, 2]); assert.ok(m.cornerUV && m.cornerUV.length === 6);
});
t("open grid is not closed and reports its boundary", () => {
  let s = ""; const n = 5; for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) s += `v ${x} ${y} 0\n`;
  for (let y = 0; y < n - 1; y++) for (let x = 0; x < n - 1; x++) { const a = y * n + x + 1; s += `f ${a} ${a + 1} ${a + n + 1} ${a + n}\n`; }
  const r = analyzeMesh(parseObjText(s));
  assert.ok(!r.closed); assert.equal(r.boundaryEdges.length / 2, 16); assert.equal(r.nonManifoldEdges.length, 0);
});
t("non-manifold edge (3 faces on one edge) is reported", () => {
  const r = analyzeMesh(parseObjText("v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 -1 0\nv 0 0 1\nf 1 2 3\nf 1 2 4\nf 1 2 5\n"));
  assert.equal(r.nonManifoldEdges.length / 2, 1);
});
t("binary STL: weld + count, and ascii STL gives the same mesh", () => {
  const tris = [[0, 0, 0, 1, 0, 0, 0, 1, 0], [1, 0, 0, 1, 1, 0, 0, 1, 0]];
  const b = new ArrayBuffer(84 + 50 * 2); const dv = new DataView(b); dv.setUint32(80, 2, true);
  tris.forEach((tr, i) => tr.forEach((v, k) => dv.setFloat32(84 + i * 50 + 12 + k * 4, v, true)));
  const mb = parseStl(b); assert.equal(mb.positions.length / 3, 4); assert.equal(mb.faceStart.length - 1, 2);
  const txt = tris.map((tr) => `facet normal 0 0 1\n outer loop\n${[0, 1, 2].map((k) => ` vertex ${tr[k * 3]} ${tr[k * 3 + 1]} ${tr[k * 3 + 2]}`).join("\n")}\n endloop\nendfacet`).join("\n");
  const ma = parseStl(new TextEncoder().encode(`solid x\n${txt}\nendsolid`).buffer as ArrayBuffer);
  assert.equal(ma.positions.length / 3, 4); assert.deepEqual(Array.from(ma.faceIndex), Array.from(mb.faceIndex));
});
t("ascii PLY with a quad parses", () => {
  const m = parsePly(new TextEncoder().encode("ply\nformat ascii 1.0\nelement vertex 4\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n0 0 0\n1 0 0\n1 1 0\n0 1 0\n4 0 1 2 3\n").buffer as ArrayBuffer);
  assert.equal(m.positions.length / 3, 4); assert.equal(m.faceIndex.length, 4);
});
t("embedded-buffer glTF triangle (with a node translation) parses", () => {
  const pos = new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]); const idx = new Uint16Array([0, 1, 2]);
  const bin = new Uint8Array(pos.byteLength + idx.byteLength + 2); bin.set(new Uint8Array(pos.buffer), 0); bin.set(new Uint8Array(idx.buffer), pos.byteLength);
  const g = { asset: { version: "2.0" }, scene: 0, scenes: [{ nodes: [0] }], nodes: [{ mesh: 0, translation: [10, 0, 0] }], meshes: [{ primitives: [{ attributes: { POSITION: 0 }, indices: 1 }] }],
    buffers: [{ byteLength: bin.length, uri: "data:application/octet-stream;base64," + Buffer.from(bin).toString("base64") }],
    bufferViews: [{ buffer: 0, byteOffset: 0, byteLength: 36 }, { buffer: 0, byteOffset: 36, byteLength: 6 }],
    accessors: [{ bufferView: 0, componentType: 5126, count: 3, type: "VEC3" }, { bufferView: 1, componentType: 5123, count: 3, type: "SCALAR" }] };
  const m = parseGltf(new TextEncoder().encode(JSON.stringify(g)).buffer as ArrayBuffer);
  assert.equal(m.faceStart.length - 1, 1); assert.equal(m.positions[0], 10);
});

// ── cross-check against Blender truth + the 3D pipeline's StudyMesh ──
const ROOT = path.resolve(import.meta.dirname, "..", "..", "..");
const PIPE = path.join(ROOT, "target", "pipelines", "release", "3D");
const haveBlender = (() => { try { execFileSync("blender", ["--version"], { stdio: "ignore" }); return true; } catch { return false; } })();
if (!haveBlender || !fs.existsSync(PIPE)) {
  console.log("SKIPPED cross-check: blender or the 3D pipeline binary is missing (" + (haveBlender ? "pipeline" : "blender") + ")");
} else {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "ozone-viewer-mesh-"));
  execFileSync("blender", ["-b", "--python", path.join(ROOT, "ui", "tests", "viewers", "blender_gen_meshes.py"), "--", dir], { stdio: "ignore" });
  for (const name of ["sphere", "subcube", "messy", "grid"]) {
    t(`viewer analysis == 3D pipeline StudyMesh on Blender '${name}'`, () => {
      const file = path.join(dir, name + ".obj");
      const truth = JSON.parse(fs.readFileSync(path.join(dir, name + ".truth.json"), "utf8"));
      const out = JSON.parse(execFileSync(PIPE, ["--input", JSON.stringify({ type: "StudyMesh", data: { FromFile: { file_path: file, object_name: null } } })], { encoding: "utf8" }));
      const p = out.query_result[0];
      const buf = fs.readFileSync(file); const r = analyzeMesh(parseMeshBuffer(name + ".obj", buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength) as ArrayBuffer));
      assert.equal(r.faceCount, p.faces); assert.equal(r.faceCount, truth.faces, "Blender's own face count");
      assert.equal(r.triFaces, truth.tris); assert.equal(r.quadFaces, truth.quads); assert.equal(r.ngonFaces, truth.ngons);
      assert.equal(r.vertexCount, p.vertices);
      assert.equal(r.boundaryEdges.length / 2, p.boundary_edges); assert.equal(r.boundaryEdges.length / 2, truth.boundary_edges);
      assert.equal(r.nonManifoldEdges.length / 2, p.nonmanifold_edges);
      assert.equal(r.closed, p.closed); assert.equal(r.oriented, p.oriented);
      assert.ok(Math.abs(r.poleShare - p.pole_share) < 1e-9, `pole share viewer ${r.poleShare} vs pipeline ${p.pole_share}`);
      for (let a = 0; a < 3; a++) { assert.ok(Math.abs(r.symmetry[a] - p.symmetry[a]) < 1e-9, `symmetry axis ${a}: ${r.symmetry[a]} vs ${p.symmetry[a]}`); assert.ok(Math.abs(r.dimensions[a] - p.dimensions[a]) < 1e-6); }
      assert.ok(Math.abs(r.edgeLengthCV - p.edge_length_cv) < 1e-9);
    });
  }
}
// ── REAL meshes downloaded by the real-data work (~/ozone-data/real/mesh): same cross-check against the 3D pipeline ──
const REAL = path.join(os.homedir(), "ozone-data", "real", "mesh");
if (fs.existsSync(REAL) && fs.existsSync(PIPE)) {
  for (const name of fs.readdirSync(REAL).filter((n) => /\.(obj|stl|ply|glb|gltf)$/i.test(n))) {
    t(`REAL ${name}: viewer analysis == 3D pipeline StudyMesh`, () => {
      const file = path.join(REAL, name);
      const out = JSON.parse(execFileSync(PIPE, ["--input", JSON.stringify({ type: "StudyMesh", data: { FromFile: { file_path: file, object_name: null } } })], { encoding: "utf8", maxBuffer: 1 << 28 }));
      if (!out.success) { console.log("   (pipeline could not read it: " + out.error + ")"); return; }
      const ps = out.query_result as any[];
      const buf = fs.readFileSync(file);
      const r = analyzeMesh(parseMeshBuffer(name, buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength) as ArrayBuffer));
      const sum = (k: string) => ps.reduce((a, p) => a + p[k], 0);
      assert.equal(r.faceCount, sum("faces"), "faces");
      assert.equal(r.vertexCount - r.unreferencedVertices, sum("vertices"), "referenced vertices");
      assert.equal(r.boundaryEdges.length / 2, sum("boundary_edges"), "boundary edges");
      assert.equal(r.nonManifoldEdges.length / 2, sum("nonmanifold_edges"), "non-manifold edges");
      if (ps.length === 1) {
        const p = ps[0];
        assert.equal(r.closed, p.closed); assert.equal(r.oriented, p.oriented);
        assert.ok(Math.abs(r.poleShare - p.pole_share) < 1e-3, `pole share ${r.poleShare} vs ${p.pole_share}`);
        if (/\.(glb|gltf)$/i.test(name)) console.log(`   (glTF: dimensions NOT compared — the viewer applies node transforms, i.e. scene units: ${r.dimensions.map((x) => x.toPrecision(4)).join(" × ")}; the pipeline's StudyMesh measures the mesh in local space: ${p.dimensions.map((x: number) => x.toPrecision(4)).join(" × ")}. Finding for the 3D pipeline.)`);
        else for (let a = 0; a < 3; a++) assert.ok(Math.abs(r.dimensions[a] - p.dimensions[a]) < 1e-6, `dimension ${a}: ${r.dimensions[a]} vs ${p.dimensions[a]}`);
      } else console.log(`   (${ps.length} meshes in the file: totals compared)`);
    });
  }
} else console.log("SKIPPED real-mesh cross-check (no ~/ozone-data/real/mesh or no pipeline)");
console.log(`\n${passed} passed`);
