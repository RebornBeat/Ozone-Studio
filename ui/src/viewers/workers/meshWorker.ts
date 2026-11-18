/** Web Worker: parse a mesh file (streamed for OBJ) and analyse its topology off the UI thread; typed arrays are TRANSFERRED back, not copied. */
import { parseMeshFile } from "../geom/meshModel";
import { analyzeMesh } from "../geom/meshTopology";

const ctx = self as unknown as { onmessage: (e: MessageEvent) => void; postMessage: (m: unknown, t?: Transferable[]) => void };

ctx.onmessage = async (e: MessageEvent<{ file: File }>) => {
  try {
    const t0 = performance.now();
    const model = await parseMeshFile(e.data.file);
    const t1 = performance.now();
    const report = analyzeMesh(model);
    const t2 = performance.now();
    const tr: Transferable[] = [model.positions.buffer, model.faceStart.buffer, model.faceIndex.buffer];
    if (model.cornerUV) tr.push(model.cornerUV.buffer);
    for (const k of ["ngonList", "degenerateList", "boundaryEdges", "nonManifoldEdges", "poleVertices", "poleValence"] as const) tr.push((report as any)[k].buffer);
    if (model.lineIndex) tr.push(model.lineIndex.buffer);
    if (model.pointIndex) tr.push(model.pointIndex.buffer);
    ctx.postMessage({ model, report, timings: { parseMs: t1 - t0, analyzeMs: t2 - t1 } }, tr);
  } catch (err) {
    ctx.postMessage({ error: err instanceof Error ? err.message : String(err) });
  }
};
