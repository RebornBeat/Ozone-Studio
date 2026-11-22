/**
 * KiCad `.kicad_sch` → a native schematic model + a CONNECTIVITY engine, from the RAW file. PURE (no DOM / React).
 * Keeps everything the sheet draws: symbol instances with their library graphics and pins (placed with KiCad's own convention — library y-up → sheet y-down, mirror, then rotate
 * counter-clockwise on screen), wires, buses, junctions, labels (local / global / hierarchical), power symbols, no-connects, sheet boxes; nothing is capped.
 * `connectivity` derives the NETS from geometry (pins on wire ends or along wires, junctions, labels and power symbols by name) so a schematic can be linked to its board by
 * reference designator and net name — cross-checked against `kicad-cli sch export netlist` on a real sheet (ui/tests/viewers/sch.test.ts). Hierarchical sheets are drawn as boxes;
 * nets that cross sheets are resolved only by hierarchicalConnectivity() (sheet pin <-> hierarchical label, global labels, power names; written 2026-11-22, not yet run); connectivity() alone is per file.
 */
// Self-contained on purpose: the s-expression reader is repeated here (not imported from kicadPcb.ts) so this module runs under plain Node's type stripping as well as in the bundle.
export type SExpr = string | SExpr[];
export function parseSExpr(text: string): SExpr[] {
  const stack: SExpr[][] = []; let cur: SExpr[] = []; const n = text.length; let i = 0;
  while (i < n) {
    const c = text.charCodeAt(i);
    if (c === 40) { stack.push(cur); cur = []; i++; }
    else if (c === 41) { const done = cur; cur = stack.pop() ?? []; cur.push(done); i++; }
    else if (c === 34) { let j = i + 1; let s = ""; while (j < n) { const d = text.charCodeAt(j); if (d === 92 && j + 1 < n) { s += text[j + 1]; j += 2; continue; } if (d === 34) break; s += text[j]; j++; } cur.push(s); i = j + 1; }
    else if (c <= 32) i++;
    else { let j = i; while (j < n) { const d = text.charCodeAt(j); if (d <= 32 || d === 40 || d === 41) break; j++; } cur.push(text.slice(i, j)); i = j; }
  }
  return cur;
}
export const kids = (node: SExpr[], name: string): SExpr[][] => node.filter((c): c is SExpr[] => Array.isArray(c) && c[0] === name);

const isList = (x: SExpr): x is SExpr[] => Array.isArray(x);
const first = (n: SExpr[], name: string): SExpr[] | undefined => { for (const c of n) if (isList(c) && c[0] === name) return c; return undefined; };
const num = (x: SExpr | undefined, d = 0) => { const v = typeof x === "string" ? parseFloat(x) : NaN; return Number.isFinite(v) ? v : d; };
const str = (x: SExpr | undefined) => (typeof x === "string" ? x : "");

export interface SchGfx { kind: "rect" | "poly" | "circle" | "arc" | "curve" | "text"; pts: number[]; r?: number; text?: string; fill?: boolean; }
export interface SchPinDef { number: string; name: string; x: number; y: number; angle: number; length: number; etype: string; hidden: boolean; }
interface UnitDef { unit: number; style: number; gfx: SchGfx[]; pins: SchPinDef[]; }
export interface SchLibSymbol { name: string; power: boolean; units: UnitDef[]; }
export interface SchPlacedPin { number: string; name: string; x: number; y: number; ex: number; ey: number; }
export interface SchSymbol { libId: string; ref: string; value: string; x: number; y: number; rot: number; mirror: "" | "x" | "y"; unit: number; power: boolean; pins: SchPlacedPin[]; gfx: SchGfx[]; }
export interface SchLabel { name: string; x: number; y: number; kind: "local" | "global" | "hierarchical"; }
export interface SchSheetPin { name: string; x: number; y: number; }
export interface SchSheet { name: string; file: string; x: number; y: number; w: number; h: number; pins?: SchSheetPin[]; }
export interface SchModel {
  version: string; title: string;
  symbols: SchSymbol[]; wires: number[][]; buses: number[][]; junctions: number[][]; labels: SchLabel[]; noConnects: number[][]; sheets: SchSheet[];
  bbox: [number, number, number, number]; notes: string[];
}

function pts(node: SExpr[] | undefined): number[] {
  const out: number[] = []; if (!node) return out;
  for (const k of kids(node, "pts")) for (const p of k) if (isList(p) && p[0] === "xy") out.push(num(p[1]), num(p[2]));
  return out;
}

function libGfx(g: SExpr[]): SchGfx | null {
  const k = str(g[0]);
  const fill = (() => { const f = first(g, "fill"); const t = f && first(f, "type"); return !!t && str(t[1]) !== "none"; })();
  if (k === "rectangle") { const a = first(g, "start"), b = first(g, "end"); return a && b ? { kind: "rect", pts: [num(a[1]), num(a[2]), num(b[1]), num(b[2])], fill } : null; }
  if (k === "polyline") { const p = pts(g); return p.length >= 4 ? { kind: "poly", pts: p, fill } : null; }
  if (k === "circle") { const c = first(g, "center"), r = first(g, "radius"); return c && r ? { kind: "circle", pts: [num(c[1]), num(c[2])], r: num(r[1]), fill } : null; }
  if (k === "arc") { const s = first(g, "start"), m = first(g, "mid"), e = first(g, "end"); return s && m && e ? { kind: "arc", pts: [num(s[1]), num(s[2]), num(m[1]), num(m[2]), num(e[1]), num(e[2])] } : null; }
  if (k === "bezier") { const p = pts(g); return p.length === 8 ? { kind: "curve", pts: p } : null; }
  if (k === "text") { const at = first(g, "at"); return { kind: "text", pts: [num(at?.[1]), num(at?.[2])], text: str(g[1]) }; }
  return null;
}

export function parseSch(text: string): SchModel {
  const top = parseSExpr(text);
  const root = (top.find((x) => isList(x) && x[0] === "kicad_sch") ?? []) as SExpr[];
  if (!root.length) throw new Error("not a .kicad_sch file (no kicad_sch form)");
  const notes: string[] = [];
  // library symbols
  const lib = new Map<string, SchLibSymbol>();
  for (const ls of kids(root, "lib_symbols")) for (const s of kids(ls, "symbol")) {
    const name = str(s[1]); const units: UnitDef[] = [];
    const power = !!first(s, "power");
    const collect = (node: SExpr[], unit: number, style: number) => {
      const u: UnitDef = { unit, style, gfx: [], pins: [] };
      for (const c of node) {
        if (!isList(c)) continue;
        if (c[0] === "pin") {
          const at = first(c, "at"), len = first(c, "length"), nm = first(c, "name"), nu = first(c, "number");
          u.pins.push({ number: str(nu?.[1]), name: str(nm?.[1]), x: num(at?.[1]), y: num(at?.[2]), angle: num(at?.[3]), length: num(len?.[1]), etype: str(c[1]), hidden: !!first(c, "hide") || str(c[c.length - 1]) === "hide" });
        } else { const g = libGfx(c); if (g) u.gfx.push(g); }
      }
      units.push(u);
    };
    collect(s, 0, 0); // graphics / pins declared directly on the symbol (rare)
    for (const sub of kids(s, "symbol")) {
      const m = /_(\d+)_(\d+)$/.exec(str(sub[1]));
      collect(sub, m ? parseInt(m[1], 10) : 0, m ? parseInt(m[2], 10) : 1);
    }
    lib.set(name, { name, power, units });
  }
  // placed symbols
  const symbols: SchSymbol[] = [];
  for (const s of kids(root, "symbol")) {
    const libId = str(first(s, "lib_id")?.[1]); const def = lib.get(libId);
    if (!def) { notes.push(`symbol with unknown library id '${libId}' skipped`); continue; }
    const at = first(s, "at"); const x = num(at?.[1]), y = num(at?.[2]), rot = num(at?.[3]);
    const mir = first(s, "mirror"); const mirror = mir ? (str(mir[1]) === "x" ? "x" : str(mir[1]) === "y" ? "y" : "") : "";
    const unit = num(first(s, "unit")?.[1], 1);
    let ref = "", value = "";
    for (const p of kids(s, "property")) { if (str(p[1]) === "Reference") ref = str(p[2]); if (str(p[1]) === "Value") value = str(p[2]); }
    const inst = first(s, "instances"); // newer files keep the annotated reference here
    if (inst) for (const pr of kids(inst, "project")) for (const pa of kids(pr, "path")) { const r = first(pa, "reference"); if (r && str(r[1])) { ref = str(r[1]); break; } }
    const r = (rot * Math.PI) / 180, cs = Math.cos(r), sn = Math.sin(r);
    // library y-up → sheet y-down, then mirror, then rotate counter-clockwise on screen
    const place = (px: number, py: number): [number, number] => {
      let lx = px, ly = -py;
      if (mirror === "x") ly = -ly; else if (mirror === "y") lx = -lx;
      return [x + lx * cs + ly * sn, y - lx * sn + ly * cs];
    };
    const pins: SchPlacedPin[] = []; const gfx: SchGfx[] = [];
    for (const u of def.units) {
      if (!(u.unit === 0 || u.unit === unit) || !(u.style === 0 || u.style === 1)) continue;
      for (const p of u.pins) {
        const [px, py] = place(p.x, p.y);
        const dx = Math.cos((p.angle * Math.PI) / 180) * p.length, dy = Math.sin((p.angle * Math.PI) / 180) * p.length; // pin body end, in library coordinates
        const [ex, ey] = place(p.x + dx, p.y + dy);
        pins.push({ number: p.number, name: p.name, x: px, y: py, ex, ey });
      }
      for (const g of u.gfx) {
        const out = g.pts.slice();
        if (g.kind === "circle") { const [cx, cy] = place(out[0], out[1]); gfx.push({ ...g, pts: [cx, cy] }); continue; }
        if (g.kind === "text") { const [tx, ty] = place(out[0], out[1]); gfx.push({ ...g, pts: [tx, ty] }); continue; }
        for (let i = 0; i + 1 < out.length; i += 2) { const [bx, by] = place(out[i], out[i + 1]); out[i] = bx; out[i + 1] = by; }
        if (g.kind === "rect") { const [a, b, c2, d] = out; gfx.push({ ...g, kind: "poly", pts: [a, b, c2, b, c2, d, a, d] }); const q = place(g.pts[0], g.pts[3]), w = place(g.pts[2], g.pts[1]); gfx[gfx.length - 1].pts = [out[0], out[1], q[0], q[1], out[2], out[3], w[0], w[1]]; continue; }
        gfx.push({ ...g, pts: out });
      }
    }
    symbols.push({ libId, ref, value, x, y, rot, mirror, unit, power: def.power || libId.startsWith("power:"), pins, gfx });
  }
  const wires = kids(root, "wire").map((w) => pts(first(w, "pts") ? w : w)).filter((p) => p.length >= 4);
  const buses = kids(root, "bus").map((w) => pts(w)).filter((p) => p.length >= 4);
  const junctions = kids(root, "junction").map((j) => { const a = first(j, "at"); return [num(a?.[1]), num(a?.[2])]; });
  const noConnects = kids(root, "no_connect").map((j) => { const a = first(j, "at"); return [num(a?.[1]), num(a?.[2])]; });
  const labels: SchLabel[] = [];
  for (const [k, kind] of [["label", "local"], ["global_label", "global"], ["hierarchical_label", "hierarchical"]] as const) for (const l of kids(root, k)) { const a = first(l, "at"); labels.push({ name: str(l[1]), x: num(a?.[1]), y: num(a?.[2]), kind }); }
  const sheets: SchSheet[] = kids(root, "sheet").map((sh) => {
    const a = first(sh, "at"), sz = first(sh, "size"); let name = "", file = "";
    for (const p of kids(sh, "property")) { if (str(p[1]) === "Sheetname" || str(p[1]) === "Sheet name") name = str(p[2]); if (str(p[1]) === "Sheetfile" || str(p[1]) === "Sheet file") file = str(p[2]); }
    const pins: SchSheetPin[] = kids(sh, "pin").map((pp) => { const pa = first(pp, "at"); return { name: str(pp[1]), x: num(pa?.[1]), y: num(pa?.[2]) }; });
    return { name, file, x: num(a?.[1]), y: num(a?.[2]), w: num(sz?.[1]), h: num(sz?.[2]), pins };
  });
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  const grow = (x: number, y: number) => { if (x < x0) x0 = x; if (y < y0) y0 = y; if (x > x1) x1 = x; if (y > y1) y1 = y; };
  for (const s of symbols) { grow(s.x, s.y); for (const p of s.pins) { grow(p.x, p.y); grow(p.ex, p.ey); } for (const g of s.gfx) for (let i = 0; i + 1 < g.pts.length; i += 2) grow(g.pts[i], g.pts[i + 1]); }
  for (const w of [...wires, ...buses]) for (let i = 0; i + 1 < w.length; i += 2) grow(w[i], w[i + 1]);
  for (const l of labels) grow(l.x, l.y);
  for (const s of sheets) { grow(s.x, s.y); grow(s.x + s.w, s.y + s.h); }
  if (!Number.isFinite(x0)) { x0 = y0 = 0; x1 = y1 = 100; }
  return { version: str(first(root, "version")?.[1]), title: str(first(first(root, "title_block") ?? [], "title")?.[1]), symbols, wires, buses, junctions, labels, noConnects, sheets, bbox: [x0, y0, x1, y1], notes };
}

// ─────────────────────────────── connectivity ───────────────────────────────
export interface SchNet { name: string | null; pins: { ref: string; pin: string }[]; wires: number[]; }
const Q = 100; // quantise to 0.01 mm
const key = (x: number, y: number) => `${Math.round(x * Q)},${Math.round(y * Q)}`;

export interface SchPorts { rootOfPin: Map<string, string>; hier: Map<string, string>; sheetPin: Map<string, string>; globals: Map<string, string>; }
export function connectivity(m: SchModel): { nets: SchNet[]; netOfPin: Map<string, number>; ports: SchPorts } {
  const parent = new Map<string, string>();
  const find = (a: string): string => { let r = a; while ((parent.get(r) ?? r) !== r) r = parent.get(r)!; let c = a; while ((parent.get(c) ?? c) !== r && c !== r) { const nx = parent.get(c) ?? c; parent.set(c, r); c = nx; } if (!parent.has(r)) parent.set(r, r); return r; };
  const union = (a: string, b: string) => { const ra = find(a), rb = find(b); if (ra !== rb) parent.set(ra, rb); };
  const onSeg = (px: number, py: number, w: number[], i: number) => {
    const ax = w[i], ay = w[i + 1], bx = w[i + 2], by = w[i + 3]; const dx = bx - ax, dy = by - ay; const L2 = dx * dx + dy * dy;
    const t = L2 === 0 ? 0 : Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / L2)); return Math.hypot(ax + t * dx - px, ay + t * dy - py) < 0.005;
  };
  // wires: each segment joins its two ends (polylines join consecutive points)
  const segs: number[][] = [];
  m.wires.forEach((w, wi) => { for (let i = 0; i + 3 < w.length; i += 2) { segs.push([w[i], w[i + 1], w[i + 2], w[i + 3], wi]); union(key(w[i], w[i + 1]), key(w[i + 2], w[i + 3])); } });
  // a point lying along a segment (pin, junction, label, wire end) joins that segment
  const touch = (x: number, y: number) => { const k = key(x, y); parent.has(k) || parent.set(k, k); for (const s of segs) if (onSeg(x, y, s, 0)) union(k, key(s[0], s[1])); return k; };
  for (const s of segs) { touch(s[0], s[1]); touch(s[2], s[3]); }
  for (const j of m.junctions) touch(j[0], j[1]);
  const pinNode = new Map<string, string>(); // "REF.pin" -> point key
  const named = new Map<string, string[]>(); // net name -> point keys carrying it
  const addName = (n: string, k: string) => { const a = named.get(n) ?? []; a.push(k); named.set(n, a); };
  // power symbols name their net by Value (GND, +5V …) and join every symbol of the same name; PWR_FLAG is only an electrical-rule marker — it names nothing (treating it as a net
  // joined two unrelated nets on a real sheet, found by the netlist cross-check)
  for (const s of m.symbols) for (const p of s.pins) { const k = touch(p.x, p.y); if (s.power) { if (s.value !== "PWR_FLAG" && !s.libId.endsWith("PWR_FLAG")) addName(s.value, k); } else pinNode.set(`${s.ref}.${p.number}`, k); }
  for (const l of m.labels) addName(l.name, touch(l.x, l.y)); // same-name labels join (local labels on one sheet, global labels everywhere)
  for (const ks of named.values()) for (let i = 1; i < ks.length; i++) union(ks[0], ks[i]);
  // collect
  const byRoot = new Map<string, SchNet>();
  for (const [rp, k] of pinNode) { const r = find(k); const n = byRoot.get(r) ?? { name: null, pins: [], wires: [] }; const dot = rp.lastIndexOf("."); n.pins.push({ ref: rp.slice(0, dot), pin: rp.slice(dot + 1) }); byRoot.set(r, n); }
  for (const [name, ks] of named) { const r = find(ks[0]); const n = byRoot.get(r); if (n && !n.name) n.name = name; }
  m.wires.forEach((w, wi) => { const r = find(key(w[0], w[1])); const n = byRoot.get(r); if (n) n.wires.push(wi); });
  const nets = [...byRoot.values()].sort((a, b) => b.pins.length - a.pins.length);
  const netOfPin = new Map<string, number>(); nets.forEach((n, i) => n.pins.forEach((p) => netOfPin.set(`${p.ref}.${p.pin}`, i)));
  // PORTS (hierarchy support, written 2026-11-22, untested): the union-find root of every pin, hierarchical label, sheet pin and global name, so hierarchicalConnectivity can join them across files
  const ports: SchPorts = { rootOfPin: new Map(), hier: new Map(), sheetPin: new Map(), globals: new Map() };
  for (const [rp, k] of pinNode) ports.rootOfPin.set(rp, find(k));
  for (const l of m.labels) { const r = find(touch(l.x, l.y)); if (l.kind === "hierarchical") ports.hier.set(l.name, r); else if (l.kind === "global") ports.globals.set(l.name, r); }
  for (const sh of m.sheets) for (const sp of sh.pins ?? []) ports.sheetPin.set(`${sh.name}|${sp.name}`, find(touch(sp.x, sp.y)));
  for (const s of m.symbols) if (s.power && s.value !== "PWR_FLAG" && !s.libId.endsWith("PWR_FLAG")) for (const p of s.pins) ports.globals.set(s.value, find(touch(p.x, p.y)));
  return { nets, netOfPin, ports };
}

/**
 * Nets ACROSS sheets (queue "Sub-sheet schematic nets"; written 2026-11-22, NOT run). Walks the sheet hierarchy from the root (instance path = sheet names joined by "/", depth cap 16, a file
 * that contains itself is cut and reported), runs `connectivity` per instance (so the same file used twice stays two instances), then joins: a parent's sheet pin NAME with the child's
 * hierarchical label of that name; global labels and power names (+5V, GND) across ALL instances. Pins are reported as "path/REF" (root refs are unprefixed). `load(file)` returns the parsed
 * child model or null (reported in `missing`, never silently skipped).
 */
export function hierarchicalConnectivity(rootModel: SchModel, load: (file: string) => SchModel | null): { nets: SchNet[]; instances: string[]; missing: string[]; cut: string[] } {
  const parent = new Map<string, string>();
  const find = (a: string): string => { let r = a; while ((parent.get(r) ?? r) !== r) r = parent.get(r)!; parent.set(a, r); return r; };
  const union = (a: string, b: string) => { const ra = find(a), rb = find(b); if (ra !== rb) parent.set(ra, rb); };
  const instances: string[] = [], missing: string[] = [], cut: string[] = [];
  const pinsOf: { id: string; ref: string; pin: string; name: string | null }[] = [];
  const globalsSeen = new Map<string, string>();
  const names = new Map<string, string>();
  const visit = (m: SchModel, path: string, chain: string[]) => {
    instances.push(path || "/");
    const c = connectivity(m);
    const id = (r: string) => `${path}#${r}`;
    c.nets.forEach((n) => { if (n.name) { /* names resolved below */ } });
    for (const [rp, r] of c.ports.rootOfPin) { const dot = rp.lastIndexOf("."); pinsOf.push({ id: id(r), ref: (path ? path + "/" : "") + rp.slice(0, dot), pin: rp.slice(dot + 1), name: null }); }
    for (const n of c.nets) if (n.name) for (const pn of n.pins) { const r = c.ports.rootOfPin.get(`${pn.ref}.${pn.pin}`); if (r) names.set(id(r), n.name); }
    for (const [gname, r] of c.ports.globals) { const prev = globalsSeen.get(gname); if (prev) union(prev, id(r)); else globalsSeen.set(gname, id(r)); }
    for (const sh of m.sheets) {
      const childPath = (path ? path + "/" : "") + sh.name;
      if (chain.includes(sh.file)) { cut.push(`${childPath} (${sh.file} contains itself)`); continue; }
      if (chain.length >= 16) { cut.push(`${childPath} (depth cap)`); continue; }
      const child = load(sh.file);
      if (!child) { missing.push(`${childPath} -> ${sh.file}`); continue; }
      const cc = connectivity(child);
      for (const sp of sh.pins ?? []) {
        const pr = c.ports.sheetPin.get(`${sh.name}|${sp.name}`), hr = cc.ports.hier.get(sp.name);
        if (pr && hr) union(id(pr), `${childPath}#${hr}`);
      }
      visit(child, childPath, [...chain, sh.file]);
    }
  };
  visit(rootModel, "", [""]);
  const byRoot = new Map<string, SchNet>();
  for (const p of pinsOf) { const r = find(p.id); const n = byRoot.get(r) ?? { name: null, pins: [], wires: [] }; n.pins.push({ ref: p.ref, pin: p.pin }); const nm = names.get(p.id); if (nm && !n.name) n.name = nm; byRoot.set(r, n); }
  return { nets: [...byRoot.values()].sort((a, b) => b.pins.length - a.pins.length), instances, missing, cut };
}
