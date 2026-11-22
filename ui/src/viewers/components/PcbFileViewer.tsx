import React, { useEffect, useState } from "react";
import { PcbViewer } from "./PcbViewer";
import { parseGerberOrDrill } from "../geom/gerber";
import { parsePcb, analyzePcb, buildOutline, type PcbModel, type PcbReport, type Outline } from "../geom/kicadPcb";
import { findStudiesFor } from "../data/studyLookup";
import type { StudyView } from "../geom/studyParse";

interface Loaded { model: PcbModel; report: PcbReport; outline: Outline; timings: { parseMs: number; analyzeMs: number; where: string } }

/** A .kicad_pcb File → worker parse + analysis → PcbViewer (main-thread fallback when workers are unavailable), plus the graph's studies for the file name. */
export const PcbFileViewer: React.FC<{ file: File }> = ({ file }) => {
  const [s, setS] = useState<{ state: "loading" | "ready" | "error"; data?: Loaded; error?: string }>({ state: "loading" });
  const [studies, setStudies] = useState<StudyView[]>([]);
  useEffect(() => {
    let cancelled = false;
    const isKicad = file.name.toLowerCase().endsWith(".kicad_pcb"); // Gerber / Excellon layer files (geom/gerber.ts, untested 2026-11-22) are parsed on the main thread
    setS({ state: "loading" });
    const main = async () => {
      try {
        const t0 = performance.now(); const text = await file.text(); const model = isKicad ? parsePcb(text) : parseGerberOrDrill(text, file.name); const t1 = performance.now();
        const report = analyzePcb(model); const outline = buildOutline(model.gfx);
        if (!cancelled) setS({ state: "ready", data: { model, report, outline, timings: { parseMs: t1 - t0, analyzeMs: performance.now() - t1, where: "main-thread" } } });
      } catch (e) { if (!cancelled) setS({ state: "error", error: e instanceof Error ? e.message : String(e) }); }
    };
    let w: Worker | null = null;
    if (!isKicad) void main();
    else try {
      w = new Worker(new URL("../workers/pcbWorker.ts", import.meta.url), { type: "module" });
      w.onmessage = (e: MessageEvent) => { if (cancelled) return; if (e.data.error) setS({ state: "error", error: e.data.error }); else setS({ state: "ready", data: { ...e.data, timings: { ...e.data.timings, where: "worker" } } }); };
      w.onerror = () => { w?.terminate(); w = null; void main(); };
      w.postMessage({ file });
    } catch { void main(); }
    findStudiesFor(file.name).then((st) => { if (!cancelled) setStudies(st); });
    return () => { cancelled = true; w?.terminate(); };
  }, [file]);
  if (s.state === "loading") return <div style={{ fontSize: 12, color: "var(--color-text-muted)" }}>Reading {file.name} ({(file.size / 1e6).toFixed(2)} MB) in a worker…</div>;
  if (s.state === "error" || !s.data) return <div style={{ fontSize: 12, color: "#ff8a8a" }}>Could not read {file.name}: {s.error}</div>;
  return (
    <>
      <div style={{ fontSize: 11, color: "var(--color-text-muted)", marginBottom: 4 }}>parsed in {s.data.timings.parseMs.toFixed(0)} ms, analysed in {s.data.timings.analyzeMs.toFixed(0)} ms ({s.data.timings.where})</div>
      <PcbViewer model={s.data.model} report={s.data.report} outline={s.data.outline} studies={studies} title={file.name} />
    </>
  );
};
export default PcbFileViewer;
