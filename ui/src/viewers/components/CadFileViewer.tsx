/**
 * CadFileViewer — honest placeholder for B-rep CAD (STEP / IGES / BREP / FCStd). A B-rep has no triangles: drawing it natively needs a tessellation. There is NO tessellation tool
 * yet — `cad_tessellate` is PROPOSED (tools/cad-mcp, FreeCAD headless; the core is already written and verified in ui/tests/viewers/freecad_tessellate.py: the mesh it makes for a real
 * STEP is watertight and its volume matches the STEP's exact volume). Until the tool exists this viewer says so, offers to open a mesh exported from the part (STL / OBJ / glTF),
 * and shows what the CAD study already recorded in the graph for the file. It does not pretend to render the B-rep.
 */
import React, { useEffect, useState } from "react";
import { findStudiesFor } from "../data/studyLookup";
import type { StudyView } from "../geom/studyParse";
import MeshFileViewer from "./MeshFileViewer";

export const CadFileViewer: React.FC<{ file: File }> = ({ file }) => {
  const [studies, setStudies] = useState<StudyView[]>([]);
  const [mesh, setMesh] = useState<File | null>(null);
  useEffect(() => { let c = false; findStudiesFor(file.name).then((s) => { if (!c) setStudies(s); }); return () => { c = true; }; }, [file]);
  useEffect(() => { (window as any).__viewerReady = { viewer: "cad", honest: "needs-tessellation" }; }, []);
  return (
    <div style={{ fontSize: 12.5 }}>
      <div style={{ padding: 10, border: "1px solid #e8c14f", borderRadius: 8, color: "var(--color-text)", marginBottom: 8 }}>
        <b>{file.name}</b> is a B-rep (exact surfaces), not a mesh — it can only be drawn natively after tessellation, and no tessellation tool exists yet. <code>cad_tessellate</code> (FreeCAD headless → mesh) is proposed; its core is verified (a real STEP's mesh volume matches the STEP's exact volume). Meanwhile open a mesh exported from this part:{" "}
        <label style={{ textDecoration: "underline", cursor: "pointer" }}>choose a mesh<input type="file" accept=".stl,.obj,.ply,.gltf,.glb" style={{ display: "none" }} onChange={(e) => setMesh(e.target.files?.[0] ?? null)} /></label>
      </div>
      {mesh && <MeshFileViewer file={mesh} />}
      <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>In the graph</div>
      {studies.length === 0 ? <div style={{ color: "var(--color-text-muted)" }}>No recorded study for this file name (run <code>cad_study</code> / <code>cad_graph</code>).</div> : studies.map((s) => <div key={s.id} style={{ marginBottom: 4 }}><div>container {s.id} · {s.kind}</div>{s.summary.map((l, i) => <div key={i} style={{ color: "var(--color-text-muted)" }}>{l}</div>)}</div>)}
    </div>
  );
};
export default CadFileViewer;
