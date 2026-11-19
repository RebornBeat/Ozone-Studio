/**
 * ViewerWorkbench — the "Viewers" engine tab: drop or choose a file and the registry picks the NATIVE viewer for its type. Files come from the browser File API (works
 * in the desktop app and a plain browser) — the Electron files bridge returns TEXT only, so binary formats cannot go through it; text formats (OBJ, KiCad, SVG…) can be
 * opened from a project path when the bridge exists (readFileContent), see "open project file".
 */
import React, { Suspense, useCallback, useRef, useState } from "react";
import { VIEWERS, viewerForFile } from "../registry";
import { readFileContent } from "../../data/fileContent";
const LayeredViewer = React.lazy(() => import("./LayeredViewer"));

const C_MUTED = "var(--color-text-muted)";

export const ViewerWorkbench: React.FC = () => {
  const [file, setFile] = useState<File | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [over, setOver] = useState(false);
  const [path, setPath] = useState("");
  const [layered, setLayered] = useState(false);
  const input = useRef<HTMLInputElement>(null);

  const open = useCallback((f: File | undefined | null) => {
    setErr(null);
    if (!f) return;
    if (!viewerForFile(f.name)) { setErr(`No native viewer for '${f.name}'. Supported: ${VIEWERS.flatMap((v) => v.extensions).join(", ")}`); return; }
    setFile(f);
  }, []);

  const openProjectPath = async () => {
    setErr(null);
    try {
      const r = await readFileContent(path.trim());
      const name = path.trim().split("/").pop() ?? "file";
      open(new File([r.content], name));
    } catch (e) { setErr(e instanceof Error ? e.message : String(e)); }
  };

  const entry = file ? viewerForFile(file.name) : null;
  const Comp = entry?.component;
  return (
    <div>
      <div
        onDragOver={(e) => { e.preventDefault(); setOver(true); }}
        onDragLeave={() => setOver(false)}
        onDrop={(e) => { e.preventDefault(); setOver(false); open(e.dataTransfer.files?.[0]); }}
        onClick={() => input.current?.click()}
        style={{ border: `1.5px dashed ${over ? "#4fc3f7" : "var(--color-border-faint)"}`, borderRadius: 8, padding: "14px 10px", textAlign: "center", fontSize: 12.5, color: C_MUTED, cursor: "pointer", marginBottom: 8 }}
      >
        Drop a file here, or click to choose · {VIEWERS.filter((v) => v.status === "built").map((v) => `${v.label} (${v.extensions.join(" ")})`).join(" · ")}
        <input ref={input} type="file" style={{ display: "none" }} onChange={(e) => open(e.target.files?.[0])} />
      </div>
      <div style={{ display: "flex", gap: 6, marginBottom: 8, fontSize: 12 }}>
        <input value={path} onChange={(e) => setPath(e.target.value)} placeholder="…or a linked project file path (text formats, desktop app)" style={{ flex: 1, background: "var(--color-bg)", color: "var(--color-text)", border: "1px solid var(--color-border-faint)", borderRadius: 6, padding: "3px 8px" }} />
        <button onClick={openProjectPath} disabled={!path.trim()}>open project file</button>
      </div>
      <label style={{ fontSize: 12 }}><input type="checkbox" checked={layered} onChange={() => setLayered(!layered)} /> layered view (several files on one object: mesh + board + image)</label>
      {err && <div style={{ color: "#ff8a8a", fontSize: 12, marginBottom: 6 }}>{err}</div>}
      {layered && <Suspense fallback={null}><LayeredViewer /></Suspense>}
      {!layered && file && Comp && (
        <Suspense fallback={<div style={{ fontSize: 12, color: C_MUTED }}>Loading the {entry!.label} viewer…</div>}>
          <Comp file={file} />
        </Suspense>
      )}
    </div>
  );
};
export default ViewerWorkbench;
