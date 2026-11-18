import React, { useEffect, useState } from "react";
import { useMeshLoader } from "./useMeshLoader";
import { MeshViewer } from "./MeshViewer";
import { findStudiesFor } from "../data/studyLookup";
import type { StudyView } from "../geom/studyParse";

/** A mesh File → worker parse + analysis → MeshViewer, plus the graph's studies for the file name. */
export const MeshFileViewer: React.FC<{ file: File }> = ({ file }) => {
  const load = useMeshLoader(file);
  const [studies, setStudies] = useState<StudyView[]>([]);
  useEffect(() => { let c = false; findStudiesFor(file.name).then((s) => { if (!c) setStudies(s); }); return () => { c = true; }; }, [file]);
  if (load.state === "loading") return <div style={{ fontSize: 12, color: "var(--color-text-muted)" }}>Reading {file.name} ({(file.size / 1e6).toFixed(1)} MB) in a worker…</div>;
  if (load.state === "error") return <div style={{ fontSize: 12, color: "#ff8a8a" }}>Could not read {file.name}: {load.error}</div>;
  if (load.state !== "ready" || !load.model || !load.report) return null;
  return (
    <>
      {load.model.notes.length > 0 && <div style={{ fontSize: 11, color: "#e8c14f", marginBottom: 4 }}>{load.model.notes.join(" · ")}</div>}
      <MeshViewer model={load.model} report={load.report} studies={studies} timings={load.timings} title={file.name} />
    </>
  );
};
export default MeshFileViewer;
