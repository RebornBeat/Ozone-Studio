/**
 * PcbViewer — NATIVE board viewer for the RAW `.kicad_pcb` (parsed by ../geom/kicadPcb.ts). Vector SVG with pan / zoom over any scale (a micro-scale layout to a metre-scale
 * board: the view box is unbounded and stroke widths are true board widths), both sides (top / bottom — the bottom view is mirrored as a person would flip the board),
 * every layer the file declares (inner copper, silk, mask, paste, fab, courtyard, user layers … nothing is filtered), arcs and Bézier edges, board outline with cut-outs and slots
 * as a real filled shape, zones (filled polygons when the file has them), vias, pads of every shape, the stackup (flex materials flagged), and OVERLAYS: 100 nF decoupling
 * distances against the guide thresholds (≤ 3 mm / ≤ 10 mm / farther), DRC markers from a dropped kicad-cli JSON report, net highlight.
 * Nothing is capped or hidden by default; density is handled by drawing (tracks are merged into one path per layer and width), not by dropping items.
 * KiCad has no native rigid-flex / bend-area model: a flex board shows up here through its stackup materials and whatever the designer drew on user layers.
 */
import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { PcbModel, PcbReport, PcbGfx, DrcMarker, Outline } from "../geom/kicadPcb";
import { parseDrcReport } from "../geom/kicadPcb";
import type { StudyView } from "../geom/studyParse";
import { setViewerSelection, useViewerSelection } from "../selectionBus";
import type { BendRegion } from "../geom/bendMath";
const BendPreview3D = React.lazy(() => import("./BendPreview3D"));

const C_TEXT = "var(--color-text)";
const C_MUTED = "var(--color-text-muted)";
const C_BORDER = "var(--color-border-faint)";

const KNOWN: Record<string, string> = {
  "F.Cu": "#c83434", "B.Cu": "#4d7fc4", "In1.Cu": "#c2c200", "In2.Cu": "#b45eb4", "In3.Cu": "#41b4b4", "In4.Cu": "#b4b441",
  "F.SilkS": "#f2eda1", "F.Silkscreen": "#f2eda1", "B.SilkS": "#e8b2a7", "B.Silkscreen": "#e8b2a7", "F.Mask": "#d02090", "B.Mask": "#2fb0b0",
  "F.Paste": "#b0b0b0", "B.Paste": "#70c0c0", "F.CrtYd": "#ff26e2", "B.CrtYd": "#26e9ff", "F.Fab": "#afafaf", "B.Fab": "#585d84", "Edge.Cuts": "#d0d2cd",
  "Dwgs.User": "#c2c2c2", "Cmts.User": "#59d5f0", "Eco1.User": "#2edb34", "Eco2.User": "#e6dd2e", "Margin": "#ff26e2",
};
const hash = (s: string) => { let h = 0; for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0; return Math.abs(h); };
export const layerColor = (l: string) => KNOWN[l] ?? `hsl(${hash(l) % 360}, 55%, 60%)`;
const sideOf = (l: string): "top" | "bottom" | "both" => (l.startsWith("F.") ? "top" : l.startsWith("B.") ? "bottom" : "both");
const isCopper = (l: string) => l.endsWith(".Cu");
const layerOpacity = (l: string) => (/Mask|Paste/.test(l) ? 0.28 : /Fab|CrtYd/.test(l) ? 0.7 : 1);

/** SVG arc through three points (start, mid, end) */
function arcPath(sx: number, sy: number, mx: number, my: number, ex: number, ey: number): string {
  const d = 2 * (sx * (my - ey) + mx * (ey - sy) + ex * (sy - my));
  if (Math.abs(d) < 1e-12) return `M${sx} ${sy}L${ex} ${ey}`;
  const ux = ((sx * sx + sy * sy) * (my - ey) + (mx * mx + my * my) * (ey - sy) + (ex * ex + ey * ey) * (sy - my)) / d;
  const uy = ((sx * sx + sy * sy) * (ex - mx) + (mx * mx + my * my) * (sx - ex) + (ex * ex + ey * ey) * (mx - sx)) / d;
  const r = Math.hypot(sx - ux, sy - uy);
  const cross = (mx - sx) * (ey - sy) - (my - sy) * (ex - sx); // orientation of s → m → e in the y-down screen
  const sweep = cross > 0 ? 1 : 0;
  const a0 = Math.atan2(sy - uy, sx - ux), a1 = Math.atan2(my - uy, mx - ux), a2 = Math.atan2(ey - uy, ex - ux);
  const norm = (a: number) => { while (a < 0) a += 2 * Math.PI; return a % (2 * Math.PI); };
  const span = sweep ? norm(a2 - a0) : norm(a0 - a2);
  void a1;
  return `M${sx} ${sy}A${r} ${r} 0 ${span > Math.PI ? 1 : 0} ${sweep} ${ex} ${ey}`;
}
function gfxPath(g: PcbGfx): string {
  const p = g.pts;
  if (g.kind === "line") return `M${p[0]} ${p[1]}L${p[2]} ${p[3]}`;
  if (g.kind === "rect") return `M${p[0]} ${p[1]}L${p[2]} ${p[1]}L${p[2]} ${p[3]}L${p[0]} ${p[3]}Z`;
  if (g.kind === "arc") return arcPath(p[0], p[1], p[2], p[3], p[4], p[5]);
  if (g.kind === "curve") return `M${p[0]} ${p[1]}C${p[2]} ${p[3]} ${p[4]} ${p[5]} ${p[6]} ${p[7]}`;
  if (g.kind === "circle") { const r = Math.hypot(p[2] - p[0], p[3] - p[1]); return `M${p[0] - r} ${p[1]}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`; }
  let d = ""; for (let i = 0; i + 1 < p.length; i += 2) d += (i ? "L" : "M") + p[i] + " " + p[i + 1]; return d + "Z";
}
const polyPath = (pts: number[]) => { let d = ""; for (let i = 0; i + 1 < pts.length; i += 2) d += (i ? "L" : "M") + pts[i] + " " + pts[i + 1]; return d + "Z"; };

interface View { x: number; y: number; w: number; h: number }
const niceLen = (mm: number) => { const e = Math.pow(10, Math.floor(Math.log10(mm))); const m = mm / e; return (m >= 5 ? 5 : m >= 2 ? 2 : 1) * e; };
const fmtLen = (mm: number) => (mm >= 1 ? `${+mm.toPrecision(3)} mm` : mm >= 1e-3 ? `${+(mm * 1e3).toPrecision(3)} µm` : `${+(mm * 1e6).toPrecision(3)} nm`);

export interface PcbViewerProps {
  model: PcbModel;
  report: PcbReport;
  outline: Outline;
  studies?: StudyView[];
  title?: string;
  height?: number;
}

export const PcbViewer: React.FC<PcbViewerProps> = ({ model, report, outline, studies, title, height = 560 }) => {
  const svgRef = useRef<SVGSVGElement>(null);
  const [side, setSide] = useState<"both" | "top" | "bottom">("both");
  const flip = side === "bottom";
  const allLayers = useMemo(() => {
    const set = new Set<string>(model.layers);
    for (const t of model.tracks) set.add(t.layer);
    for (const g of model.gfx) set.add(g.layer);
    for (const f of model.footprints) { for (const g of f.gfx) set.add(g.layer); for (const p of f.pads) p.layers.forEach((l) => set.add(l)); }
    for (const z of model.zones) z.layers.forEach((l) => set.add(l));
    set.delete("*.Cu"); set.delete("*.Mask"); set.delete("F&B.Cu"); set.delete("");
    return [...set];
  }, [model]);
  const [off, setOff] = useState<Record<string, boolean>>({});
  const [show, setShow] = useState({ pads: true, tracks: true, vias: true, zones: true, labels: true, decoupling: true, drc: true, substrate: true });
  const [net, setNet] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [drc, setDrc] = useState<DrcMarker[]>([]);
  const [bends, setBends] = useState<BendRegion[]>([]);
  const [bendForm, setBendForm] = useState({ axis: "x" as "x" | "y", pos: 0, width: 5, angleDeg: 90 });
  const [preview, setPreview] = useState(false);
  const [view, setView] = useState<View>(() => { const [x0, y0, x1, y1] = model.bbox; const pad = Math.max(x1 - x0, y1 - y0) * 0.04 + 0.5; return { x: x0 - pad, y: y0 - pad, w: x1 - x0 + 2 * pad, h: y1 - y0 + 2 * pad }; });
  const [cursor, setCursor] = useState<[number, number] | null>(null);
  const bus = useViewerSelection();

  const visible = (l: string) => !off[l] && (side === "both" || sideOf(l) === "both" || sideOf(l) === side);
  const drawOrder = useMemo(() => {
    const ls = allLayers.slice();
    // draw the far side first so the near side lands on top; non-copper layers above copper
    const rank = (l: string) => (isCopper(l) ? (side === "bottom" ? (l === "B.Cu" ? 3 : l === "F.Cu" ? 1 : 2) : (l === "F.Cu" ? 3 : l === "B.Cu" ? 1 : 2)) : /Mask|Paste/.test(l) ? 4 : /Silk/.test(l) ? 5 : /Fab|CrtYd/.test(l) ? 6 : /Edge/.test(l) ? 7 : 6);
    return ls.sort((a, b) => rank(a) - rank(b));
  }, [allLayers, side]);

  // external selection (a graph panel / the schematic viewer publishes a net name or a component reference through `keys`)
  const ext = bus && bus.source !== "pcb-viewer" ? bus : null;
  useEffect(() => { if (ext?.kind === "net" && ext.keys?.[0]) setNet(ext.keys[0]); }, [ext]);
  const hotRefs = new Set<string>(ext?.kind === "component" ? ext.keys ?? [] : []);

  // merged tracks: one path per layer + width
  const trackPaths = useMemo(() => {
    const m = new Map<string, { layer: string; w: number; d: string }>();
    for (const t of model.tracks) { const k = `${t.layer}|${t.w}`; const e = m.get(k) ?? { layer: t.layer, w: t.w, d: "" }; e.d += `M${t.x1} ${t.y1}L${t.x2} ${t.y2}`; m.set(k, e); }
    for (const a of model.arcs) { const k = `${a.layer}|${a.w}`; const e = m.get(k) ?? { layer: a.layer, w: a.w, d: "" }; e.d += arcPath(a.sx, a.sy, a.mx, a.my, a.ex, a.ey); m.set(k, e); }
    return [...m.values()];
  }, [model]);
  const gfxPaths = useMemo(() => {
    const m = new Map<string, { layer: string; w: number; fill: boolean; d: string }>();
    const add = (g: PcbGfx) => { const k = `${g.layer}|${g.width}|${g.fill ? 1 : 0}`; const e = m.get(k) ?? { layer: g.layer, w: g.width, fill: !!g.fill, d: "" }; e.d += gfxPath(g); m.set(k, e); };
    for (const g of model.gfx) add(g);
    for (const f of model.footprints) for (const g of f.gfx) add(g);
    return [...m.values()];
  }, [model]);
  const netTracks = useMemo(() => {
    if (!net) return "";
    let d = "";
    for (const t of model.tracks) if (t.net === net) d += `M${t.x1} ${t.y1}L${t.x2} ${t.y2}`;
    for (const a of model.arcs) if (a.net === net) d += arcPath(a.sx, a.sy, a.mx, a.my, a.ex, a.ey);
    return d;
  }, [model, net]);

  const fitView = useCallback(() => { const [x0, y0, x1, y1] = model.bbox; const pad = Math.max(x1 - x0, y1 - y0) * 0.04 + 0.5; setView({ x: x0 - pad, y: y0 - pad, w: x1 - x0 + 2 * pad, h: y1 - y0 + 2 * pad }); }, [model]);
  const toBoard = (e: { clientX: number; clientY: number }, v: View): [number, number] => {
    const r = svgRef.current!.getBoundingClientRect();
    const k = Math.max(v.w / r.width, v.h / r.height); // preserveAspectRatio "meet"
    const ox = (r.width - v.w / k) / 2, oy = (r.height - v.h / k) / 2;
    let x = v.x + (e.clientX - r.left - ox) * k; const y = v.y + (e.clientY - r.top - oy) * k;
    if (flip) x = 2 * v.x + v.w - x; // mirrored view
    return [x, y];
  };
  const onWheel = (e: React.WheelEvent) => {
    e.preventDefault();
    const k = Math.exp(e.deltaY * 0.0015);
    const [bx, by] = toBoard(e, view);
    const vx = flip ? 2 * view.x + view.w - bx : bx;
    setView({ x: vx - (vx - view.x) * k, y: by - (by - view.y) * k, w: view.w * k, h: view.h * k });
  };
  const drag = useRef<{ x: number; y: number; v: View } | null>(null);
  const onDown = (e: React.PointerEvent) => { drag.current = { x: e.clientX, y: e.clientY, v: view }; (e.target as Element).setPointerCapture?.(e.pointerId); };
  const onMove = (e: React.PointerEvent) => {
    if (svgRef.current) setCursor(toBoard(e, view));
    const d = drag.current; if (!d) return;
    const r = svgRef.current!.getBoundingClientRect();
    const k = Math.max(d.v.w / r.width, d.v.h / r.height);
    setView({ ...d.v, x: d.v.x - (e.clientX - d.x) * k * (flip ? -1 : 1), y: d.v.y - (e.clientY - d.y) * k });
  };
  const onUp = () => { drag.current = null; };

  const pxMM = svgRef.current ? Math.max(view.w / svgRef.current.getBoundingClientRect().width, view.h / svgRef.current.getBoundingClientRect().height) : view.w / 900;
  const hair = pxMM; // 1 screen pixel in board units: used for hairlines and markers so they stay visible at any zoom
  const pickNet = (n: string | null) => { setNet(n); if (n) setViewerSelection({ source: "pcb-viewer", kind: "net", ids: [], keys: [n], label: `net ${n}` }); };
  const pickRef = (r: string) => setViewerSelection({ source: "pcb-viewer", kind: "component", ids: [], keys: [r], label: r });
  const locate = (x: number, y: number, span = 12) => setView({ x: x - span / 2, y: y - span / 2, w: span, h: span });

  const q = query.trim().toLowerCase();
  const foundRefs = q ? model.footprints.filter((f) => f.ref.toLowerCase() === q || f.value.toLowerCase().includes(q)).map((f) => f.ref) : [];
  const foundNet = q ? model.nets.find((n) => n.toLowerCase() === q) ?? null : null;
  useEffect(() => { if (foundNet) pickNet(foundNet); }, [foundNet]); // eslint-disable-line

  useEffect(() => { (window as any).__viewerReady = { viewer: "pcb", footprints: model.footprints.length, tracks: model.tracks.length, vias: model.vias.length, layers: allLayers.length, svgNodes: svgRef.current?.querySelectorAll("*").length ?? 0 }; });

  const thr = (d: number) => (d <= 3 ? "#69f0ae" : d <= 10 ? "#ffca28" : "#ff5252");
  const transform = flip ? `translate(${2 * view.x + view.w} 0) scale(-1 1)` : undefined;
  const dropDrc = async (f: File | undefined) => { if (!f) return; try { setDrc(parseDrcReport(JSON.parse(await f.text()))); } catch { setDrc([]); } };
  const sw = (w: number) => Math.max(w, hair * 0.6);

  return (
    <>
    <div style={{ display: "flex", gap: 10, flexWrap: "wrap", alignItems: "stretch" }}>
      <div style={{ flex: "1 1 520px", minWidth: 320, border: `1px solid ${C_BORDER}`, borderRadius: 8, overflow: "hidden", background: "#10151c", position: "relative" }}>
        <svg ref={svgRef} width="100%" height={height} viewBox={`${view.x} ${view.y} ${view.w} ${view.h}`} style={{ display: "block", touchAction: "none", cursor: drag.current ? "grabbing" : "grab", background: "#10151c" }}
          onWheel={onWheel} onPointerDown={onDown} onPointerMove={onMove} onPointerUp={onUp} onPointerLeave={() => { onUp(); setCursor(null); }} onDoubleClick={fitView} data-testid="pcb-svg">
          <g transform={transform}>
            {show.substrate && outline.loops.length > 0 && <path d={outline.loops.map(polyPath).join("")} fill={model.flex ? "#b8791f" : "#1b5e2e"} fillOpacity={0.75} fillRule="evenodd" stroke="none" />}
            {drawOrder.filter(visible).map((l) => (
              <g key={l} opacity={layerOpacity(l)}>
                {show.zones && model.zones.filter((z) => z.layers.includes(l)).map((z, i) => (
                  <path key={i} d={(z.filled.filter((f) => f.layer === l).length ? z.filled.filter((f) => f.layer === l).map((f) => polyPath(f.pts)) : z.outline.map(polyPath)).join("")} fill={layerColor(l)} fillOpacity={0.3} stroke={layerColor(l)} strokeOpacity={0.6} strokeWidth={hair} fillRule="evenodd" />
                ))}
                {show.tracks && trackPaths.filter((t) => t.layer === l).map((t, i) => <path key={i} d={t.d} fill="none" stroke={layerColor(l)} strokeWidth={sw(t.w)} strokeLinecap="round" strokeLinejoin="round" onClick={() => undefined} />)}
                {gfxPaths.filter((g) => g.layer === l).map((g, i) => <path key={i} d={g.d} fill={g.fill ? layerColor(l) : "none"} fillOpacity={g.fill ? 0.35 : 1} stroke={layerColor(l)} strokeWidth={sw(g.w || 0.1)} strokeLinecap="round" strokeLinejoin="round" />)}
                {show.pads && model.footprints.map((f, fi) => f.pads.filter((p) => p.layers.includes(l) || (p.layers.includes("*.Cu") && isCopper(l)) || (p.layers.includes("*.Mask") && /Mask/.test(l))).map((p, pi) => {
                  const hot = hotRefs.has(f.ref) || (net !== null && p.net === net);
                  const rx = p.shape === "circle" ? Math.min(p.w, p.h) / 2 : p.shape === "oval" ? Math.min(p.w, p.h) / 2 : p.shape === "roundrect" ? Math.min(p.w, p.h) * 0.25 : 0;
                  return <rect key={`${fi}-${pi}`} x={p.x - p.w / 2} y={p.y - p.h / 2} width={p.w} height={p.h} rx={rx} fill={layerColor(l)} stroke={hot ? "#fff" : "none"} strokeWidth={hot ? hair * 2 : 0} transform={p.rot ? `rotate(${-p.rot} ${p.x} ${p.y})` : undefined} onClick={(e) => { e.stopPropagation(); pickNet(p.net); pickRef(f.ref); }}><title>{`${f.ref} pad ${p.number}${p.net ? " · " + p.net : ""}`}</title></rect>;
                }))}
                {show.vias && model.vias.filter((v) => v.layers.includes(l) || v.layers.length === 0).map((v, i) => <circle key={i} cx={v.x} cy={v.y} r={v.size / 2} fill={layerColor(l)} stroke={net && v.net === net ? "#fff" : "none"} strokeWidth={hair * 2} onClick={(e) => { e.stopPropagation(); pickNet(v.net); }}><title>{`via${v.net ? " · " + v.net : ""}`}</title></circle>)}
              </g>
            ))}
            {show.pads && model.footprints.flatMap((f) => f.pads.filter((p) => p.drill > 0).map((p, i) => <circle key={f.ref + i} cx={p.x} cy={p.y} r={p.drill / 2} fill="#10151c" />))}
            {show.vias && model.vias.map((v, i) => <circle key={"vd" + i} cx={v.x} cy={v.y} r={v.drill / 2} fill="#10151c" />)}
            {net && netTracks && <path d={netTracks} fill="none" stroke="#fff" strokeOpacity={0.85} strokeWidth={Math.max(hair * 2, 0.15)} strokeLinecap="round" />}
            {bends.map((b) => <rect key={b.id} x={b.axis === "x" ? b.pos : model.bbox[0] - 5} y={b.axis === "y" ? b.pos : model.bbox[1] - 5} width={b.axis === "x" ? b.width : model.bbox[2] - model.bbox[0] + 10} height={b.axis === "y" ? b.width : model.bbox[3] - model.bbox[1] + 10} fill="#ffb74d" fillOpacity={0.18} stroke="#ffb74d" strokeWidth={hair * 1.5} strokeDasharray={`${hair * 8} ${hair * 5}`}><title>{`bend ${b.angleDeg}° · ${b.width} mm`}</title></rect>)}
            {show.decoupling && report.decoupling.map((d, i) => (
              <g key={"dc" + i}><line x1={d.capX} y1={d.capY} x2={d.icX} y2={d.icY} stroke={thr(d.distance)} strokeWidth={hair * 1.5} strokeDasharray={`${hair * 6} ${hair * 4}`} /><circle cx={d.capX} cy={d.capY} r={hair * 5} fill="none" stroke={thr(d.distance)} strokeWidth={hair * 1.5} /><title>{`${d.cap} → ${d.ic} on ${d.net}: ${d.distance.toFixed(2)} mm`}</title></g>
            ))}
            {show.drc && drc.map((m, i) => <circle key={"d" + i} cx={m.x} cy={m.y} r={hair * 7} fill="none" stroke={m.unconnected ? "#ffca28" : "#ff1744"} strokeWidth={hair * 2}><title>{`${m.type}: ${m.text}`}</title></circle>)}
            {show.labels && pxMM < 0.35 && model.footprints.map((f, i) => <text key={"l" + i} x={f.x} y={f.y} fontSize={Math.max(hair * 9, 0.6)} fill={hotRefs.has(f.ref) || foundRefs.includes(f.ref) ? "#fff" : "#e0e0e0"} textAnchor="middle" transform={flip ? `translate(${2 * f.x} 0) scale(-1 1)` : undefined} style={{ pointerEvents: "none" }}>{f.ref}</text>)}
          </g>
        </svg>
        <div style={{ position: "absolute", left: 8, bottom: 6, fontSize: 11, color: "#cfd8dc", pointerEvents: "none", background: "rgba(0,0,0,.45)", padding: "2px 6px", borderRadius: 4 }}>
          {cursor ? `${cursor[0].toFixed(3)}, ${cursor[1].toFixed(3)} mm · ` : ""}scale bar {fmtLen(niceLen(pxMM * 100))} ≈ 100 px
        </div>
        <div style={{ position: "absolute", left: 8, top: 6, fontSize: 11, color: "#cfd8dc", pointerEvents: "none" }}>{title ?? "board"} · {model.copperLayers.length} copper layers{model.flex ? " · FLEX (polyimide in the stackup)" : ""}</div>
      </div>

      <div style={{ flex: "0 1 320px", minWidth: 250, fontSize: 12, color: C_TEXT }}>
        <div style={{ fontWeight: 700, marginBottom: 4 }}>Board (measured from the raw file)</div>
        <div style={{ color: C_MUTED, lineHeight: 1.5 }}>
          {report.footprints.toLocaleString()} footprints · {report.tracks.toLocaleString()} tracks · {model.arcs.length.toLocaleString()} arcs · {report.vias.toLocaleString()} vias · {model.zones.length} zones · {report.nets.toLocaleString()} nets<br />
          outline: {outline.loops.length} closed loop(s){outline.open.length ? `, ${outline.open.length} OPEN chain(s) (gap in the board edge)` : ""} · area {outline.area.toFixed(1)} mm²<br />
          corners: {report.corners.rightAngle} right-angle · {report.corners.fortyFive} at 45° · {report.corners.other} other · {report.hasGroundPlane ? "ground plane present" : "no ground plane"}
        </div>
        <div style={{ display: "flex", gap: 6, margin: "8px 0", flexWrap: "wrap", alignItems: "center" }}>
          {(["both", "top", "bottom"] as const).map((s) => <button key={s} onClick={() => setSide(s)} style={{ fontWeight: side === s ? 700 : 400 }}>{s}</button>)}
          <button onClick={fitView}>fit</button>
        </div>
        <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="find a reference, value or net name" style={{ width: "100%", boxSizing: "border-box", background: "var(--color-bg)", color: "var(--color-text)", border: "1px solid var(--color-border-faint)", borderRadius: 6, padding: "3px 8px", marginBottom: 4 }} />
        {foundRefs.length > 0 && <div style={{ fontSize: 11 }}>{foundRefs.map((r) => <button key={r} style={{ marginRight: 4 }} onClick={() => { const f = model.footprints.find((x) => x.ref === r)!; locate(f.x, f.y); pickRef(r); }}>{r}</button>)}</div>}
        {net && <div style={{ fontSize: 11.5, margin: "4px 0" }}>highlighted net: <b>{net}</b> <button onClick={() => pickNet(null)}>clear</button></div>}

        <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>Layers ({allLayers.length})</div>
        <div style={{ maxHeight: 150, overflow: "auto" }}>
          {drawOrder.slice().reverse().map((l) => (
            <label key={l} style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 11.5 }}>
              <input type="checkbox" checked={!off[l]} onChange={() => setOff({ ...off, [l]: !off[l] })} />
              <span style={{ width: 9, height: 9, background: layerColor(l), display: "inline-block", borderRadius: 2 }} />{l}
            </label>
          ))}
        </div>
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap", fontSize: 11.5, margin: "6px 0" }}>
          {(Object.keys(show) as (keyof typeof show)[]).map((k) => <label key={k}><input type="checkbox" checked={show[k]} onChange={() => setShow({ ...show, [k]: !show[k] })} /> {k}</label>)}
        </div>

        {model.stackup.length > 0 && (
          <>
            <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>Stackup{model.flex ? " — flex material present" : ""}</div>
            <div style={{ fontSize: 11, color: C_MUTED, maxHeight: 130, overflow: "auto" }}>
              {model.stackup.map((l, i) => <div key={i}>{l.name} · {l.type}{l.thickness ? ` · ${l.thickness} mm` : ""}{l.material ? ` · ${l.material}` : ""}{l.epsilonR ? ` · εr ${l.epsilonR}` : ""}</div>)}
              <div style={{ marginTop: 3 }}>total {model.stackup.reduce((a, l) => a + l.thickness, 0).toFixed(3)} mm</div>
            </div>
          </>
        )}

        <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>Bend regions (native){model.flex ? " — this board's stackup has flex material" : ""}</div>
        <div style={{ fontSize: 11, color: C_MUTED }}>Our own annotation — KiCad has no bend model. A band across the flat board that folds by an angle (neutral surface keeps its length).</div>
        <div style={{ display: "flex", gap: 4, flexWrap: "wrap", alignItems: "center", fontSize: 11.5, margin: "3px 0" }}>
          <select value={bendForm.axis} onChange={(e) => setBendForm({ ...bendForm, axis: e.target.value as "x" | "y" })}><option value="x">at x =</option><option value="y">at y =</option></select>
          <input type="number" value={bendForm.pos} onChange={(e) => setBendForm({ ...bendForm, pos: +e.target.value })} style={{ width: 64 }} /> width <input type="number" value={bendForm.width} onChange={(e) => setBendForm({ ...bendForm, width: +e.target.value })} style={{ width: 48 }} /> angle <input type="number" value={bendForm.angleDeg} onChange={(e) => setBendForm({ ...bendForm, angleDeg: +e.target.value })} style={{ width: 48 }} />
          <button onClick={() => setBends([...bends, { id: `b${bends.length + 1}`, ...bendForm }])} disabled={!(bendForm.width > 0)}>add</button>
        </div>
        {bends.map((b) => <div key={b.id} style={{ fontSize: 11.5 }}>{b.id}: {b.axis} = {b.pos} · {b.width} mm · {b.angleDeg}° <button onClick={() => setBends(bends.filter((x) => x.id !== b.id))}>remove</button></div>)}
        {bends.length > 0 && <button onClick={() => setPreview(!preview)} style={{ marginTop: 3 }}>{preview ? "hide" : "show"} 3D fold preview</button>}

        <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>100 nF decoupling ({report.decoupling.length})</div>
        <div style={{ fontSize: 11, color: C_MUTED, marginBottom: 2 }}>≤ 3 mm green · ≤ 10 mm amber · farther red (guides: within 1–3 mm of the IC power pin)</div>
        <div style={{ maxHeight: 110, overflow: "auto" }}>
          {report.decoupling.slice().sort((a, b) => b.distance - a.distance).map((d, i) => (
            <div key={i} style={{ display: "flex", gap: 6, fontSize: 11.5 }}>
              <span style={{ width: 9, height: 9, background: thr(d.distance), display: "inline-block", borderRadius: 2, marginTop: 3 }} />
              <button style={{ all: "unset", cursor: "pointer" }} onClick={() => locate((d.capX + d.icX) / 2, (d.capY + d.icY) / 2, Math.max(8, d.distance * 2.5))}>{d.cap} → {d.ic} ({d.net})</button>
              <span style={{ marginLeft: "auto", color: C_MUTED }}>{d.distance.toFixed(2)} mm</span>
            </div>
          ))}
        </div>

        <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>DRC markers ({drc.length})</div>
        <label style={{ fontSize: 11.5, cursor: "pointer", textDecoration: "underline" }}>attach a kicad-cli DRC JSON report<input type="file" accept=".json" style={{ display: "none" }} onChange={(e) => dropDrc(e.target.files?.[0])} /></label>
        <div style={{ maxHeight: 90, overflow: "auto", fontSize: 11, color: C_MUTED }}>
          {drc.map((m, i) => <div key={i}><button style={{ all: "unset", cursor: "pointer" }} onClick={() => locate(m.x, m.y, 8)}>{m.severity || "item"} · {m.type}</button> {m.text}</div>)}
        </div>

        <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>In the graph</div>
        {!studies || studies.length === 0 ? <div style={{ color: C_MUTED, fontSize: 11.5 }}>No recorded study for this file name (run <code>ee_pcb_study</code> / <code>ee_drc</code> on it). The numbers above come from the raw file.</div> :
          studies.map((s) => <div key={s.id} style={{ fontSize: 11.5, marginBottom: 4 }}><div>container {s.id} · {s.kind}</div>{s.summary.map((l, i) => <div key={i} style={{ color: C_MUTED }}>{l}</div>)}</div>)}
      </div>
    </div>
    {preview && bends.length > 0 && <React.Suspense fallback={null}><BendPreview3D model={model} outline={outline} bends={bends} /></React.Suspense>}
    </>
  );
};
export default PcbViewer;
