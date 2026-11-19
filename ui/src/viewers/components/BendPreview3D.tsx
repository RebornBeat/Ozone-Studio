/**
 * BendPreview3D — folds the FLAT board through its native bend regions (geom/bendMath.ts) and draws the outline and the copper tracks as 3D lines you can orbit. A slider folds
 * 0 → 100 % so the motion can be inspected. Lines, not a solid: honest scope (no substrate solid, no component bodies). Densified so curves stay smooth.
 */
import React, { useMemo, useState } from "react";
import { Canvas } from "@react-three/fiber";
import { OrbitControls } from "@react-three/drei";
import * as THREE from "three";
import type { PcbModel, Outline } from "../geom/kicadPcb";
import { bendPoint, type BendRegion } from "../geom/bendMath";
import { layerColor } from "./PcbViewer";

function densify(x1: number, y1: number, x2: number, y2: number, step: number): [number, number][] {
  const n = Math.max(1, Math.ceil(Math.hypot(x2 - x1, y2 - y1) / step));
  const out: [number, number][] = [];
  for (let i = 0; i <= n; i++) out.push([x1 + ((x2 - x1) * i) / n, y1 + ((y2 - y1) * i) / n]);
  return out;
}

export const BendPreview3D: React.FC<{ model: PcbModel; outline: Outline; bends: BendRegion[] }> = ({ model, outline, bends }) => {
  const [amount, setAmount] = useState(1);
  const geo = useMemo(() => {
    const [x0, y0, x1, y1] = model.bbox;
    const c: [number, number] = [(x0 + x1) / 2, (y0 + y1) / 2];
    const scale = 2 / (Math.max(x1 - x0, y1 - y0) || 1);
    const step = Math.max(0.25, Math.max(x1 - x0, y1 - y0) / 600);
    const groups = new Map<string, number[]>();
    const push = (layer: string, a: [number, number], b: [number, number]) => {
      const pa = bendPoint(a[0], a[1], bends, amount), pb = bendPoint(b[0], b[1], bends, amount);
      const arr = groups.get(layer) ?? []; arr.push((pa[0] - c[0]) * scale, -(pa[2]) * scale, (pa[1] - c[1]) * scale, (pb[0] - c[0]) * scale, -(pb[2]) * scale, (pb[1] - c[1]) * scale); groups.set(layer, arr);
    };
    for (const l of outline.loops) for (let i = 0; i < l.length / 2; i++) { const j = (i + 1) % (l.length / 2); for (let k = 0, pts = densify(l[i * 2], l[i * 2 + 1], l[j * 2], l[j * 2 + 1], step); k + 1 < pts.length; k++) push("Edge.Cuts", pts[k], pts[k + 1]); }
    for (const t of model.tracks) for (let k = 0, pts = densify(t.x1, t.y1, t.x2, t.y2, step); k + 1 < pts.length; k++) push(t.layer, pts[k], pts[k + 1]);
    return [...groups.entries()].map(([layer, arr]) => { const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(arr), 3)); return { layer, g }; });
  }, [model, outline, bends, amount]);
  return (
    <div>
      <label style={{ fontSize: 11.5 }}>fold {Math.round(amount * 100)}% <input type="range" min={0} max={1} step={0.01} value={amount} onChange={(e) => setAmount(+e.target.value)} /></label>
      <div style={{ height: 340, border: "1px solid var(--color-border-faint)", borderRadius: 8, overflow: "hidden", background: "#10151c" }}>
        <Canvas camera={{ position: [2.5, 1.8, 2.5], fov: 45 }} gl={{ preserveDrawingBuffer: true }}>
          {geo.map((x) => <lineSegments key={x.layer} geometry={x.g}><lineBasicMaterial color={layerColor(x.layer)} /></lineSegments>)}
          <OrbitControls makeDefault />
        </Canvas>
      </div>
    </div>
  );
};
export default BendPreview3D;
