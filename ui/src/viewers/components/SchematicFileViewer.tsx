import React, { useEffect, useState } from "react";
import { SchematicViewer } from "./SchematicViewer";
import { parseSch, type SchModel } from "../geom/kicadSch";

export const SchematicFileViewer: React.FC<{ file: File }> = ({ file }) => {
  const [s, setS] = useState<{ model?: SchModel; err?: string; ms?: number }>({});
  useEffect(() => { let dead = false; (async () => { try { const t0 = performance.now(); const model = parseSch(await file.text()); if (!dead) setS({ model, ms: performance.now() - t0 }); } catch (e) { if (!dead) setS({ err: e instanceof Error ? e.message : String(e) }); } })(); return () => { dead = true; }; }, [file]);
  if (s.err) return <div style={{ color: "#ff8a8a", fontSize: 12 }}>Could not read {file.name}: {s.err}</div>;
  if (!s.model) return <div style={{ fontSize: 12, color: "var(--color-text-muted)" }}>Reading {file.name}…</div>;
  return <>{s.model.notes.length > 0 && <div style={{ fontSize: 11, color: "#e8c14f" }}>{s.model.notes.join(" · ")}</div>}<SchematicViewer model={s.model} title={file.name} /></>;
};
export default SchematicFileViewer;
