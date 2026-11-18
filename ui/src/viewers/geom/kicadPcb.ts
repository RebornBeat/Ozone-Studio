/**
 * KiCad `.kicad_pcb` → a native board model for the PCB viewer, from the RAW file (s-expressions). PURE (no DOM / React): runs in the viewer and under plain Node.
 * Keeps EVERYTHING the file says about copper and outline — every footprint, pad, track, arc, via, zone (outline AND filled polygons), board-edge graphic and footprint
 * graphic — nothing is capped or sampled; big boards are handled by how they are DRAWN, not by dropping items.
 * Net references: older files use `(net <id> "<name>")` with a top-level net table, newer ones may carry only `(net "<name>")` or `(net <id>)`; all three are resolved to a name.
 * Coordinates: millimetres, y down (as KiCad stores them). Angles: KiCad's, degrees, positive = counter-clockwise ON SCREEN (y down).
 * `analyzePcb` mirrors tools/ee-mcp/pcb_study.py (layers, track widths, vias, right-angle / 45° corners, ground zones, 100 nF decoupling distances) so the two can be cross-checked
 * on the same file (ui/tests/viewers/pcb.test.ts).
 */

export type SExpr = string | SExpr[];

/** tiny s-expression tokenizer + parser (quotes and escapes handled; atoms stay strings) */
export function parseSExpr(text: string): SExpr[] {
  const stack: SExpr[][] = [];
  let cur: SExpr[] = [];
  const n = text.length;
  let i = 0;
  while (i < n) {
    const c = text.charCodeAt(i);
    if (c === 40) { stack.push(cur); cur = []; i++; }
    else if (c === 41) { const done = cur; cur = stack.pop() ?? []; cur.push(done); i++; }
    else if (c === 34) { // "
      let j = i + 1; let s = "";
      while (j < n) {
        const d = text.charCodeAt(j);
        if (d === 92 && j + 1 < n) { s += text[j + 1]; j += 2; continue; }
        if (d === 34) break;
        s += text[j]; j++;
      }
      cur.push(s); i = j + 1;
    } else if (c <= 32) i++;
    else {
      let j = i;
      while (j < n) { const d = text.charCodeAt(j); if (d <= 32 || d === 40 || d === 41) break; j++; }
      cur.push(text.slice(i, j)); i = j;
    }
  }
  return cur;
}

const isList = (x: SExpr): x is SExpr[] => Array.isArray(x);
export const kids = (node: SExpr[], name: string): SExpr[][] => node.filter((c): c is SExpr[] => isList(c) && c[0] === name);
const first = (node: SExpr[], name: string): SExpr[] | undefined => { for (const c of node) if (isList(c) && c[0] === name) return c; return undefined; };
const num = (x: SExpr | undefined, d = 0): number => { const v = typeof x === "string" ? parseFloat(x) : NaN; return Number.isFinite(v) ? v : d; };
const str = (x: SExpr | undefined): string => (typeof x === "string" ? x : "");

export interface PcbPad { number: string; type: string; shape: string; x: number; y: number; rot: number; w: number; h: number; drill: number; layers: string[]; net: string | null; }
export interface PcbGfx { kind: "line" | "rect" | "circle" | "arc" | "poly" | "curve"; layer: string; width: number; pts: number[]; fill?: boolean; }
export interface PcbFootprint { ref: string; value: string; x: number; y: number; rot: number; layer: string; pads: PcbPad[]; gfx: PcbGfx[]; }
export interface PcbTrack { x1: number; y1: number; x2: number; y2: number; w: number; layer: string; net: string | null; }
export interface PcbArc { sx: number; sy: number; mx: number; my: number; ex: number; ey: number; w: number; layer: string; net: string | null; }
export interface PcbVia { x: number; y: number; size: number; drill: number; layers: string[]; net: string | null; }
export interface PcbZone { net: string | null; layers: string[]; outline: number[][]; filled: { layer: string; pts: number[] }[]; }
export interface PcbModel {
  version: string;
  layers: string[];
  copperLayers: string[];
  nets: string[];
  footprints: PcbFootprint[];
  tracks: PcbTrack[];
  arcs: PcbArc[];
  vias: PcbVia[];
  zones: PcbZone[];
  /** board-level graphics (Edge.Cuts outline, silkscreen lines, …) */
  gfx: PcbGfx[];
  /** board stackup from `(setup (stackup …))`: every layer with its type / thickness / material — flex and rigid-flex boards show up here (polyimide / flex cores) */
  stackup: StackupLayer[];
  /** true when any dielectric names a flexible material (polyimide / kapton / flex) */
  flex: boolean;
  bbox: [number, number, number, number];
  notes: string[];
}

export interface StackupLayer { name: string; type: string; thickness: number; material: string; epsilonR: number; color: string; }

function xyPts(node: SExpr[] | undefined): number[] {
  const out: number[] = [];
  if (!node) return out;
  for (const k of kids(node, "pts")) for (const p of k) if (isList(p) && p[0] === "xy") out.push(num(p[1]), num(p[2]));
  return out;
}
function layerOf(node: SExpr[]): string { const l = first(node, "layer"); return l ? str(l[1]) : ""; }
function layersOf(node: SExpr[]): string[] { const l = first(node, "layers"); return l ? l.slice(1).filter((x): x is string => typeof x === "string") : []; }

function gfxOf(c: SExpr[], prefix: "gr" | "fp"): PcbGfx | null {
  const kind = str(c[0]);
  const layer = layerOf(c);
  const stroke = first(c, "stroke");
  const width = num(first(c, "width")?.[1], stroke ? num(first(stroke, "width")?.[1]) : 0);
  const fill = (() => { const f = first(c, "fill"); return !!f && (str(f[1]) === "yes" || str(f[1]) === "solid"); })();
  const pt = (k: string) => { const n = first(c, k); return n ? [num(n[1]), num(n[2])] : null; };
  if (kind === `${prefix}_line`) { const a = pt("start"), b = pt("end"); return a && b ? { kind: "line", layer, width, pts: [...a, ...b] } : null; }
  if (kind === `${prefix}_rect`) { const a = pt("start"), b = pt("end"); return a && b ? { kind: "rect", layer, width, pts: [...a, ...b], fill } : null; }
  if (kind === `${prefix}_circle`) { const a = pt("center"), b = pt("end"); return a && b ? { kind: "circle", layer, width, pts: [...a, ...b], fill } : null; }
  if (kind === `${prefix}_arc`) {
    const s = pt("start"), m = pt("mid"), e = pt("end");
    if (s && m && e) return { kind: "arc", layer, width, pts: [...s, ...m, ...e] };
    return null;
  }
  if (kind === `${prefix}_curve`) { const pts = xyPts(c); return pts.length === 8 ? { kind: "curve", layer, width, pts } : null; } // cubic Bézier: 4 control points
  if (kind === `${prefix}_poly`) { const pts = xyPts(first(c, "pts") ? c : c); return pts.length >= 6 ? { kind: "poly", layer, width, pts, fill } : null; }
  return null;
}

function netName(node: SExpr[], table: Map<number, string>): string | null {
  const n = first(node, "net");
  if (!n) return null;
  const a = n[1], b = n[2];
  if (typeof b === "string") return b; // (net 12 "GND")
  if (typeof a === "string") { const id = parseInt(a, 10); if (Number.isFinite(id) && String(id) === a) return table.get(id) ?? `net ${id}`; return a; }
  return null;
}

export function parsePcb(text: string): PcbModel {
  const top = parseSExpr(text);
  const root = (top.find((x) => isList(x) && x[0] === "kicad_pcb") ?? []) as SExpr[];
  if (!root.length) throw new Error("not a .kicad_pcb file (no kicad_pcb form)");
  const notes: string[] = [];
  const netTable = new Map<number, string>();
  for (const n of kids(root, "net")) { const id = parseInt(str(n[1]), 10); if (Number.isFinite(id) && typeof n[2] === "string") netTable.set(id, n[2]); }
  const layers: string[] = [];
  for (const ls of kids(root, "layers")) for (const l of ls.slice(1)) if (isList(l) && typeof l[1] === "string") layers.push(l[1]);
  const footprints: PcbFootprint[] = [];
  for (const f of [...kids(root, "footprint"), ...kids(root, "module")]) {
    const at = first(f, "at");
    const fx = num(at?.[1]), fy = num(at?.[2]), rot = num(at?.[3]);
    let ref = "", value = "";
    for (const p of kids(f, "property")) { if (str(p[1]) === "Reference") ref = str(p[2]); if (str(p[1]) === "Value") value = str(p[2]); }
    if (!ref) for (const t of kids(f, "fp_text")) { if (str(t[1]) === "reference") ref = str(t[2]); if (str(t[1]) === "value") value = str(t[2]); }
    const r = (rot * Math.PI) / 180, cs = Math.cos(r), sn = Math.sin(r);
    // KiCad rotation is counter-clockwise on a y-down screen: x' = x cos + y sin, y' = -x sin + y cos
    const tx = (x: number, y: number): [number, number] => [fx + x * cs + y * sn, fy - x * sn + y * cs];
    const pads: PcbPad[] = [];
    for (const pd of kids(f, "pad")) {
      const pat = first(pd, "at"); const size = first(pd, "size"); const drill = first(pd, "drill");
      if (!pat) continue;
      const [px, py] = tx(num(pat[1]), num(pat[2]));
      pads.push({
        number: str(pd[1]), type: str(pd[2]), shape: str(pd[3]), x: px, y: py, rot: pat.length > 3 ? num(pat[3]) : rot,
        w: num(size?.[1]), h: num(size?.[2], num(size?.[1])), drill: drill ? num(drill[1] === "oval" ? drill[2] : drill[1]) : 0,
        layers: layersOf(pd), net: netName(pd, netTable),
      });
    }
    const gfx: PcbGfx[] = [];
    for (const g of f) {
      if (!isList(g)) continue;
      const k = str(g[0]);
      if (!k.startsWith("fp_") || k === "fp_text" || k === "fp_text_box") continue;
      const item = gfxOf(g, "fp");
      if (!item) continue;
      // footprint-local → board coordinates
      const pts = item.pts.slice();
      for (let i = 0; i + 1 < pts.length; i += 2) { const [bx, by] = tx(pts[i], pts[i + 1]); pts[i] = bx; pts[i + 1] = by; }
      gfx.push({ ...item, pts });
    }
    footprints.push({ ref, value, x: fx, y: fy, rot, layer: layerOf(f), pads, gfx });
  }
  const tracks: PcbTrack[] = kids(root, "segment").map((s) => {
    const a = first(s, "start"), b = first(s, "end");
    return { x1: num(a?.[1]), y1: num(a?.[2]), x2: num(b?.[1]), y2: num(b?.[2]), w: num(first(s, "width")?.[1]), layer: layerOf(s), net: netName(s, netTable) };
  });
  const arcs: PcbArc[] = kids(root, "arc").map((s) => {
    const a = first(s, "start"), m = first(s, "mid"), e = first(s, "end");
    return { sx: num(a?.[1]), sy: num(a?.[2]), mx: num(m?.[1]), my: num(m?.[2]), ex: num(e?.[1]), ey: num(e?.[2]), w: num(first(s, "width")?.[1]), layer: layerOf(s), net: netName(s, netTable) };
  });
  const vias: PcbVia[] = kids(root, "via").map((v) => {
    const a = first(v, "at");
    return { x: num(a?.[1]), y: num(a?.[2]), size: num(first(v, "size")?.[1]), drill: num(first(v, "drill")?.[1]), layers: layersOf(v), net: netName(v, netTable) };
  });
  const zones: PcbZone[] = kids(root, "zone").map((z) => {
    const outline: number[][] = []; const filled: { layer: string; pts: number[] }[] = [];
    for (const p of kids(z, "polygon")) outline.push(xyPts(p));
    for (const fp of kids(z, "filled_polygon")) filled.push({ layer: layerOf(fp) || layerOf(z), pts: xyPts(fp) });
    const lay = layerOf(z); const lays = layersOf(z);
    return { net: (() => { const nm = first(z, "net_name"); return nm ? str(nm[1]) : netName(z, netTable); })(), layers: lay ? [lay] : lays, outline, filled };
  });
  const gfx: PcbGfx[] = [];
  for (const g of root) { if (!isList(g)) continue; const k = str(g[0]); if (k.startsWith("gr_") && k !== "gr_text" && k !== "gr_text_box") { const it = gfxOf(g, "gr"); if (it) gfx.push(it); } }
  // bounding box over everything drawn
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  const grow = (x: number, y: number, r = 0) => { if (x - r < x0) x0 = x - r; if (y - r < y0) y0 = y - r; if (x + r > x1) x1 = x + r; if (y + r > y1) y1 = y + r; };
  for (const t of tracks) { grow(t.x1, t.y1, t.w / 2); grow(t.x2, t.y2, t.w / 2); }
  for (const a of arcs) { grow(a.sx, a.sy); grow(a.mx, a.my); grow(a.ex, a.ey); }
  for (const v of vias) grow(v.x, v.y, v.size / 2);
  for (const f of footprints) { grow(f.x, f.y); for (const p of f.pads) grow(p.x, p.y, Math.max(p.w, p.h) / 2); for (const g of f.gfx) for (let i = 0; i + 1 < g.pts.length; i += 2) grow(g.pts[i], g.pts[i + 1]); }
  for (const g of gfx) for (let i = 0; i + 1 < g.pts.length; i += 2) grow(g.pts[i], g.pts[i + 1]);
  for (const z of zones) for (const o of z.outline) for (let i = 0; i + 1 < o.length; i += 2) grow(o[i], o[i + 1]);
  if (!Number.isFinite(x0)) { x0 = y0 = 0; x1 = y1 = 100; notes.push("the board has no drawable items"); }
  const nets = new Set<string>();
  for (const f of footprints) for (const p of f.pads) if (p.net) nets.add(p.net);
  for (const t of tracks) if (t.net) nets.add(t.net);
  for (const n of netTable.values()) if (n) nets.add(n);
  const stackup: StackupLayer[] = [];
  for (const setup of kids(root, "setup")) for (const st of kids(setup, "stackup")) for (const l of kids(st, "layer")) {
    stackup.push({ name: str(l[1]), type: str(first(l, "type")?.[1]), thickness: num(first(l, "thickness")?.[1]), material: str(first(l, "material")?.[1]), epsilonR: num(first(l, "epsilon_r")?.[1]), color: str(first(l, "color")?.[1]) });
  }
  const flex = stackup.some((l) => /polyimide|kapton|flex/i.test(l.material + " " + l.name));
  return {
    version: str(first(root, "version")?.[1]), layers, copperLayers: layers.filter((l) => l.endsWith(".Cu")),
    nets: [...nets].sort(), footprints, tracks, arcs, vias, zones, gfx, stackup, flex, bbox: [x0, y0, x1, y1], notes,
  };
}

// ───────────────────────────── analysis (mirrors tools/ee-mcp/pcb_study.py) ─────────────────────────────
export interface DecouplingItem { cap: string; ic: string; net: string; distance: number; capX: number; capY: number; icX: number; icY: number; }
export interface PcbReport {
  copperLayers: number;
  footprints: number;
  footprintsByPrefix: Record<string, number>;
  /** nets seen on pads / tracks / the net table */
  nets: number;
  tracks: number;
  vias: number;
  trackWidths: Record<string, number>;
  corners: { rightAngle: number; fortyFive: number; other: number };
  groundZones: { net: string; layers: string[] }[];
  hasGroundPlane: boolean;
  decoupling: DecouplingItem[];
}

const GND = /gnd|ground|vss/i;
const is100n = (v: string) => /(^|\b)(100\s*n|0[.,]1\s*u|100000\s*p|104)/i.test(v || "");

export function analyzePcb(m: PcbModel): PcbReport {
  const wh: Record<string, number> = {};
  for (const t of m.tracks) { const k = String(Math.round(t.w * 1000) / 1000); wh[k] = (wh[k] ?? 0) + 1; }
  // corners: two track ends of the same net meeting at one point; classify the angle between them (same rule as pcb_study.py)
  const ends = new Map<string, [number, number][]>();
  const key = (x: number, y: number, n: string | null) => `${x.toFixed(3)},${y.toFixed(3)},${n ?? ""}`;
  for (const t of m.tracks) {
    for (const [px, py, qx, qy] of [[t.x1, t.y1, t.x2, t.y2], [t.x2, t.y2, t.x1, t.y1]] as const) {
      const k = key(Math.round(px * 1000) / 1000, Math.round(py * 1000) / 1000, t.net);
      const a = ends.get(k); if (a) a.push([qx, qy]); else ends.set(k, [[qx, qy]]);
    }
  }
  let right = 0, diag = 0, other = 0;
  for (const [k, os] of ends) {
    if (os.length !== 2) continue;
    const [xs, ys] = k.split(",");
    const x = parseFloat(xs), y = parseFloat(ys);
    const v1 = [os[0][0] - x, os[0][1] - y], v2 = [os[1][0] - x, os[1][1] - y];
    const l1 = Math.hypot(v1[0], v1[1]), l2 = Math.hypot(v2[0], v2[1]);
    if (l1 === 0 || l2 === 0) continue;
    const ang = (Math.acos(Math.max(-1, Math.min(1, (v1[0] * v2[0] + v1[1] * v2[1]) / (l1 * l2)))) * 180) / Math.PI;
    if (Math.abs(ang - 90) < 3) right++; else if (Math.abs(ang - 135) < 3) diag++; else if (Math.abs(ang - 180) > 3) other++;
  }
  const byPrefix: Record<string, number> = {};
  for (const f of m.footprints) { const mm = /^[A-Za-z]+/.exec(f.ref || "?"); const k = mm ? mm[0] : "?"; byPrefix[k] = (byPrefix[k] ?? 0) + 1; }
  const gz = m.zones.filter((z) => z.net && GND.test(z.net)).map((z) => ({ net: z.net as string, layers: z.layers }));
  const ics = m.footprints.filter((f) => (f.ref || "").toUpperCase().startsWith("U"));
  const dec: DecouplingItem[] = [];
  for (const f of m.footprints) {
    if (!(f.ref || "").toUpperCase().startsWith("C") || !is100n(f.value)) continue;
    const pw = f.pads.filter((p) => p.net && !GND.test(p.net));
    if (!pw.length) continue;
    let best: DecouplingItem | null = null;
    for (const p of pw) for (const ic of ics) for (const q of ic.pads) if (q.net === p.net) {
      const d = Math.hypot(p.x - q.x, p.y - q.y);
      if (!best || d < best.distance) best = { cap: f.ref, ic: ic.ref, net: p.net as string, distance: d, capX: p.x, capY: p.y, icX: q.x, icY: q.y };
    }
    if (best) dec.push(best);
  }
  return {
    copperLayers: m.copperLayers.length, footprints: m.footprints.length, footprintsByPrefix: byPrefix, nets: m.nets.length, tracks: m.tracks.length, vias: m.vias.length,
    trackWidths: wh, corners: { rightAngle: right, fortyFive: diag, other }, groundZones: gz, hasGroundPlane: gz.length > 0, decoupling: dec,
  };
}

/** KiCad DRC / ERC JSON report (kicad-cli --format json) → markers with board positions, for the viewer's DRC overlay. Nothing is dropped: every item with a position becomes a marker. */
export interface DrcMarker { x: number; y: number; type: string; severity: string; text: string; unconnected?: boolean; }
export function parseDrcReport(json: any): DrcMarker[] {
  const out: DrcMarker[] = [];
  const add = (arr: any[], unconnected: boolean) => {
    for (const v of arr ?? []) {
      const items: any[] = v.items ?? [];
      const pos = items.find((i) => i?.pos)?.pos;
      if (pos) out.push({ x: pos.x, y: pos.y, type: v.type ?? "", severity: v.severity ?? "", text: v.description ?? "", unconnected });
    }
  };
  add(json?.violations, false);
  add(json?.unconnected_items, true);
  add(json?.schematic_parity, false);
  return out;
}


// ───────────────────────────── board outline (Edge.Cuts) → closed loops ─────────────────────────────
export interface Outline {
  /** closed loops as flat xy polylines (arcs / circles / curves sampled finely) */
  loops: number[][];
  /** loops that did not close (gaps in the board edge) — reported, never hidden */
  open: number[][];
  /** area of the board = outer loops minus the loops nested inside them (cut-outs, slots, holes) — even-odd nesting */
  area: number;
}

function sampleArc(sx: number, sy: number, mx: number, my: number, ex: number, ey: number, maxDev = 0.005): number[] {
  // circle through three points
  const d = 2 * (sx * (my - ey) + mx * (ey - sy) + ex * (sy - my));
  if (Math.abs(d) < 1e-12) return [sx, sy, ex, ey];
  const ux = ((sx * sx + sy * sy) * (my - ey) + (mx * mx + my * my) * (ey - sy) + (ex * ex + ey * ey) * (sy - my)) / d;
  const uy = ((sx * sx + sy * sy) * (ex - mx) + (mx * mx + my * my) * (sx - ex) + (ex * ex + ey * ey) * (mx - sx)) / d;
  const r = Math.hypot(sx - ux, sy - uy);
  let a0 = Math.atan2(sy - uy, sx - ux), a1 = Math.atan2(my - uy, mx - ux), a2 = Math.atan2(ey - uy, ex - ux);
  // direction: the mid point must lie between start and end going the same way round
  const norm = (a: number) => { while (a < 0) a += 2 * Math.PI; while (a >= 2 * Math.PI) a -= 2 * Math.PI; return a; };
  const ccwMid = norm(a1 - a0), ccwEnd = norm(a2 - a0);
  const ccw = ccwMid <= ccwEnd;
  const sweep = ccw ? ccwEnd : -norm(a0 - a2);
  const steps = Math.max(2, Math.ceil(Math.abs(sweep) / (2 * Math.acos(Math.max(0, 1 - maxDev / Math.max(r, maxDev * 2))))));
  const out: number[] = [];
  for (let i = 0; i <= steps; i++) { const a = a0 + (sweep * i) / steps; out.push(ux + r * Math.cos(a), uy + r * Math.sin(a)); }
  void a1; void a2;
  return out;
}
function sampleBezier(p: number[], n = 24): number[] {
  const out: number[] = [];
  for (let i = 0; i <= n; i++) {
    const t = i / n, u = 1 - t;
    out.push(u * u * u * p[0] + 3 * u * u * t * p[2] + 3 * u * t * t * p[4] + t * t * t * p[6], u * u * u * p[1] + 3 * u * u * t * p[3] + 3 * u * t * t * p[5] + t * t * t * p[7]);
  }
  return out;
}
const polyArea = (pts: number[]) => { let a = 0; for (let i = 0, n = pts.length / 2; i < n; i++) { const j = (i + 1) % n; a += pts[i * 2] * pts[j * 2 + 1] - pts[j * 2] * pts[i * 2 + 1]; } return a / 2; };
function inside(pt: [number, number], poly: number[]): boolean {
  let c = false;
  for (let i = 0, n = poly.length / 2, j = n - 1; i < n; j = i++) {
    const xi = poly[i * 2], yi = poly[i * 2 + 1], xj = poly[j * 2], yj = poly[j * 2 + 1];
    if (yi > pt[1] !== yj > pt[1] && pt[0] < ((xj - xi) * (pt[1] - yi)) / (yj - yi) + xi) c = !c;
  }
  return c;
}

/** Stitch every Edge.Cuts item (line / arc / circle / rect / poly / Bézier curve) into closed loops. Endpoints are joined within `tol` mm. */
export function buildOutline(gfx: PcbGfx[], layer = "Edge.Cuts", tol = 0.01): Outline {
  const closedShapes: number[][] = [];
  const chains: number[][] = []; // open pieces, each a polyline
  for (const g of gfx) {
    if (g.layer !== layer) continue;
    const p = g.pts;
    if (g.kind === "circle") { const r = Math.hypot(p[2] - p[0], p[3] - p[1]); const out: number[] = []; const n = Math.max(24, Math.ceil(Math.sqrt(r) * 40)); for (let i = 0; i < n; i++) out.push(p[0] + r * Math.cos((2 * Math.PI * i) / n), p[1] + r * Math.sin((2 * Math.PI * i) / n)); closedShapes.push(out); }
    else if (g.kind === "rect") closedShapes.push([p[0], p[1], p[2], p[1], p[2], p[3], p[0], p[3]]);
    else if (g.kind === "poly") closedShapes.push(p.slice());
    else if (g.kind === "line") chains.push([p[0], p[1], p[2], p[3]]);
    else if (g.kind === "arc") chains.push(sampleArc(p[0], p[1], p[2], p[3], p[4], p[5]));
    else if (g.kind === "curve") chains.push(sampleBezier(p));
  }
  const loops: number[][] = closedShapes.slice();
  const open: number[][] = [];
  const used = new Array(chains.length).fill(false);
  const near = (ax: number, ay: number, bx: number, by: number) => Math.hypot(ax - bx, ay - by) <= tol;
  for (let i = 0; i < chains.length; i++) {
    if (used[i]) continue;
    used[i] = true;
    let cur = chains[i].slice();
    for (let progress = true; progress;) {
      progress = false;
      const hx = cur[cur.length - 2], hy = cur[cur.length - 1];
      if (cur.length > 4 && near(cur[0], cur[1], hx, hy)) break;
      for (let j = 0; j < chains.length; j++) {
        if (used[j]) continue;
        const c = chains[j];
        if (near(hx, hy, c[0], c[1])) { cur = cur.concat(c.slice(2)); used[j] = true; progress = true; break; }
        if (near(hx, hy, c[c.length - 2], c[c.length - 1])) { const r: number[] = []; for (let k = c.length - 2; k >= 0; k -= 2) r.push(c[k], c[k + 1]); cur = cur.concat(r.slice(2)); used[j] = true; progress = true; break; }
      }
    }
    if (cur.length > 4 && near(cur[0], cur[1], cur[cur.length - 2], cur[cur.length - 1])) loops.push(cur.slice(0, -2)); else open.push(cur);
  }
  // even-odd nesting: a loop contained in an odd number of other loops is a hole
  let area = 0;
  loops.forEach((l, i) => {
    let depth = 0;
    const probe: [number, number] = [l[0], l[1]];
    loops.forEach((o, j) => { if (i !== j && Math.abs(polyArea(o)) > Math.abs(polyArea(l)) && inside(probe, o)) depth++; });
    area += (depth % 2 === 0 ? 1 : -1) * Math.abs(polyArea(l));
  });
  return { loops, open, area };
}
