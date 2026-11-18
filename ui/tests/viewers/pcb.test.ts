// KiCad board parsing + analysis in the viewer, cross-checked against tools/ee-mcp/pcb_study.py on the SAME files (known-answer board + every real board available).
// Run: node --experimental-strip-types ui/tests/viewers/pcb.test.ts
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parsePcb, analyzePcb, parseDrcReport, buildOutline } from "../../src/viewers/geom/kicadPcb.ts";

let passed = 0;
const t = (name: string, fn: () => void) => { fn(); passed++; console.log("ok -", name); };
const ROOT = path.resolve(import.meta.dirname, "..", "..", "..");

const BOARD = `(kicad_pcb (version 20240108)
 (layers (0 "F.Cu" signal) (31 "B.Cu" signal) (44 "Edge.Cuts" user))
 (net 0 "") (net 1 "+3V3") (net 2 "GND")
 (footprint "Pkg" (layer "F.Cu") (at 100 100 0) (property "Reference" "U1" (at 0 0)) (property "Value" "MCU" (at 0 0))
   (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net 1 "+3V3")))
 (footprint "C" (layer "F.Cu") (at 102 100 0) (property "Reference" "C1" (at 0 0)) (property "Value" "100nF" (at 0 0))
   (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net 1 "+3V3")) (pad "2" smd rect (at 1 0) (size 1 1) (layers "F.Cu") (net 2 "GND")))
 (footprint "C" (layer "F.Cu") (at 115 100 0) (property "Reference" "C2" (at 0 0)) (property "Value" "0.1uF" (at 0 0))
   (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net 1 "+3V3")) (pad "2" smd rect (at 1 0) (size 1 1) (layers "F.Cu") (net 2 "GND")))
 (footprint "C" (layer "F.Cu") (at 103 105 0) (property "Reference" "C3" (at 0 0)) (property "Value" "10uF" (at 0 0))
   (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net 1 "+3V3")) (pad "2" smd rect (at 1 0) (size 1 1) (layers "F.Cu") (net 2 "GND")))
 (segment (start 0 0) (end 10 0) (width 0.25) (layer "F.Cu") (net 1))
 (segment (start 10 0) (end 10 10) (width 0.25) (layer "F.Cu") (net 1))
 (segment (start 10 10) (end 20 20) (width 0.5) (layer "F.Cu") (net 1))
 (via (at 10 10) (size 0.8) (drill 0.4) (layers "F.Cu" "B.Cu") (net 1))
 (zone (net 2) (net_name "GND") (layer "B.Cu") (polygon (pts (xy 0 0) (xy 1 0) (xy 1 1))))
 (gr_line (start 0 0) (end 50 0) (layer "Edge.Cuts") (width 0.1))
)`;

t("known-answer board: same answers as pcb_study.py's own unit test", () => {
  const r = analyzePcb(parsePcb(BOARD));
  assert.equal(r.copperLayers, 2); assert.equal(r.footprints, 4); assert.equal(r.tracks, 3); assert.equal(r.vias, 1);
  assert.deepEqual(r.trackWidths, { "0.25": 2, "0.5": 1 });
  assert.equal(r.corners.rightAngle, 1); assert.equal(r.corners.fortyFive, 1); assert.ok(r.hasGroundPlane);
  assert.equal(r.decoupling.length, 2, "the 10uF cap is not 100nF-class");
  const worst = r.decoupling.reduce((a, b) => (b.distance > a.distance ? b : a));
  assert.equal(worst.cap, "C2"); assert.ok(Math.abs(worst.distance - 15) < 1e-9);
  assert.equal(r.decoupling.filter((d) => d.distance <= 3).length, 1);
});
t("rotation: a footprint at 90° puts its pad offset where KiCad does (counter-clockwise on the y-down screen)", () => {
  const m = parsePcb(`(kicad_pcb (footprint "F" (layer "F.Cu") (at 10 10 90) (property "Reference" "R1") (pad "1" smd rect (at 2 0) (size 1 1) (layers "F.Cu"))))`);
  const p = m.footprints[0].pads[0];
  assert.ok(Math.abs(p.x - 10) < 1e-9 && Math.abs(p.y - 8) < 1e-9, `pad at (${p.x}, ${p.y}); KiCad rotates (2,0) by 90° CCW to (0,-2) on a y-down screen`);
});
t("net references: (net id name), (net name), (net id) with a table all resolve", () => {
  const m = parsePcb(`(kicad_pcb (net 3 "VCC") (segment (start 0 0) (end 1 0) (width .2) (layer "F.Cu") (net 3)) (segment (start 0 0) (end 1 0) (width .2) (layer "F.Cu") (net "GND")) (segment (start 0 0) (end 1 0) (width .2) (layer "F.Cu") (net 3 "VCC")))`);
  assert.deepEqual(m.tracks.map((x) => x.net), ["VCC", "GND", "VCC"]);
});
t("DRC report → markers with positions (every item with a position, violations and unconnected)", () => {
  const mk = parseDrcReport({ violations: [{ type: "drill_out_of_range", severity: "error", description: "Hole size", items: [{ pos: { x: 1, y: 2 } }] }, { type: "x", items: [{}] }], unconnected_items: [{ description: "u", items: [{ pos: { x: 3, y: 4 } }] }] });
  assert.equal(mk.length, 2); assert.equal(mk[1].unconnected, true);
});

const E = (k: string, body: string) => `(${k} ${body} (layer "Edge.Cuts") (width 0.1))`;
const rect = (x0: number, y0: number, x1: number, y1: number) => [E("gr_line", `(start ${x0} ${y0}) (end ${x1} ${y0})`), E("gr_line", `(start ${x1} ${y0}) (end ${x1} ${y1})`), E("gr_line", `(start ${x1} ${y1}) (end ${x0} ${y1})`), E("gr_line", `(start ${x0} ${y1}) (end ${x0} ${y0})`)].join("\n");
const outlineOf = (body: string) => buildOutline(parsePcb(`(kicad_pcb ${body})`).gfx);
t("outline: 40×20 rectangle from four lines = 800 mm², one closed loop", () => { const o = outlineOf(rect(0, 0, 40, 20)); assert.equal(o.loops.length, 1); assert.equal(o.open.length, 0); assert.ok(Math.abs(o.area - 800) < 1e-9); });
t("outline: a circular cut-out (gr_circle r=4) is a HOLE: 800 − π·16", () => { const o = outlineOf(rect(0, 0, 40, 20) + E("gr_circle", "(center 20 10) (end 24 10)")); assert.equal(o.loops.length, 2); assert.ok(Math.abs(o.area - (800 - Math.PI * 16)) < 0.2, `area ${o.area}`); });
t("outline: rounded corners made of ARCS (r=3): 800 − (4−π)·9", () => {
  const r = 3, W = 40, H = 20, c = r * (1 - Math.SQRT1_2);
  const arc = (sx: number, sy: number, mx: number, my: number, ex: number, ey: number) => E("gr_arc", `(start ${sx} ${sy}) (mid ${mx} ${my}) (end ${ex} ${ey})`);
  const body = [E("gr_line", `(start ${r} 0) (end ${W - r} 0)`), arc(W - r, 0, W - c, c, W, r), E("gr_line", `(start ${W} ${r}) (end ${W} ${H - r})`), arc(W, H - r, W - c, H - c, W - r, H), E("gr_line", `(start ${W - r} ${H}) (end ${r} ${H})`), arc(r, H, c, H - c, 0, H - r), E("gr_line", `(start 0 ${H - r}) (end 0 ${r})`), arc(0, r, c, c, r, 0)].join("\n");
  const o = outlineOf(body); assert.equal(o.loops.length, 1); assert.equal(o.open.length, 0); assert.ok(Math.abs(o.area - (800 - (4 - Math.PI) * 9)) < 0.1 /* chord sampling at 0.005 mm deviation: ~0.016 mm² per 4.7 mm arc */, `area ${o.area} vs ${800 - (4 - Math.PI) * 9}`);
});
t("outline: a circular board (single gr_circle r=10) = π·100", () => { const o = outlineOf(E("gr_circle", "(center 0 0) (end 10 0)")); assert.ok(Math.abs(o.area - Math.PI * 100) < 0.5); });
t("outline: a gap in the board edge is REPORTED as an open chain, not silently closed", () => { const o = outlineOf(rect(0, 0, 40, 20).split("\n").slice(0, 3).join("\n")); assert.equal(o.loops.length, 0); assert.equal(o.open.length, 1); });
t("stackup: polyimide dielectric marks the board flex, all layers kept with thickness / material", () => {
  const m = parsePcb(`(kicad_pcb (setup (stackup (layer "F.Cu" (type "copper") (thickness 0.035)) (layer "dielectric 1" (type "core") (thickness 0.1) (material "Polyimide") (epsilon_r 3.4)) (layer "B.Cu" (type "copper") (thickness 0.035)))))`);
  assert.equal(m.stackup.length, 3); assert.ok(m.flex); assert.equal(m.stackup[1].material, "Polyimide"); assert.equal(m.stackup[1].epsilonR, 3.4);
});
t("Bézier edge curves are read (cubic, 4 control points)", () => { const m = parsePcb(`(kicad_pcb (gr_curve (pts (xy 0 0) (xy 0 10) (xy 10 10) (xy 10 0)) (layer "Edge.Cuts") (width 0.1)))`); assert.equal(m.gfx[0].kind, "curve"); assert.equal(m.gfx[0].pts.length, 8); });

const REAL = path.join(os.homedir(), "ozone-data", "real", "pcb");
const py = (file: string) => JSON.parse(execFileSync("python3", ["-I", path.join(ROOT, "tools", "ee-mcp", "pcb_study.py"), file], { encoding: "utf8", maxBuffer: 1 << 28 }));
if (fs.existsSync(REAL)) {
  for (const name of fs.readdirSync(REAL).filter((n) => n.endsWith(".kicad_pcb"))) {
    if (!fs.readFileSync(path.join(REAL, name), "utf8").trimStart().startsWith("(kicad_pcb")) { console.log(`SKIPPED ${name}: not a KiCad board (a failed download: "${fs.readFileSync(path.join(REAL, name), "utf8").slice(0, 40).trim()}")`); continue; }
    t(`REAL ${name}: viewer analysis == pcb_study.py`, () => {
      const file = path.join(REAL, name);
      const t0 = performance.now();
      const m = parsePcb(fs.readFileSync(file, "utf8"));
      const r = analyzePcb(m);
      const ms = performance.now() - t0;
      const p = py(file);
      const ol = buildOutline(m.gfx); console.log(`   outline: ${ol.loops.length} closed loop(s), ${ol.open.length} open chain(s), area ${ol.area.toFixed(1)} mm² · stackup layers ${m.stackup.length}${m.flex ? " (FLEX)" : ""}`);
      console.log(`   ${name}: ${(fs.statSync(file).size / 1e6).toFixed(2)} MB → ${r.footprints} footprints, ${r.tracks} tracks, ${r.vias} vias, ${m.zones.length} zones, ${m.arcs.length} arcs, ${r.nets} nets in ${ms.toFixed(0)} ms`);
      assert.equal(r.copperLayers, p.copper_layers, "copper layers");
      assert.equal(r.footprints, p.footprints, "footprints");
      assert.equal(r.tracks, p.tracks, "tracks");
      assert.equal(r.vias, p.vias, "vias");
      assert.deepEqual(r.trackWidths, Object.fromEntries(Object.entries(p.track_width_histogram_mm).map(([k, v]) => [String(parseFloat(k)), v])), "track width histogram");
      assert.equal(r.corners.rightAngle, p.corners.right_angle, "right-angle corners"); assert.equal(r.corners.fortyFive, p.corners.forty_five, "45° corners"); assert.equal(r.corners.other, p.corners.other, "other corners");
      // The viewer resolves a zone's net from `(net "GND")` AND `net_name`; pcb_study.py only reads `net_name`, which newer-format boards (KiCad 9/10) do not write — so the
      // viewer may find MORE ground zones. It must never find fewer. (Finding for tools/ee-mcp/pcb_study.py: pic_programmer's zone is `(zone (net "GND") (layer "B.Cu") …`.)
      assert.ok(r.groundZones.length >= p.ground_zones.length, "ground zones: the viewer finds at least what pcb_study.py finds");
      if (r.groundZones.length !== p.ground_zones.length) console.log(`   (ground zones: viewer ${r.groundZones.length} vs pcb_study.py ${p.ground_zones.length} — pcb_study.py misses zones that name their net only through (net "…"))`);
      assert.deepEqual(r.footprintsByPrefix, p.footprints_by_prefix, "footprints by prefix");
      assert.equal(r.decoupling.length, p.decoupling_100n.count, "100nF caps with an IC on the same net");
      assert.equal(r.decoupling.filter((d) => d.distance <= 3).length, p.decoupling_100n.within_3mm, "within 3 mm");
      assert.equal(r.decoupling.filter((d) => d.distance > 10).length, p.decoupling_100n.farther_than_10mm, "farther than 10 mm");
    });
  }
} else console.log("SKIPPED real-board cross-check (no ~/ozone-data/real/pcb)");
console.log(`\n${passed} passed`);
