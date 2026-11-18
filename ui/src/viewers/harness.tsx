/**
 * Headless verification harness (NOT part of the app): loads `?file=<url>` into the registry's viewer and reports to document.title when the first frames rendered, so
 * Chromium --headless can screenshot / dump the DOM. Built by `npm run build:harness` into dist-harness/.
 */
import React, { Suspense, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { viewerForFile } from "./registry";

const q = new URLSearchParams(location.search);
const url = q.get("file") ?? "";
const name = q.get("name") ?? url.split("/").pop() ?? "file";

const App: React.FC = () => {
  const [file, setFile] = useState<File | null>(null);
  const [err, setErr] = useState("");
  useEffect(() => {
    fetch(url).then((r) => { if (!r.ok) throw new Error("HTTP " + r.status); return r.blob(); }).then((b) => setFile(new File([b], name))).catch((e) => { setErr(String(e)); document.title = "harness: ERROR " + e; });
  }, []);
  const entry = file ? viewerForFile(file.name) : null;
  const Comp = entry?.component;
  return (
    <div style={{ padding: 12, width: 1200 }}>
      {err && <div>{err}</div>}
      {file && !Comp && <div>no viewer for {file.name}</div>}
      {file && Comp && <Suspense fallback="loading"><Comp file={file} /></Suspense>}
    </div>
  );
};
createRoot(document.getElementById("root")!).render(<App />);

// report when a viewer has published its stats (mesh: window.__meshViewer.render.frames >= 3)
const t0 = performance.now();
const poll = setInterval(() => {
  const w = window as any;
  const m = w.__meshViewer;
  if (m && m.render && m.render.frames >= 3) { document.title = "harness: READY mesh " + JSON.stringify(m); clearInterval(poll); }
  else if (w.__viewerReady) { document.title = "harness: READY " + JSON.stringify(w.__viewerReady); clearInterval(poll); }
  else if (performance.now() - t0 > 120000) { document.title = "harness: TIMEOUT"; clearInterval(poll); }
}, 200);
