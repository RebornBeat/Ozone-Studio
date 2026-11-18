/**
 * MeshViewer — NATIVE 3D viewer for the RAW mesh (OBJ / STL / PLY / glTF-GLB parsed by ../geom/meshModel.ts), not a picture of what Blender made of it.
 * What it shows, all computed from the raw geometry in the browser (../geom/meshTopology.ts — cross-checked against the 3D pipeline's StudyMesh in ui/tests/viewers):
 *   shaded / wireframe, bounding box + dimensions, and OVERLAYS: pole vertices, boundary edges, non-manifold edges, n-gon faces, degenerate faces, a symmetry plane.
 * The graph side: studies recorded for this file (tools/shared/study_record.mjs) are listed beside the measured numbers; a click on the model publishes a selection on the
 * viewer bus (../selectionBus), and a selection published by a graph panel (vertex / face ids) is highlighted here.
 * Big files: the model arrives as transferred typed arrays; drawing uses one indexed BufferGeometry (fan-triangulated — the model itself keeps its polygons).
 */
import React, { useEffect, useMemo, useRef, useState } from "react";
import { Canvas, type ThreeEvent } from "@react-three/fiber";
import { OrbitControls } from "@react-three/drei";
import * as THREE from "three";
import type { MeshModel } from "../geom/meshModel";
import { triangulate, type MeshReport } from "../geom/meshTopology";
import type { StudyView } from "../geom/studyParse";
import { setViewerSelection, useViewerSelection } from "../selectionBus";

const C_TEXT = "var(--color-text)";
const C_MUTED = "var(--color-text-muted)";
const C_BORDER = "var(--color-border-faint)";

interface Built {
  idx: Uint32Array;
  /** triangle offset of each polygon (length faces+1) */
  triOffsets: Uint32Array;
  center: [number, number, number];
  scale: number;
  geometry: THREE.BufferGeometry;
  triPoly: Uint32Array;
  pos: Float32Array;
}

/** normalised copy of the positions (centre at origin, longest side = 2) + the indexed triangle geometry */
function buildGeometry(m: MeshModel, r: MeshReport): Built {
  const c: [number, number, number] = [(r.bboxMin[0] + r.bboxMax[0]) / 2, (r.bboxMin[1] + r.bboxMax[1]) / 2, (r.bboxMin[2] + r.bboxMax[2]) / 2];
  const longest = Math.max(r.dimensions[0], r.dimensions[1], r.dimensions[2]) || 1;
  const scale = 2 / longest;
  const n = m.positions.length / 3;
  const pos = new Float32Array(n * 3);
  for (let v = 0; v < n; v++) for (let a = 0; a < 3; a++) pos[v * 3 + a] = (m.positions[v * 3 + a] - c[a]) * scale;
  const idx = triangulate(m);
  const nf = m.faceStart.length - 1;
  const triPoly = new Uint32Array(idx.length / 3);
  const triOffsets = new Uint32Array(nf + 1);
  let t = 0;
  for (let f = 0; f < nf; f++) { triOffsets[f] = t; const k = Math.max(0, m.faceStart[f + 1] - m.faceStart[f] - 2); for (let i = 0; i < k; i++) triPoly[t++] = f; }
  triOffsets[nf] = t;
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
  g.setIndex(new THREE.BufferAttribute(idx, 1));
  g.computeVertexNormals();
  g.computeBoundingSphere();
  return { idx, triOffsets, center: c, scale, geometry: g, triPoly, pos };
}

function edgesGeometry(pos: Float32Array, pairs: Uint32Array): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry();
  const out = new Float32Array(pairs.length * 3);
  for (let i = 0; i < pairs.length; i++) { out[i * 3] = pos[pairs[i] * 3]; out[i * 3 + 1] = pos[pairs[i] * 3 + 1]; out[i * 3 + 2] = pos[pairs[i] * 3 + 2]; }
  g.setAttribute("position", new THREE.BufferAttribute(out, 3));
  return g;
}
/** pole colours: valence below the regular one = warm (yellow → red the lower it is), above = cool (green → blue the higher). Density is shown, not hidden. */
function poleColors(valence: ArrayLike<number>, regular: number): Float32Array {
  const out = new Float32Array(valence.length * 3);
  for (let i = 0; i < valence.length; i++) {
    const d = valence[i] - regular;
    let r: number, g: number, b: number;
    if (d < 0) { const k = Math.min(1, -d / 3); r = 1; g = 0.84 - 0.6 * k; b = 0.3 - 0.2 * k; } else { const k = Math.min(1, d / 6); r = 0.4 - 0.3 * k; g = 0.95 - 0.35 * k; b = 0.55 + 0.45 * k; }
    out[i * 3] = r; out[i * 3 + 1] = g; out[i * 3 + 2] = b;
  }
  return out;
}
function pointsGeometry(pos: Float32Array, verts: ArrayLike<number>, colors?: Float32Array): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry();
  const out = new Float32Array(verts.length * 3);
  for (let i = 0; i < verts.length; i++) { out[i * 3] = pos[verts[i] * 3]; out[i * 3 + 1] = pos[verts[i] * 3 + 1]; out[i * 3 + 2] = pos[verts[i] * 3 + 2]; }
  g.setAttribute("position", new THREE.BufferAttribute(out, 3));
  if (colors) g.setAttribute("color", new THREE.BufferAttribute(colors, 3));
  return g;
}
/** triangles of the listed polygons only (for n-gon / degenerate / selected-face highlights) */
function polyTrisGeometry(m: MeshModel, pos: Float32Array, polys: ArrayLike<number>): THREE.BufferGeometry {
  const idx: number[] = [];
  for (let i = 0; i < polys.length; i++) {
    const f = polys[i];
    if (f >= m.faceStart.length - 1) continue;
    const s = m.faceStart[f], e = m.faceStart[f + 1];
    for (let k = s + 1; k + 1 < e; k++) idx.push(m.faceIndex[s], m.faceIndex[k], m.faceIndex[k + 1]);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
  g.setIndex(idx);
  return g;
}

/** counts rendered frames (for the verification harness and the footer). Triangles are reported analytically from the visible geometry: WebGL's own render counters are
 *  reset by react-three-fiber before any user code can read them (found by the first headless run, which showed 0). */
const Probe: React.FC<{ onFrames: (n: number) => void }> = ({ onFrames }) => {
  const frames = useRef(0);
  useEffect(() => {
    let raf = 0;
    const tick = () => {
      frames.current++;
      if (frames.current === 3 || frames.current % 60 === 0) onFrames(frames.current);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [onFrames]);
  return null;
};

export interface MeshViewerProps {
  model: MeshModel;
  report: MeshReport;
  studies?: StudyView[];
  timings?: { parseMs: number; analyzeMs: number; totalMs: number; where: string };
  title?: string;
  height?: number;
}

const fmt = (x: number) => (Math.abs(x) >= 100 ? x.toFixed(1) : x.toPrecision(3));

export const MeshViewer: React.FC<MeshViewerProps> = ({ model, report, studies, timings, title, height = 460 }) => {
  const built = useMemo(() => buildGeometry(model, report), [model, report]);
  const [shaded, setShaded] = useState(true);
  const [wire, setWire] = useState(false);
  const [bbox, setBbox] = useState(true);
  const [show, setShow] = useState({ poles: true, boundary: true, nonManifold: true, ngons: true, degenerate: true });
  const bestAxis = report.symmetry[0] >= report.symmetry[1] && report.symmetry[0] >= report.symmetry[2] ? 0 : report.symmetry[1] >= report.symmetry[2] ? 1 : 2;
  const [symAxis, setSymAxis] = useState<"off" | "x" | "y" | "z">(report.symmetry[bestAxis] >= 0.9 ? (["x", "y", "z"] as const)[bestAxis] : "off"); // shown by default when the mesh really is symmetric
  const [picked, setPicked] = useState<number | null>(null);
  const groups = model.groups ?? [];
  const [groupOff, setGroupOff] = useState<Record<number, boolean>>({});
  const [colourGroups, setColourGroups] = useState(true);
  const [frames, setFrames] = useState(0);
  const [xray, setXray] = useState(true);
  const bus = useViewerSelection();

  // one geometry per group (OBJ object / glTF primitive), sharing the position buffer — parts are RELATIONSHIPS in the file and stay separately toggleable and selectable
  const groupGeos = useMemo(() => groups.map((g) => {
    const geo = new THREE.BufferGeometry();
    geo.setAttribute("position", built.geometry.getAttribute("position"));
    geo.setAttribute("normal", built.geometry.getAttribute("normal"));
    geo.setIndex(new THREE.BufferAttribute(built.idx.subarray(built.triOffsets[g.faceStart] * 3, built.triOffsets[g.faceEnd] * 3), 1));
    return { geo, triBase: built.triOffsets[g.faceStart] };
  }), [groups, built]);
  const lineGeo = useMemo(() => (model.lineIndex ? edgesGeometry(built.pos, model.lineIndex) : null), [model, built]);
  const pointGeo = useMemo(() => (model.pointIndex ? pointsGeometry(built.pos, model.pointIndex) : null), [model, built]);
  const ov = useMemo(() => ({
    poles: pointsGeometry(built.pos, report.poleVertices, poleColors(report.poleValence, report.regularValence)),
    boundary: edgesGeometry(built.pos, report.boundaryEdges),
    nonManifold: edgesGeometry(built.pos, report.nonManifoldEdges),
    ngons: polyTrisGeometry(model, built.pos, report.ngonList),
    degenerate: polyTrisGeometry(model, built.pos, report.degenerateList),
  }), [built, model, report]);

  // selection: own click, or one published on the bus by a graph panel (face / vertex ids)
  const external = bus && bus.source !== "mesh-viewer" ? bus : null;
  const selFaces = useMemo(() => (picked !== null ? [picked] : external?.kind === "face" ? external.ids : []), [picked, external]);
  const selVerts = useMemo(() => (external?.kind === "vertex" ? external.ids.filter((v) => v < built.pos.length / 3) : []), [external, built]);
  const selGeo = useMemo(() => polyTrisGeometry(model, built.pos, selFaces), [model, built, selFaces]);
  const selPts = useMemo(() => pointsGeometry(built.pos, selVerts), [built, selVerts]);

  const sceneTriangles = (shaded ? built.geometry.index!.count / 3 : 0) + (wire ? built.geometry.index!.count / 3 : 0);
  useEffect(() => {
    const w = window as any;
    w.__meshViewer = {
      vertices: report.vertexCount, faces: report.faceCount, poles: report.poleVertices.length, boundaryEdges: report.boundaryEdges.length / 2,
      nonManifoldEdges: report.nonManifoldEdges.length / 2, ngons: report.ngonFaces, closed: report.closed, oriented: report.oriented,
      render: { frames, triangles: sceneTriangles }, timings,
    };
  }, [report, frames, sceneTriangles, timings]);

  const onClick = (e: ThreeEvent<MouseEvent>) => {
    if (e.faceIndex == null) return;
    e.stopPropagation();
    const poly = built.triPoly[e.faceIndex];
    setPicked(poly);
    setViewerSelection({ source: "mesh-viewer", kind: "face", ids: [poly], label: `polygon ${poly}` });
  };
  const jump = (kind: string, ids: ArrayLike<number>, label: string) => {
    if (kind === "face") setPicked(ids.length ? ids[0] : null);
    setViewerSelection({ source: "mesh-viewer", kind, ids: Array.from(ids), label });
  };

  const [dx, dy, dz] = report.dimensions;
  const symMat = useMemo(() => new THREE.MeshBasicMaterial({ color: 0x4fc3f7, transparent: true, opacity: 0.18, side: THREE.DoubleSide }), []);
  const symRot: [number, number, number] = symAxis === "x" ? [0, Math.PI / 2, 0] : symAxis === "y" ? [Math.PI / 2, 0, 0] : [0, 0, 0];

  const row = (label: string, count: number, on: boolean, toggle: () => void, color: string, onJump?: () => void) => (
    <div key={label} style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 11.5, padding: "1px 0" }}>
      <input type="checkbox" checked={on} onChange={toggle} />
      <span style={{ width: 9, height: 9, background: color, display: "inline-block", borderRadius: 2 }} />
      <button onClick={onJump} disabled={!count} title="select these in the viewer (published on the selection bus)" style={{ all: "unset", cursor: count ? "pointer" : "default", color: count ? C_TEXT : C_MUTED }}>
        {label}
      </button>
      <span style={{ color: C_MUTED, marginLeft: "auto" }}>{count.toLocaleString()}</span>
    </div>
  );

  return (
    <div style={{ display: "flex", gap: 10, flexWrap: "wrap", alignItems: "stretch" }}>
      <div style={{ flex: "1 1 420px", minWidth: 300, border: `1px solid ${C_BORDER}`, borderRadius: 8, overflow: "hidden", background: "#12161c", position: "relative" }}>
        <div style={{ height }} data-testid="mesh-canvas">
          <Canvas camera={{ position: [3.3, 2.5, 3.9], fov: 45, near: 0.01, far: 100 }} gl={{ preserveDrawingBuffer: true, antialias: true }} onPointerMissed={() => { setPicked(null); }}>
            <color attach="background" args={["#12161c"]} />
            <ambientLight intensity={0.55} />
            <directionalLight position={[3, 4, 2]} intensity={1.1} />
            <directionalLight position={[-3, -2, -2]} intensity={0.35} />
            {shaded && groups.length === 0 && (
              <mesh geometry={built.geometry} onClick={onClick}>
                <meshStandardMaterial color="#9fb3c8" roughness={0.65} metalness={0.05} side={THREE.DoubleSide} polygonOffset polygonOffsetFactor={1} polygonOffsetUnits={1} />
              </mesh>
            )}
            {shaded && groups.length > 0 && groupGeos.map((g, i) => !groupOff[i] && (
              <mesh key={i} geometry={g.geo} onClick={(e) => { if (e.faceIndex == null) return; e.stopPropagation(); const poly = built.triPoly[g.triBase + e.faceIndex]; setPicked(poly); setViewerSelection({ source: "mesh-viewer", kind: "face", ids: [poly], label: `polygon ${poly} in ${groups[i].name}` }); }}>
                <meshStandardMaterial color={colourGroups ? `hsl(${(i * 137.5) % 360}, 45%, 62%)` : "#9fb3c8"} roughness={0.65} metalness={0.05} side={THREE.DoubleSide} polygonOffset polygonOffsetFactor={1} polygonOffsetUnits={1} />
              </mesh>
            ))}
            {lineGeo && <lineSegments geometry={lineGeo}><lineBasicMaterial color="#b0bec5" /></lineSegments>}
            {pointGeo && <points geometry={pointGeo}><pointsMaterial color="#b0bec5" size={0.02} sizeAttenuation /></points>}
            {wire && (
              <mesh geometry={built.geometry}>
                <meshBasicMaterial color="#5b6b7c" wireframe />
              </mesh>
            )}
            {bbox && <box3Helper args={[new THREE.Box3(new THREE.Vector3(-(dx * built.scale) / 2, -(dy * built.scale) / 2, -(dz * built.scale) / 2), new THREE.Vector3((dx * built.scale) / 2, (dy * built.scale) / 2, (dz * built.scale) / 2))]} />}
            {show.ngons && report.ngonList.length > 0 && <mesh geometry={ov.ngons}><meshBasicMaterial color="#ffb74d" side={THREE.DoubleSide} polygonOffset polygonOffsetFactor={-1} polygonOffsetUnits={-1} /></mesh>}
            {show.degenerate && report.degenerateList.length > 0 && <mesh geometry={ov.degenerate}><meshBasicMaterial color="#ff5252" side={THREE.DoubleSide} polygonOffset polygonOffsetFactor={-2} polygonOffsetUnits={-2} /></mesh>}
            {show.boundary && report.boundaryEdges.length > 0 && <lineSegments geometry={ov.boundary} renderOrder={5}><lineBasicMaterial color="#ff4081" depthTest={!xray} /></lineSegments>}
            {show.nonManifold && report.nonManifoldEdges.length > 0 && <lineSegments geometry={ov.nonManifold} renderOrder={5}><lineBasicMaterial color="#ffee58" depthTest={!xray} /></lineSegments>}
            {show.poles && report.poleVertices.length > 0 && <points geometry={ov.poles} renderOrder={6}><pointsMaterial vertexColors size={Math.max(0.008, Math.min(0.1, 1.2 / Math.sqrt(report.poleVertices.length || 1)))} sizeAttenuation depthTest={!xray} /></points>}
            {selFaces.length > 0 && <mesh geometry={selGeo}><meshBasicMaterial color="#40c4ff" side={THREE.DoubleSide} polygonOffset polygonOffsetFactor={-3} polygonOffsetUnits={-3} /></mesh>}
            {selVerts.length > 0 && <points geometry={selPts} renderOrder={7}><pointsMaterial color="#40c4ff" size={0.09} sizeAttenuation depthTest={!xray} /></points>}
            {symAxis !== "off" && <mesh rotation={symRot} material={symMat}><planeGeometry args={[2.4, 2.4]} /></mesh>}
            <OrbitControls makeDefault enableDamping dampingFactor={0.12} />
            <Probe onFrames={setFrames} />
          </Canvas>
        </div>
        <div style={{ position: "absolute", left: 8, top: 6, fontSize: 11, color: "#9fb3c8", pointerEvents: "none" }}>
          {title ?? model.name} · {model.format} · {dx.toPrecision(4)} × {dy.toPrecision(4)} × {dz.toPrecision(4)}
        </div>
      </div>

      <div style={{ flex: "0 1 300px", minWidth: 240, fontSize: 12, color: C_TEXT }}>
        <div style={{ fontWeight: 700, marginBottom: 4 }}>Geometry (measured from the raw file)</div>
        <div style={{ color: C_MUTED, lineHeight: 1.5 }}>
          {report.vertexCount.toLocaleString()} vertices{report.unreferencedVertices ? ` (${report.unreferencedVertices.toLocaleString()} unused by any face — kept, ignored in the measurements)` : ""} · {report.faceCount.toLocaleString()} faces ({report.quadFaces.toLocaleString()} quads, {report.triFaces.toLocaleString()} tris, {report.ngonFaces.toLocaleString()} n-gons)<br />
          {report.closed ? "watertight" : "open"} · {report.oriented ? "consistent winding" : "inconsistent / open winding"}{report.volume != null ? ` · volume ${fmt(report.volume)}` : ""}<br />
          edge length variation {report.edgeLengthCV.toFixed(2)} · symmetry x/y/z {report.symmetry.map((s) => s.toFixed(2)).join(" / ")} (exact, over {report.symmetrySampled.toLocaleString()} referenced vertices)<br />
          longest axis {report.longestAxis} · surface area {fmt(report.surfaceArea)}
        </div>
        <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>Overlays</div>
        {row("Pole vertices (valence ≠ " + report.regularValence + ")", report.poleVertices.length, show.poles, () => setShow({ ...show, poles: !show.poles }), "#69f0ae", () => jump("vertex", report.poleVertices, "pole vertices"))}
        {row("Boundary edges", report.boundaryEdges.length / 2, show.boundary, () => setShow({ ...show, boundary: !show.boundary }), "#ff4081")}
        {row("Non-manifold edges", report.nonManifoldEdges.length / 2, show.nonManifold, () => setShow({ ...show, nonManifold: !show.nonManifold }), "#ffee58")}
        {row("N-gon faces", report.ngonFaces, show.ngons, () => setShow({ ...show, ngons: !show.ngons }), "#ffb74d", () => jump("face", report.ngonList, "n-gon faces"))}
        {row("Degenerate faces", report.degenerateFaces, show.degenerate, () => setShow({ ...show, degenerate: !show.degenerate }), "#ff5252", () => jump("face", report.degenerateList, "degenerate faces"))}
        <div style={{ display: "flex", gap: 10, flexWrap: "wrap", marginTop: 6, fontSize: 11.5 }}>
          <label><input type="checkbox" checked={shaded} onChange={() => setShaded(!shaded)} /> shaded</label>
          <label><input type="checkbox" checked={wire} onChange={() => setWire(!wire)} /> wireframe</label>
          <label><input type="checkbox" checked={bbox} onChange={() => setBbox(!bbox)} /> bounding box</label>
          <label title="draw points and edges through the surface"><input type="checkbox" checked={xray} onChange={() => setXray(!xray)} /> x-ray overlays</label>
          <label>symmetry plane{" "}
            <select value={symAxis} onChange={(e) => setSymAxis(e.target.value as any)} style={{ fontSize: 11 }}>
              <option value="off">off</option><option value="x">x</option><option value="y">y</option><option value="z">z</option>
            </select>
          </label>
        </div>
        {selFaces.length > 0 && <div style={{ marginTop: 6, color: C_MUTED, fontSize: 11 }}>selected: {selFaces.length === 1 ? `polygon ${selFaces[0]} (${model.faceStart[selFaces[0] + 1] - model.faceStart[selFaces[0]]} corners)` : `${selFaces.length} polygons`}{external ? ` — from ${external.source}` : ""}</div>}

        {(groups.length > 0 || model.materialRuns || model.lineIndex || model.pointIndex) && (
          <>
            <div style={{ fontWeight: 700, margin: "10px 0 2px" }}>Parts in the file{groups.length ? ` (${groups.length})` : ""}</div>
            <div style={{ fontSize: 11, color: C_MUTED, marginBottom: 2 }}>
              {model.materialRuns ? `${model.materialRuns.length} material run(s) · ` : ""}{model.lineIndex ? `${(model.lineIndex.length / 2).toLocaleString()} line segment(s) · ` : ""}{model.pointIndex ? `${model.pointIndex.length.toLocaleString()} point(s)` : ""}
            </div>
            {groups.length > 0 && (
              <>
                <label style={{ fontSize: 11 }}><input type="checkbox" checked={colourGroups} onChange={() => setColourGroups(!colourGroups)} /> colour by part</label>
                <div style={{ maxHeight: 150, overflow: "auto", marginTop: 2 }}>
                  {groups.map((g, i) => (
                    <div key={i} style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 11.5 }}>
                      <input type="checkbox" checked={!groupOff[i]} onChange={() => setGroupOff({ ...groupOff, [i]: !groupOff[i] })} />
                      <span style={{ width: 9, height: 9, background: `hsl(${(i * 137.5) % 360}, 45%, 62%)`, display: "inline-block", borderRadius: 2 }} />
                      <button onClick={() => jump("face", Array.from({ length: g.faceEnd - g.faceStart }, (_, k) => g.faceStart + k), `part ${g.name}`)} style={{ all: "unset", cursor: "pointer" }} title="select every polygon of this part">{g.name}</button>
                      <span style={{ color: C_MUTED, marginLeft: "auto" }}>{(g.faceEnd - g.faceStart).toLocaleString()}</span>
                    </div>
                  ))}
                </div>
              </>
            )}
          </>
        )}
        <div style={{ fontWeight: 700, margin: "10px 0 2px" }}>In the graph</div>
        {!studies || studies.length === 0 ? (
          <div style={{ color: C_MUTED, fontSize: 11.5 }}>No recorded study for this file name (run <code>mesh_study</code> on it, or the host is not reachable). The numbers above are computed here from the raw file.</div>
        ) : (
          studies.map((s) => (
            <div key={s.id} style={{ marginBottom: 6, fontSize: 11.5 }}>
              <div style={{ color: C_TEXT }}>container {s.id} · {s.kind}</div>
              {s.summary.map((l, i) => <div key={i} style={{ color: C_MUTED }}>{l}</div>)}
            </div>
          ))
        )}
        <div style={{ marginTop: 8, fontSize: 10.5, color: C_MUTED }}>
          {timings ? `loaded in ${timings.totalMs.toFixed(0)} ms (parse ${timings.parseMs.toFixed(0)}, analyse ${timings.analyzeMs.toFixed(0)}, ${timings.where}) · ` : ""}
          {sceneTriangles.toLocaleString()} triangles in the scene · {frames} frames rendered
        </div>
      </div>
    </div>
  );
};

export default MeshViewer;
