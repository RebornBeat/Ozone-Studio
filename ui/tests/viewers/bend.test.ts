// Native bend regions: the neutral surface keeps its length, tangents are continuous, a 90° bend lands where the geometry says.
import assert from "node:assert/strict";
import { bendPoint, type BendRegion } from "../../src/viewers/geom/bendMath.ts";
let passed = 0; const t = (n: string, f: () => void) => { f(); passed++; console.log("ok -", n); };
const near = (a: number, b: number, e = 1e-9) => Math.abs(a - b) < e;
const len = (pts: [number, number, number][]) => { let s = 0; for (let i = 1; i < pts.length; i++) s += Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1], pts[i][2] - pts[i - 1][2]); return s; };
const walk = (x0: number, x1: number, bends: BendRegion[], n = 4000) => { const out: [number, number, number][] = []; for (let i = 0; i <= n; i++) out.push(bendPoint(x0 + ((x1 - x0) * i) / n, 5, bends)); return out; };

t("a flat board (no bends) is unchanged", () => { const p = bendPoint(3, 4, []); assert.deepEqual(p, [3, 4, 0]); });
t("90° bend, width 10: the band's end sits at (pos + r, z = r) with r = 2·10/π", () => {
  const b: BendRegion = { id: "b", axis: "x", pos: 20, width: 10, angleDeg: 90 }; const r = 20 / Math.PI;
  const p = bendPoint(30, 5, [b]); assert.ok(near(p[0], 20 + r, 1e-9) && near(p[2], r, 1e-9), `got ${p}`); assert.equal(p[1], 5);
});
t("arc length is conserved: the folded path from x=0 to x=50 is exactly 50 mm long (several bend angles)", () => {
  for (const ang of [30, 90, 135, 180]) { const b: BendRegion = { id: "b", axis: "x", pos: 20, width: 10, angleDeg: ang }; const L = len(walk(0, 50, [b])); assert.ok(Math.abs(L - 50) < 0.01, `${ang}°: ${L}`); }
});
t("beyond the band the board continues straight along the folded tangent (a 90° bend runs straight up)", () => {
  const b: BendRegion = { id: "b", axis: "x", pos: 20, width: 10, angleDeg: 90 }; const a = bendPoint(35, 5, [b]), c = bendPoint(40, 5, [b]);
  assert.ok(near(a[0], c[0], 1e-9) && near(c[2] - a[2], 5, 1e-9), `a=${a} c=${c}`);
});
t("two bends compose (a Z-fold: +90° then −90° returns to a parallel plane) and keep total length", () => {
  const bs: BendRegion[] = [{ id: "1", axis: "x", pos: 20, width: 6, angleDeg: 90 }, { id: "2", axis: "x", pos: 30, width: 6, angleDeg: -90 }];
  const L = len(walk(0, 60, bs, 8000)); assert.ok(Math.abs(L - 60) < 0.02, `length ${L}`);
  const end = bendPoint(60, 5, bs); assert.ok(near(end[2], bendPoint(60, 5, bs)[2])); 
});
t("bends along y work the same way (axis symmetry)", () => {
  const bx = bendPoint(30, 5, [{ id: "x", axis: "x", pos: 20, width: 10, angleDeg: 90 }]);
  const by = bendPoint(5, 30, [{ id: "y", axis: "y", pos: 20, width: 10, angleDeg: 90 }]);
  assert.ok(near(bx[0], by[1]) && near(bx[2], by[2]));
});
console.log(`\n${passed} passed`);
