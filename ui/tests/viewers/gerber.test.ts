// Gerber / Excellon importer known-answer tests (hand-computed truth). Run: node --experimental-strip-types ui/tests/viewers/gerber.test.ts
// NOTE: known-answer snippets only — a REAL open-hardware Gerber set has not been run through the importer yet (open).
import assert from "node:assert/strict";
import { parseGerber, parseExcellon, layerNameFor, mergeGerberLayers } from "../../src/viewers/geom/gerber.ts";
let passed = 0; const t = (n: string, f: () => void) => { f(); passed++; console.log("ok -", n); };
const close = (a: number, b: number, m = "") => assert.ok(Math.abs(a - b) < 1e-6, `${m} ${a} != ${b}`);
const G = `G04 test*
%FSLAX24Y24*%
%MOMM*%
%TF.FileFunction,Copper,L1,Top*%
%ADD10C,0.200*%
%ADD11R,1.000X2.000*%
D10*
X0Y0D02*
G01X100000Y0D01*
D11*
X50000Y50000D03*
G36*
X200000Y0D02*
X300000Y0D01*
X300000Y100000D01*
X200000Y100000D01*
G37*
D10*
G75*
X100000Y0D02*
G03X0Y100000I-100000J0D01*
M02*`;
t("layer name from %TF.FileFunction", () => { assert.equal(layerNameFor("x.gbr", G), "F.Cu"); assert.equal(layerNameFor("board.gbo", ""), "B.SilkS"); });
t("a 10 mm draw with a 0.2 mm round aperture is ONE track of width 0.2 (format 2.4, mm; y flipped)", () => {
  const m = parseGerber(G, "x.gbr"); const tr = m.tracks[0];
  close(tr.x1, 0); close(tr.x2, 10); close(tr.y2, 0); close(tr.w, 0.2);
});
t("a rect flash is one pad 1x2 mm at (5,-5)", () => { const p = parseGerber(G, "x.gbr").footprints[0].pads[0]; close(p.x, 5); close(p.y, -5); close(p.w, 1); close(p.h, 2); assert.equal(p.shape, "rect"); });
t("a G36/G37 region becomes one zone with 4 corners", () => { const z = parseGerber(G, "x.gbr").zones[0]; assert.equal(z.outline.length, 4); });
t("G03 (counter-clockwise, y-up) quarter arc (10,0)->(0,10) about the origin passes through (7.07, 7.07 y-up) = (7.07,-7.07) in the y-down model", () => {
  const a = parseGerber(G, "x.gbr").arcs[0]; assert.ok(a, "arc present");
  close(a.mx, 10 * Math.SQRT1_2, "mx"); close(a.my, -10 * Math.SQRT1_2, "my"); close(a.ex, 0); close(a.ey, -10);
});
t("inch units convert to mm", () => { const m = parseGerber("%FSLAX24Y24*%\n%MOIN*%\n%ADD10C,0.010*%\nD10*\nX0Y0D02*\nX10000Y0D01*\nM02*", "a.gbr"); close(m.tracks[0].x2, 25.4); close(m.tracks[0].w, 0.254); });
t("unsupported constructs are REPORTED in notes", () => { const m = parseGerber("%FSLAX24Y24*%\n%MOMM*%\n%AMTHERM*1,1,1,0,0*%\n%ADD10THERM*%\n%LPC*%\nD10*\nX0Y0D03*\nM02*", "a.gbr"); assert.ok(m.notes.some((n) => /macro/i.test(n))); assert.ok(m.notes.some((n) => /clear/i.test(n))); });
const X = `M48\nMETRIC,TZ\nT1C0.800\nT2C1.200\n%\nT1\nX10.0Y20.0\nX30.5Y-5.0\nT2\nX0Y0\nM30`;
t("Excellon: 3 hits with their tool diameters, y flipped", () => { const m = parseExcellon(X, "d.drl"); const p = m.footprints[0].pads; assert.equal(p.length, 3); close(p[0].drill, 0.8); close(p[0].y, -20); close(p[2].drill, 1.2); });
t("merge unions layers and geometry", () => { const m = mergeGerberLayers([parseGerber(G, "x.gbr"), parseExcellon(X, "d.drl")]); assert.ok(m.layers.includes("F.Cu") && m.layers.includes("Drill")); assert.ok(m.tracks.length >= 1 && m.footprints.length === 2); });
console.log(`\n${passed} passed`);
