import { useEffect, useState } from "react";
import { parseMeshFile, type MeshModel } from "../geom/meshModel";
import { analyzeMesh, type MeshReport } from "../geom/meshTopology";

export interface MeshLoad {
  state: "idle" | "loading" | "ready" | "error";
  model?: MeshModel;
  report?: MeshReport;
  timings?: { parseMs: number; analyzeMs: number; totalMs: number; where: "worker" | "main-thread" };
  error?: string;
}

/** Load a mesh File: in a module Web Worker (UI never blocks); falls back to the main thread when workers are unavailable. */
export function useMeshLoader(file: File | null): MeshLoad {
  const [s, setS] = useState<MeshLoad>({ state: "idle" });
  useEffect(() => {
    if (!file) { setS({ state: "idle" }); return; }
    let cancelled = false;
    const t0 = performance.now();
    setS({ state: "loading" });
    const mainThread = async () => {
      try {
        const a = performance.now();
        const model = await parseMeshFile(file);
        const b = performance.now();
        const report = analyzeMesh(model);
        const c = performance.now();
        if (!cancelled) setS({ state: "ready", model, report, timings: { parseMs: b - a, analyzeMs: c - b, totalMs: c - t0, where: "main-thread" } });
      } catch (e) { if (!cancelled) setS({ state: "error", error: e instanceof Error ? e.message : String(e) }); }
    };
    let worker: Worker | null = null;
    try {
      worker = new Worker(new URL("../workers/meshWorker.ts", import.meta.url), { type: "module" });
      worker.onmessage = (e: MessageEvent) => {
        if (cancelled) return;
        if (e.data.error) setS({ state: "error", error: e.data.error });
        else setS({ state: "ready", model: e.data.model, report: e.data.report, timings: { ...e.data.timings, totalMs: performance.now() - t0, where: "worker" } });
      };
      worker.onerror = () => { worker?.terminate(); worker = null; void mainThread(); };
      worker.postMessage({ file });
    } catch { void mainThread(); }
    return () => { cancelled = true; worker?.terminate(); };
  }, [file]);
  return s;
}
