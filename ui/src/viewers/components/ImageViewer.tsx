/**
 * ImageViewer — NATIVE image viewer for the RAW pixels (decoded in the browser) with the picture's STRUCTURE drawn over it: the value zones the tile traversal found (boxes
 * coloured dark / mid / light; detail zones attached to their parent), the relationships between zones (adjacent + left_of / right_of / above / below), the tonal map (the raw
 * 32×32 chunk grid), a notan (two-value) overlay, the side the light comes from, colour temperature. The same measurements the image modality records into the graph
 * (assets/pipelines/modalities/image/art_study.rs), ported to ../geom/artStudy.ts and cross-checked against the Rust output. Nothing is capped.
 */
import React, { useEffect, useMemo, useRef, useState } from "react";
import { studyImage, type ImageStudy } from "../geom/artStudy";
import type { StudyView } from "../geom/studyParse";
import { findStudiesFor } from "../data/studyLookup";
import { parseLineGraph, type LineGraph } from "../geom/lineGraph";
import { setViewerSelection, useViewerSelection } from "../selectionBus";

const CLS = { dark: "#42a5f5", mid: "#ffd54f", light: "#ef5350" } as const;
const TONE = { 0: "#1a237e", 1: "#808080", 2: "#fafafa" } as const;

export const ImageViewer: React.FC<{ file: File }> = ({ file }) => {
  const [url, setUrl] = useState<string | null>(null);
  const [study, setStudy] = useState<ImageStudy | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [studies, setStudies] = useState<StudyView[]>([]);
  const [show, setShow] = useState({ zones: true, details: true, links: true, parents: true, tonal: false, notan: false, light: true });
  const [sel, setSel] = useState<number | null>(null);
  const [lines, setLines] = useState<LineGraph | null>(null);
  const [showLines, setShowLines] = useState({ segments: true, chains: true, rays: true });
  const attachLines = async (f: File | undefined) => { if (f) { try { setLines(parseLineGraph(JSON.parse(await f.text()))); } catch { setLines(null); } } };
  useEffect(() => { const u = new URLSearchParams(location.search).get("graph"); if (u) fetch(u).then((r) => r.json()).then((j) => setLines(parseLineGraph(j))).catch(() => undefined); }, []); // harness hook: ?graph=<url of a lines-graph JSON>
  const notanRef = useRef<HTMLCanvasElement>(null);
  const bus = useViewerSelection();
  const extSel = bus && bus.source !== "image-viewer" && bus.kind === "zone" ? bus.ids[0] : null;

  useEffect(() => {
    let dead = false; let u: string | null = null;
    (async () => {
      try {
        u = URL.createObjectURL(file); setUrl(u);
        // raw pixel values for the ANALYSIS (the displayed <img> stays colour-managed): the browser otherwise converts images with an embedded colour profile before we can read them,
        // which shifted a real painting's luminance by ~0.06 and its tile classes by 14% against the pipeline's raw decode (found by the cross-check)
        const bmp = await createImageBitmap(file, { colorSpaceConversion: "none" });
        const c = document.createElement("canvas"); c.width = bmp.width; c.height = bmp.height;
        const ctx = c.getContext("2d", { willReadFrequently: true })!; ctx.drawImage(bmp, 0, 0);
        const px = ctx.getImageData(0, 0, bmp.width, bmp.height);
        const t0 = performance.now();
        const s = studyImage(px.data, bmp.width, bmp.height);
        if (dead) return;
        setStudy(s);
        (window as any).__imageStudy = { ms: performance.now() - t0, width: s.width, height: s.height, zones: s.zones.length, links: s.zoneLinks.length, key: s.key, centres: s.centres, side: s.light.side, temperature: s.temperature.relationship, notanDarkShare: s.notanDarkShare, grid: Array.from(s.tileGrid.classes), zoneSummary: s.zones.map((z) => [z.value_class, z.tiles, z.scale, z.parent]) };
        (window as any).__viewerReady = { viewer: "image", zones: s.zones.length, links: s.zoneLinks.length };
        // notan overlay at <= 256 px
        const k = Math.min(1, 256 / Math.max(bmp.width, bmp.height)); const w = Math.max(1, Math.floor(bmp.width * k)), h = Math.max(1, Math.floor(bmp.height * k));
        const tmp = document.createElement("canvas"); tmp.width = w; tmp.height = h; const tctx = tmp.getContext("2d", { willReadFrequently: true })!; tctx.drawImage(bmp, 0, 0, w, h);
        const d = tctx.getImageData(0, 0, w, h);
        for (let i = 0; i < w * h; i++) { const L = (0.2126 * d.data[i * 4] + 0.7152 * d.data[i * 4 + 1] + 0.0722 * d.data[i * 4 + 2]) / 255; const v = L <= s.notanThreshold ? 0 : 255; d.data[i * 4] = d.data[i * 4 + 1] = d.data[i * 4 + 2] = v; d.data[i * 4 + 3] = 255; }
        const nc = notanRef.current; if (nc) { nc.width = w; nc.height = h; nc.getContext("2d")!.putImageData(d, 0, 0); }
      } catch (e) { if (!dead) setErr(e instanceof Error ? e.message : String(e)); }
    })();
    findStudiesFor(file.name).then((x) => { if (!dead) setStudies(x); });
    return () => { dead = true; if (u) URL.revokeObjectURL(u); };
  }, [file]);

  const selected = extSel ?? sel;
  const pick = (i: number) => { setSel(i); setViewerSelection({ source: "image-viewer", kind: "zone", ids: [i], label: `zone ${i}` }); };
  const tonalRects = useMemo(() => {
    if (!study) return null;
    const { cols, rows, classes } = study.tileGrid;
    return Array.from(classes, (c, t) => <rect key={t} x={(t % cols) / cols} y={Math.floor(t / cols) / rows} width={1 / cols} height={1 / rows} fill={TONE[c as 0 | 1 | 2]} fillOpacity={0.55} />);
  }, [study]);
  if (err) return <div style={{ color: "#ff8a8a", fontSize: 12 }}>Could not read {file.name}: {err}</div>;
  const ar = study ? study.width / study.height : 1;
  const hair = 0.002;
  return (
    <div style={{ display: "flex", gap: 10, flexWrap: "wrap", alignItems: "flex-start" }}>
      <div style={{ flex: "1 1 460px", minWidth: 300, position: "relative", maxWidth: 820, aspectRatio: String(ar), background: "#10151c", borderRadius: 8, overflow: "hidden" }}>
        {url && <img src={url} alt={file.name} style={{ position: "absolute", inset: 0, width: "100%", height: "100%", objectFit: "fill" }} />}
        <canvas ref={notanRef} style={{ position: "absolute", inset: 0, width: "100%", height: "100%", opacity: show.notan ? 0.65 : 0, pointerEvents: "none", imageRendering: "pixelated" }} />
        {study && (
          <svg viewBox="0 0 1 1" preserveAspectRatio="none" style={{ position: "absolute", inset: 0, width: "100%", height: "100%" }} data-testid="image-overlay">
            {show.tonal && tonalRects}
            {show.zones && study.zones.map((z, i) => (z.scale === "detail" && !show.details ? null : (
              <rect key={i} x={z.bbox[0]} y={z.bbox[1]} width={z.bbox[2] - z.bbox[0]} height={z.bbox[3] - z.bbox[1]} fill={CLS[z.value_class]} fillOpacity={selected === i ? 0.35 : 0.1} stroke={CLS[z.value_class]} strokeWidth={selected === i ? hair * 3 : hair} strokeDasharray={z.scale === "detail" ? `${hair * 4} ${hair * 3}` : undefined} vectorEffect="non-scaling-stroke" onClick={() => pick(i)} style={{ cursor: "pointer" }}>
                <title>{`${z.value_class} zone ${i} · ${z.scale} · ${(z.area_share * 100).toFixed(1)}% · mean luminance ${z.mean_luminance.toFixed(2)}`}</title>
              </rect>)))}
            {show.links && study.zoneLinks.map((l, i) => <line key={i} x1={study.zones[l.a].centroid[0]} y1={study.zones[l.a].centroid[1]} x2={study.zones[l.b].centroid[0]} y2={study.zones[l.b].centroid[1]} stroke="#fff" strokeOpacity={0.55} strokeWidth={hair} vectorEffect="non-scaling-stroke"><title>{`zone ${l.a} ${l.a_is.replace("_", " ")} zone ${l.b} (${l.shared_tile_edges} shared tile edges)`}</title></line>)}
            {show.parents && study.zones.map((z, i) => z.parent == null ? null : <line key={"p" + i} x1={z.centroid[0]} y1={z.centroid[1]} x2={study.zones[z.parent].centroid[0]} y2={study.zones[z.parent].centroid[1]} stroke="#b0bec5" strokeDasharray={`${hair * 2} ${hair * 2}`} strokeWidth={hair} vectorEffect="non-scaling-stroke"><title>{`zone ${i} is part of zone ${z.parent}`}</title></line>)}
            {lines && lines.width > 0 && (() => {
              const W = lines.width, H = lines.height; const byId = new Map(lines.segments.map((x) => [x.id, x]));
              const hue = (c: number | null) => (c == null ? "#ffffff" : `hsl(${(c * 47) % 360}, 80%, 62%)`);
              const clip = (ax: number, ay: number, bx: number, by: number): [number, number, number, number] | null => { // Liang–Barsky to [0,W]×[0,H]
                let t0 = 0, t1 = 1; const dx = bx - ax, dy = by - ay;
                for (const [p, q] of [[-dx, ax], [dx, W - ax], [-dy, ay], [dy, H - ay]] as const) { if (p === 0) { if (q < 0) return null; } else { const r = q / p; if (p < 0) { if (r > t1) return null; if (r > t0) t0 = r; } else { if (r < t0) return null; if (r < t1) t1 = r; } } }
                return [ax + t0 * dx, ay + t0 * dy, ax + t1 * dx, ay + t1 * dy];
              };
              return (
                <g>
                  {showLines.segments && lines.segments.map((g) => <line key={g.id} x1={g.x1 / W} y1={g.y1 / H} x2={g.x2 / W} y2={g.y2 / H} stroke={showLines.chains ? hue(g.chain) : "#fff"} strokeWidth={hair * 1.6} vectorEffect="non-scaling-stroke" strokeOpacity={0.9} />)}
                  {showLines.rays && lines.vanishing.map((v) => v.segments.map((sid) => { const g = byId.get(sid); if (!g) return null; const near = Math.hypot(g.x1 - v.x, g.y1 - v.y) < Math.hypot(g.x2 - v.x, g.y2 - v.y) ? [g.x1, g.y1] : [g.x2, g.y2]; const c = clip(near[0], near[1], v.x, v.y); return c ? <line key={v.id + "-" + sid} x1={c[0] / W} y1={c[1] / H} x2={c[2] / W} y2={c[3] / H} stroke="#00e5ff" strokeOpacity={0.45} strokeWidth={hair} strokeDasharray={`${hair * 5} ${hair * 4}`} vectorEffect="non-scaling-stroke" /> : null; }))}
                  {lines.vanishing.filter((v) => v.inside).map((v) => <g key={"vp" + v.id} stroke="#ff1744" strokeWidth={hair * 2.5} vectorEffect="non-scaling-stroke"><line x1={v.x / W - 0.015} y1={v.y / H} x2={v.x / W + 0.015} y2={v.y / H} /><line x1={v.x / W} y1={v.y / H - 0.015} x2={v.x / W} y2={v.y / H + 0.015} /><title>{`vanishing point (${v.x.toFixed(0)}, ${v.y.toFixed(0)}) · ${v.supporters} segments`}</title></g>)}
                </g>
              );
            })()}
            {show.light && study.light.side !== "no clear side" && (() => { const left = study.light.side === "from the left"; const x0 = left ? 0.06 : 0.94, x1 = left ? 0.2 : 0.8; return <g stroke="#fff176" strokeWidth={0.008} fill="#fff176"><line x1={x0} y1={0.08} x2={x1} y2={0.08} /><polygon points={`${x1},0.08 ${x1 + (left ? -0.025 : 0.025)},0.065 ${x1 + (left ? -0.025 : 0.025)},0.095`} /></g>; })()}
          </svg>
        )}
      </div>
      <div style={{ flex: "0 1 320px", minWidth: 250, fontSize: 12, color: "var(--color-text)" }}>
        <div style={{ fontWeight: 700, marginBottom: 4 }}>Structure (measured from the raw pixels)</div>
        {!study ? <div style={{ color: "var(--color-text-muted)" }}>Reading pixels…</div> : (
          <>
            <div style={{ color: "var(--color-text-muted)", lineHeight: 1.5 }}>
              {study.width}×{study.height} · {study.key} (mean {study.mean.toFixed(2)}, range {study.range.toFixed(2)})<br />
              notan: {(study.notanDarkShare * 100).toFixed(0)}% on the dark side of {study.notanThreshold.toFixed(2)}<br />
              {study.zones.length} value zones ({study.zones.filter((z) => z.scale === "detail").length} detail) · {study.zoneLinks.length} relationships · {study.tileGrid.unlistedTiles} single tiles kept only in the raw grid<br />
              light {study.light.side} (strength {study.light.sideStrength.toFixed(2)}) · {study.temperature.relationship}
            </div>
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap", margin: "6px 0", fontSize: 11.5 }}>
              {(Object.keys(show) as (keyof typeof show)[]).map((k) => <label key={k}><input type="checkbox" checked={show[k]} onChange={() => setShow({ ...show, [k]: !show[k] })} /> {k}</label>)}
            </div>
            <div style={{ maxHeight: 180, overflow: "auto" }}>
              {study.zones.map((z, i) => (
                <div key={i} style={{ display: "flex", gap: 6, fontSize: 11.5, background: selected === i ? "rgba(79,195,247,.15)" : undefined }}>
                  <span style={{ width: 9, height: 9, background: CLS[z.value_class], display: "inline-block", borderRadius: 2, marginTop: 3 }} />
                  <button onClick={() => pick(i)} style={{ all: "unset", cursor: "pointer" }}>{z.value_class} {z.scale}{z.parent != null ? ` of ${z.parent}` : ""}</button>
                  <span style={{ marginLeft: "auto", color: "var(--color-text-muted)" }}>{(z.area_share * 100).toFixed(1)}%</span>
                </div>
              ))}
            </div>
          </>
        )}
        <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>Lines, chains, vanishing points</div>
        <label style={{ fontSize: 11.5, cursor: "pointer", textDecoration: "underline" }}>attach a lines graph (graph-mcp lines extractor JSON)<input type="file" accept=".json" style={{ display: "none" }} onChange={(e) => attachLines(e.target.files?.[0])} /></label>
        {lines && (
          <div style={{ fontSize: 11.5 }}>
            <div style={{ color: "var(--color-text-muted)" }}>{lines.segments.length} segments · {lines.chains.length} chains · {lines.vanishing.length} vanishing point(s)</div>
            <div style={{ display: "flex", gap: 8 }}>{(Object.keys(showLines) as (keyof typeof showLines)[]).map((k) => <label key={k}><input type="checkbox" checked={showLines[k]} onChange={() => setShowLines({ ...showLines, [k]: !showLines[k] })} /> {k}</label>)}</div>
            {lines.vanishing.map((v) => <div key={v.id}>VP {v.id}: ({v.x.toFixed(0)}, {v.y.toFixed(0)}){v.inside ? "" : " outside the picture"} · {v.supporters} segments</div>)}
          </div>
        )}
        <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>In the graph</div>
        {studies.length === 0 ? <div style={{ color: "var(--color-text-muted)", fontSize: 11.5 }}>No recorded study for this file name (run <code>art_study</code> / <code>visual_graph</code> on it). Numbers above come from the raw pixels.</div> :
          studies.map((s) => <div key={s.id} style={{ fontSize: 11.5, marginBottom: 4 }}><div>container {s.id} · {s.kind}</div>{s.summary.map((l, i) => <div key={i} style={{ color: "var(--color-text-muted)" }}>{l}</div>)}</div>)}
      </div>
    </div>
  );
};
export default ImageViewer;
