/** Web Worker: parse a .kicad_pcb, analyse it and stitch its outline off the UI thread (a 5.8 MB board takes ~0.5-1.4 s). */
import { parsePcb, analyzePcb, buildOutline } from "../geom/kicadPcb";
const ctx = self as unknown as { onmessage: (e: MessageEvent) => void; postMessage: (m: unknown) => void };
ctx.onmessage = async (e: MessageEvent<{ file: File }>) => {
  try {
    const t0 = performance.now();
    const model = parsePcb(await e.data.file.text());
    const t1 = performance.now();
    const report = analyzePcb(model);
    const outline = buildOutline(model.gfx);
    ctx.postMessage({ model, report, outline, timings: { parseMs: t1 - t0, analyzeMs: performance.now() - t1 } });
  } catch (err) { ctx.postMessage({ error: err instanceof Error ? err.message : String(err) }); }
};
