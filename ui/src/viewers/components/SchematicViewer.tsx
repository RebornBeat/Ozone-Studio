/**
 * SchematicViewer — NATIVE schematic viewer for the RAW `.kicad_sch` (../geom/kicadSch.ts): symbols with their library graphics and pins, wires, buses, junctions, labels, power
 * symbols, no-connects and sheet boxes, pan / zoom at any scale. Nets are DERIVED FROM GEOMETRY (cross-checked against KiCad's own netlist), so clicking a pin or wire highlights the
 * whole net and clicking a symbol selects the component; both are published on the selection bus (kind "net" with the net name / "component" with the reference) so the board viewer
 * highlights the same net / footprint, and a selection published by the board viewer is highlighted here. Hierarchical sheets are drawn as boxes (nets across sheets are not resolved).
 */
import React, { useEffect, useMemo, useRef, useState } from "react";
import { connectivity, type SchModel, type SchGfx } from "../geom/kicadSch";
import { setViewerSelection, useViewerSelection } from "../selectionBus";

const C_MUTED = "var(--color-text-muted)";
interface View { x: number; y: number; w: number; h: number }

function gfxPath(g: SchGfx): string {
  const p = g.pts;
  if (g.kind === "poly") { let d = ""; for (let i = 0; i + 1 < p.length; i += 2) d += (i ? "L" : "M") + p[i] + " " + p[i + 1]; return d + (g.fill ? "Z" : ""); }
  if (g.kind === "circle") { const r = g.r ?? 0; return `M${p[0] - r} ${p[1]}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`; }
  if (g.kind === "curve") return `M${p[0]} ${p[1]}C${p[2]} ${p[3]} ${p[4]} ${p[5]} ${p[6]} ${p[7]}`;
  if (g.kind === "arc") {
    const [sx, sy, mx, my, ex, ey] = p; const d = 2 * (sx * (my - ey) + mx * (ey - sy) + ex * (sy - my));
    if (Math.abs(d) < 1e-12) return `M${sx} ${sy}L${ex} ${ey}`;
    const ux = ((sx * sx + sy * sy) * (my - ey) + (mx * mx + my * my) * (ey - sy) + (ex * ex + ey * ey) * (sy - my)) / d;
    const uy = ((sx * sx + sy * sy) * (ex - mx) + (mx * mx + my * my) * (sx - ex) + (ex * ex + ey * ey) * (mx - sx)) / d;
    const r = Math.hypot(sx - ux, sy - uy); const cross = (mx - sx) * (ey - sy) - (my - sy) * (ex - sx); const sweep = cross > 0 ? 1 : 0;
    const norm = (a: number) => { while (a < 0) a += 2 * Math.PI; return a % (2 * Math.PI); };
    const a0 = Math.atan2(sy - uy, sx - ux), a2 = Math.atan2(ey - uy, ex - ux); const span = sweep ? norm(a2 - a0) : norm(a0 - a2);
    return `M${sx} ${sy}A${r} ${r} 0 ${span > Math.PI ? 1 : 0} ${sweep} ${ex} ${ey}`;
  }
  return "";
}

export const SchematicViewer: React.FC<{ model: SchModel; title?: string; height?: number }> = ({ model, title, height = 560 }) => {
  const svgRef = useRef<SVGSVGElement>(null);
  const conn = useMemo(() => connectivity(model), [model]);
  const [net, setNet] = useState<number | null>(null);
  const [comp, setComp] = useState<string | null>(null);
  const [view, setView] = useState<View>(() => { const [x0, y0, x1, y1] = model.bbox; const pad = Math.max(x1 - x0, y1 - y0) * 0.05 + 2; return { x: x0 - pad, y: y0 - pad, w: x1 - x0 + 2 * pad, h: y1 - y0 + 2 * pad }; });
  const bus = useViewerSelection();
  const ext = bus && bus.source !== "schematic-viewer" ? bus : null;
  useEffect(() => {
    if (ext?.kind === "net" && ext.keys?.[0]) { const i = conn.nets.findIndex((n) => n.name === ext.keys![0]); if (i >= 0) setNet(i); }
    if (ext?.kind === "component" && ext.keys?.[0]) setComp(ext.keys[0]);
  }, [ext, conn]);
  useEffect(() => { (window as any).__viewerReady = { viewer: "schematic", symbols: model.symbols.length, wires: model.wires.length, nets: conn.nets.length }; });

  const netName = (i: number) => conn.nets[i].name ?? `Net-(${conn.nets[i].pins[0]?.ref}-Pad${conn.nets[i].pins[0]?.pin})`;
  const pickNet = (i: number | null) => { setNet(i); if (i != null) setViewerSelection({ source: "schematic-viewer", kind: "net", ids: [], keys: [netName(i)], label: `net ${netName(i)}` }); };
  const pickComp = (ref: string) => { setComp(ref); setViewerSelection({ source: "schematic-viewer", kind: "component", ids: [], keys: [ref], label: ref }); };
  const wireNet = useMemo(() => { const m = new Map<number, number>(); conn.nets.forEach((n, i) => n.wires.forEach((w) => m.set(w, i))); return m; }, [conn]);

  const rect = () => svgRef.current!.getBoundingClientRect();
  const k = () => Math.max(view.w / rect().width, view.h / rect().height);
  const toSheet = (e: { clientX: number; clientY: number }): [number, number] => { const r = rect(), kk = k(); return [view.x + (e.clientX - r.left - (r.width - view.w / kk) / 2) * kk, view.y + (e.clientY - r.top - (r.height - view.h / kk) / 2) * kk]; };
  const onWheel = (e: React.WheelEvent) => { e.preventDefault(); const f = Math.exp(e.deltaY * 0.0015); const [bx, by] = toSheet(e); setView({ x: bx - (bx - view.x) * f, y: by - (by - view.y) * f, w: view.w * f, h: view.h * f }); };
  const drag = useRef<{ x: number; y: number; v: View } | null>(null);
  const hair = svgRef.current ? k() : view.w / 900;
  const hot = net != null ? conn.nets[net] : null;
  const hotPins = new Set(hot?.pins.map((p) => `${p.ref}.${p.pin}`) ?? []);

  return (
    <div style={{ display: "flex", gap: 10, flexWrap: "wrap", alignItems: "stretch" }}>
      <div style={{ flex: "1 1 520px", minWidth: 320, border: "1px solid var(--color-border-faint)", borderRadius: 8, overflow: "hidden", background: "#fffbe8", position: "relative" }}>
        <svg ref={svgRef} width="100%" height={height} viewBox={`${view.x} ${view.y} ${view.w} ${view.h}`} style={{ display: "block", touchAction: "none", cursor: drag.current ? "grabbing" : "grab", background: "#fffbe8" }} data-testid="sch-svg"
          onWheel={onWheel} onPointerDown={(e) => { drag.current = { x: e.clientX, y: e.clientY, v: view }; (e.target as Element).setPointerCapture?.(e.pointerId); }}
          onPointerMove={(e) => { const d = drag.current; if (!d) return; const kk = Math.max(d.v.w / rect().width, d.v.h / rect().height); setView({ ...d.v, x: d.v.x - (e.clientX - d.x) * kk, y: d.v.y - (e.clientY - d.y) * kk }); }}
          onPointerUp={() => { drag.current = null; }} onDoubleClick={() => { const [x0, y0, x1, y1] = model.bbox; const pad = Math.max(x1 - x0, y1 - y0) * 0.05 + 2; setView({ x: x0 - pad, y: y0 - pad, w: x1 - x0 + 2 * pad, h: y1 - y0 + 2 * pad }); }}>
          {model.sheets.map((s, i) => <g key={"sh" + i}><rect x={s.x} y={s.y} width={s.w} height={s.h} fill="#f3e9ff" stroke="#6a1b9a" strokeWidth={0.25} /><text x={s.x + 1} y={s.y - 1} fontSize={1.6} fill="#6a1b9a">{s.name} {s.file ? `(${s.file})` : ""}</text></g>)}
          {model.buses.map((w, i) => { let d = ""; for (let j = 0; j + 1 < w.length; j += 2) d += (j ? "L" : "M") + w[j] + " " + w[j + 1]; return <path key={"b" + i} d={d} stroke="#1a237e" strokeWidth={0.5} fill="none" />; })}
          {model.wires.map((w, i) => { let d = ""; for (let j = 0; j + 1 < w.length; j += 2) d += (j ? "L" : "M") + w[j] + " " + w[j + 1]; const hotW = net != null && wireNet.get(i) === net; return <path key={i} d={d} stroke={hotW ? "#d50000" : "#00796b"} strokeWidth={hotW ? 0.5 : 0.25} fill="none" strokeLinecap="round" onClick={(e) => { e.stopPropagation(); const n = wireNet.get(i); if (n != null) pickNet(n); }} style={{ cursor: "pointer" }}><title>{wireNet.has(i) ? `net ${netName(wireNet.get(i)!)}` : "wire (no pins)"}</title></path>; })}
          {model.junctions.map((j, i) => <circle key={"j" + i} cx={j[0]} cy={j[1]} r={0.45} fill="#00796b" />)}
          {model.noConnects.map((j, i) => <path key={"n" + i} d={`M${j[0] - 0.7} ${j[1] - 0.7}L${j[0] + 0.7} ${j[1] + 0.7}M${j[0] - 0.7} ${j[1] + 0.7}L${j[0] + 0.7} ${j[1] - 0.7}`} stroke="#00796b" strokeWidth={0.2} />)}
          {model.symbols.map((s, i) => {
            const hotC = comp === s.ref || (net != null && s.pins.some((p) => hotPins.has(`${s.ref}.${p.number}`)));
            return (
              <g key={i} onClick={(e) => { e.stopPropagation(); if (!s.power) pickComp(s.ref); }} style={{ cursor: "pointer" }}>
                {s.gfx.filter((g) => g.kind !== "text").map((g, j) => <path key={j} d={gfxPath(g)} fill={g.fill ? "#fff59d" : "none"} fillOpacity={0.6} stroke={hotC ? "#d50000" : "#880e4f"} strokeWidth={0.25} strokeLinejoin="round" />)}
                {s.pins.map((p, j) => <g key={"p" + j}><line x1={p.x} y1={p.y} x2={p.ex} y2={p.ey} stroke={hotPins.has(`${s.ref}.${p.number}`) ? "#d50000" : "#880e4f"} strokeWidth={0.25} /><circle cx={p.x} cy={p.y} r={0.35} fill="transparent" stroke="none" onClick={(e) => { e.stopPropagation(); const n = conn.netOfPin.get(`${s.ref}.${p.number}`); if (n != null) pickNet(n); }}><title>{`${s.ref} pin ${p.number}${p.name && p.name !== "~" ? " " + p.name : ""}`}</title></circle></g>)}
                {!s.power && <text x={s.x} y={s.y - 4} fontSize={1.5} fill="#0d47a1" textAnchor="middle" style={{ pointerEvents: "none" }}>{s.ref}</text>}
                {!s.power && <text x={s.x} y={s.y + 5} fontSize={1.3} fill="#37474f" textAnchor="middle" style={{ pointerEvents: "none" }}>{s.value}</text>}
                {s.power && <text x={s.x} y={s.y - 1.5} fontSize={1.3} fill="#004d40" textAnchor="middle" style={{ pointerEvents: "none" }}>{s.value}</text>}
              </g>
            );
          })}
          {model.labels.map((l, i) => <text key={"l" + i} x={l.x} y={l.y - 0.5} fontSize={1.5} fill={l.kind === "global" ? "#b71c1c" : "#1b5e20"}>{l.name}</text>)}
        </svg>
        <div style={{ position: "absolute", left: 8, top: 6, fontSize: 11, color: "#37474f", pointerEvents: "none" }}>{title ?? model.title ?? "schematic"} · scroll = zoom · drag = pan · double-click = fit{hair < 0 ? "" : ""}</div>
      </div>
      <div style={{ flex: "0 1 300px", minWidth: 230, fontSize: 12, color: "var(--color-text)" }}>
        <div style={{ fontWeight: 700, marginBottom: 4 }}>Sheet (measured from the raw file)</div>
        <div style={{ color: C_MUTED, lineHeight: 1.5 }}>
          {model.symbols.filter((s) => !s.power).length} components · {model.symbols.filter((s) => s.power).length} power symbols · {model.wires.length} wires · {model.buses.length} buses · {model.junctions.length} junctions · {model.labels.length} labels · {model.sheets.length} sub-sheets<br />
          {conn.nets.length} nets derived from geometry {model.sheets.length ? "(nets across sub-sheets are not resolved)" : ""}
        </div>
        {hot && <div style={{ margin: "6px 0", fontSize: 11.5 }}>net <b>{netName(net!)}</b>: {hot.pins.map((p) => `${p.ref}.${p.pin}`).join(", ")} <button onClick={() => { setNet(null); }}>clear</button></div>}
        <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>Nets ({conn.nets.length})</div>
        <div style={{ maxHeight: 220, overflow: "auto" }}>
          {conn.nets.map((n, i) => <div key={i} style={{ display: "flex", gap: 6, fontSize: 11.5, background: net === i ? "rgba(79,195,247,.2)" : undefined }}><button style={{ all: "unset", cursor: "pointer" }} onClick={() => pickNet(i)}>{netName(i)}</button><span style={{ marginLeft: "auto", color: C_MUTED }}>{n.pins.length} pins</span></div>)}
        </div>
        <div style={{ fontWeight: 700, margin: "8px 0 2px" }}>Components</div>
        <div style={{ maxHeight: 160, overflow: "auto", fontSize: 11.5 }}>
          {model.symbols.filter((s) => !s.power).map((s, i) => <div key={i} style={{ background: comp === s.ref ? "rgba(79,195,247,.2)" : undefined }}><button style={{ all: "unset", cursor: "pointer" }} onClick={() => pickComp(s.ref)}>{s.ref}</button> <span style={{ color: C_MUTED }}>{s.value}</span></div>)}
        </div>
      </div>
    </div>
  );
};
export default SchematicViewer;
