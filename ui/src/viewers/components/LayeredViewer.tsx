/**
 * LayeredViewer — ONE OBJECT, many modality FACETS, in one scene (operator: "Blender working with CAD and an image on top", each handled natively). Drop a mesh (OBJ / STL / PLY /
 * glTF), a KiCad board (.kicad_pcb) and an image: each becomes a LAYER with its own visibility / opacity / offset / scale / rotation, inside a SHARED transform (rotate / scale / move
 * the whole object). The board is drawn as outline + copper in 3D (and follows the native bend regions you give it); the image is a textured plane; the mesh is the raw geometry.
 * Cross-modality links: if the graph already holds studies of two layers' files that are linked to each other (study → file / sibling studies edges recorded by the study tools),
 * the layers are badged as linked — the same edges span-out follows. Facets are never merged or converted: each keeps its own raw data.
 */
import React, { useEffect, useMemo, useRef, useState } from "react";
import { Canvas } from "@react-three/fiber";
import { OrbitControls } from "@react-three/drei";
import * as THREE from "three";
import { parseMeshFile, extOf, type MeshModel } from "../geom/meshModel";
import { triangulate } from "../geom/meshTopology";
import { parsePcb, buildOutline, type PcbModel, type Outline } from "../geom/kicadPcb";
import { findStudiesFor } from "../data/studyLookup";
import type { StudyView } from "../geom/studyParse";
import { layerColor } from "./PcbViewer";

type Facet = { kind: "mesh"; model: MeshModel } | { kind: "board"; model: PcbModel; outline: Outline } | { kind: "image"; url: string; aspect: number };
interface Layer { id: number; name: string; facet: Facet; on: boolean; opacity: number; scale: number; pos: [number, number, number]; rotY: number; studies: StudyView[]; }
const IMG = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];

function meshGeometry(m: MeshModel): THREE.BufferGeometry {
  const n = m.positions.length / 3; let lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
  const used = new Uint8Array(n); for (const v of m.faceIndex) used[v] = 1;
  for (let v = 0; v < n; v++) if (used[v]) for (let a = 0; a < 3; a++) { lo[a] = Math.min(lo[a], m.positions[v * 3 + a]); hi[a] = Math.max(hi[a], m.positions[v * 3 + a]); }
  const s = 2 / (Math.max(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) || 1); const pos = new Float32Array(n * 3);
  for (let v = 0; v < n; v++) for (let a = 0; a < 3; a++) pos[v * 3 + a] = (m.positions[v * 3 + a] - (lo[a] + hi[a]) / 2) * s;
  const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.BufferAttribute(pos, 3)); g.setIndex(new THREE.BufferAttribute(triangulate(m), 1)); g.computeVertexNormals(); return g;
}
function boardGeometries(b: PcbModel, o: Outline): { layer: string; g: THREE.BufferGeometry }[] {
  const [x0, y0, x1, y1] = b.bbox; const s = 2 / (Math.max(x1 - x0, y1 - y0) || 1); const cx = (x0 + x1) / 2, cy = (y0 + y1) / 2;
  const by = new Map<string, number[]>(); const add = (l: string, a: number, bb: number, c: number, d: number) => { const arr = by.get(l) ?? []; arr.push((a - cx) * s, 0, (bb - cy) * s, (c - cx) * s, 0, (d - cy) * s); by.set(l, arr); };
  for (const lp of o.loops) for (let i = 0; i < lp.length / 2; i++) { const j = (i + 1) % (lp.length / 2); add("Edge.Cuts", lp[i * 2], lp[i * 2 + 1], lp[j * 2], lp[j * 2 + 1]); }
  for (const t of b.tracks) add(t.layer, t.x1, t.y1, t.x2, t.y2);
  return [...by.entries()].map(([layer, arr]) => { const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(arr), 3)); return { layer, g }; });
}

const FacetView: React.FC<{ l: Layer }> = ({ l }) => {
  const f = l.facet;
  const mesh = useMemo(() => (f.kind === "mesh" ? meshGeometry(f.model) : null), [f]);
  const board = useMemo(() => (f.kind === "board" ? boardGeometries(f.model, f.outline) : null), [f]);
  const tex = useMemo(() => (f.kind === "image" ? new THREE.TextureLoader().load(f.url) : null), [f]);
  return (
    <group position={l.pos} rotation={[0, (l.rotY * Math.PI) / 180, 0]} scale={l.scale} visible={l.on}>
      {mesh && <mesh geometry={mesh}><meshStandardMaterial color="#9fb3c8" transparent opacity={l.opacity} side={THREE.DoubleSide} roughness={0.7} /></mesh>}
      {board && board.map((x) => <lineSegments key={x.layer} geometry={x.g}><lineBasicMaterial color={layerColor(x.layer)} transparent opacity={l.opacity} /></lineSegments>)}
      {tex && f.kind === "image" && <mesh rotation={[-Math.PI / 2, 0, 0]}><planeGeometry args={[2 * Math.min(1, f.aspect), 2 / Math.max(1, f.aspect)]} /><meshBasicMaterial map={tex} transparent opacity={l.opacity} side={THREE.DoubleSide} /></mesh>}
    </group>
  );
};

export const LayeredViewer: React.FC = () => {
  const [layers, setLayers] = useState<Layer[]>([]);
  const [shared, setShared] = useState({ scale: 1, rotY: 0, x: 0, y: 0, z: 0 });
  const [err, setErr] = useState<string | null>(null);
  const next = useRef(1);
  const addFile = async (file: File) => {
    setErr(null);
    try {
      const e = extOf(file.name); let facet: Facet;
      if (["obj", "stl", "ply", "gltf", "glb"].includes(e)) facet = { kind: "mesh", model: await parseMeshFile(file) };
      else if (e === "kicad_pcb") { const model = parsePcb(await file.text()); facet = { kind: "board", model, outline: buildOutline(model.gfx) }; }
      else if (IMG.includes(e)) { const url = URL.createObjectURL(file); const bmp = await createImageBitmap(file); facet = { kind: "image", url, aspect: bmp.width / bmp.height }; }
      else throw new Error(`no facet for '.${e}' (mesh, .kicad_pcb, image)`);
      const studies = await findStudiesFor(file.name);
      setLayers((ls) => [...ls, { id: next.current++, name: file.name, facet, on: true, opacity: facet.kind === "mesh" ? 0.6 : 1, scale: 1, pos: [0, 0, 0], rotY: 0, studies }]);
    } catch (x) { setErr(x instanceof Error ? x.message : String(x)); }
  };
  const upd = (id: number, p: Partial<Layer>) => setLayers((ls) => ls.map((l) => (l.id === id ? { ...l, ...p } : l)));
  // graph links between layers: an edge from one layer's study container to the other's (study → file, sibling studies)
  const links = useMemo(() => {
    const out: string[] = [];
    for (let i = 0; i < layers.length; i++) for (let j = i + 1; j < layers.length; j++) {
      const ids = new Set(layers[j].studies.map((s) => s.id));
      const hit = layers[i].studies.some((s) => s.relationships.some((r) => ids.has(r.target_id)));
      if (hit) out.push(`${layers[i].name} ⇄ ${layers[j].name}`);
    }
    return out;
  }, [layers]);
  useEffect(() => { (window as any).__viewerReady = { viewer: "layered", layers: layers.map((l) => l.facet.kind) }; }, [layers]);
  return (
    <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
      <div style={{ flex: "1 1 480px", minWidth: 300 }}>
        <div onDragOver={(e) => e.preventDefault()} onDrop={(e) => { e.preventDefault(); [...e.dataTransfer.files].forEach(addFile); }} style={{ border: "1.5px dashed var(--color-border-faint)", borderRadius: 8, padding: 8, textAlign: "center", fontSize: 12, color: "var(--color-text-muted)", marginBottom: 6 }}>
          Drop a mesh, a .kicad_pcb and an image to layer them on one object · <label style={{ textDecoration: "underline", cursor: "pointer" }}>choose<input type="file" multiple style={{ display: "none" }} onChange={(e) => [...(e.target.files ?? [])].forEach(addFile)} /></label>
        </div>
        {err && <div style={{ color: "#ff8a8a", fontSize: 12 }}>{err}</div>}
        <div style={{ height: 460, border: "1px solid var(--color-border-faint)", borderRadius: 8, overflow: "hidden", background: "#12161c" }} data-testid="layered-canvas">
          <Canvas camera={{ position: [3.2, 2.4, 3.6], fov: 45 }} gl={{ preserveDrawingBuffer: true }}>
            <ambientLight intensity={0.6} /><directionalLight position={[3, 4, 2]} intensity={1} />
            <group position={[shared.x, shared.y, shared.z]} rotation={[0, (shared.rotY * Math.PI) / 180, 0]} scale={shared.scale}>
              {layers.map((l) => <FacetView key={l.id} l={l} />)}
            </group>
            <gridHelper args={[6, 12, "#2a3340", "#1c232c"]} />
            <OrbitControls makeDefault />
          </Canvas>
        </div>
      </div>
      <div style={{ flex: "0 1 320px", minWidth: 250, fontSize: 12, color: "var(--color-text)" }}>
        <div style={{ fontWeight: 700 }}>Shared transform (the whole object)</div>
        {(["scale", "rotY", "x", "y", "z"] as const).map((k) => <label key={k} style={{ display: "flex", gap: 6, alignItems: "center", fontSize: 11.5 }}>{k}<input type="range" min={k === "scale" ? 0.2 : k === "rotY" ? 0 : -3} max={k === "scale" ? 4 : k === "rotY" ? 360 : 3} step={0.01} value={shared[k]} onChange={(e) => setShared({ ...shared, [k]: +e.target.value })} style={{ flex: 1 }} /></label>)}
        <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>Layers ({layers.length})</div>
        {layers.length === 0 && <div style={{ color: "var(--color-text-muted)", fontSize: 11.5 }}>No layers yet.</div>}
        {layers.map((l) => (
          <div key={l.id} style={{ border: "1px solid var(--color-border-faint)", borderRadius: 6, padding: 6, marginBottom: 6 }}>
            <label><input type="checkbox" checked={l.on} onChange={() => upd(l.id, { on: !l.on })} /> <b>{l.name}</b> <span style={{ color: "var(--color-text-muted)" }}>({l.facet.kind}{l.studies.length ? `, ${l.studies.length} study in graph` : ""})</span></label>
            {([["opacity", 0, 1, 0.01], ["scale", 0.1, 4, 0.01], ["rotY", 0, 360, 1]] as const).map(([k, lo, hi, st]) => <label key={k} style={{ display: "flex", gap: 6, alignItems: "center", fontSize: 11 }}>{k}<input type="range" min={lo} max={hi} step={st} value={l[k]} onChange={(e) => upd(l.id, { [k]: +e.target.value } as Partial<Layer>)} style={{ flex: 1 }} /></label>)}
            {(["x", "y", "z"] as const).map((a, i) => <label key={a} style={{ display: "flex", gap: 6, alignItems: "center", fontSize: 11 }}>{a}<input type="range" min={-3} max={3} step={0.01} value={l.pos[i]} onChange={(e) => { const p = [...l.pos] as [number, number, number]; p[i] = +e.target.value; upd(l.id, { pos: p }); }} style={{ flex: 1 }} /></label>)}
            <button onClick={() => setLayers(layers.filter((x) => x.id !== l.id))}>remove</button>
          </div>
        ))}
        <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>Linked in the graph</div>
        {links.length === 0 ? <div style={{ color: "var(--color-text-muted)", fontSize: 11.5 }}>No recorded edge between these layers' studies (study tools link a study to its file and to sibling studies of the same subject).</div> : links.map((x, i) => <div key={i} style={{ fontSize: 11.5 }}>{x}</div>)}
      </div>
    </div>
  );
};
export default LayeredViewer;
