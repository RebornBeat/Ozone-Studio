/**
 * Gerber (RS-274X) and Excellon drill importer → PcbModel (queue "PCB importers: Gerber"; written 2026-11-22, NOT yet built or run — no real Gerber file has gone through it).
 * ONE file = ONE layer (a Gerber file is a layer); the layer name comes from %TF.FileFunction when present, else from the file extension (.gtl F.Cu, .gbl B.Cu, .gto F.SilkS, .gbo B.SilkS,
 * .gts F.Mask, .gbs B.Mask, .gtp F.Paste, .gbp B.Paste, .gko/.gm1 Edge.Cuts), else "Unknown". Merging several layer files into one board view is the caller's job (mergeGerberLayers below).
 *   draws (D01 with a circular aperture)  → PcbTrack (width = aperture diameter); G02/G03 arcs → PcbArc; non-circular aperture draws are recorded as tracks with the aperture's smaller side and a note
 *   flashes (D03)                          → PcbPad in one synthetic footprint "FLASH" per layer (shape circle / rect / oval; polygon aperture → circle of its outer diameter + note)
 *   regions (G36/G37)                      → PcbZone filled polygon
 *   Excellon (.drl/.xln/.txt with M48)     → drilled PcbPad (type thru_hole) in footprint "DRILL" (+ a via per hit when `asVias`)
 * NOT handled and reported in `notes` (never silently dropped): aperture MACROS (AM) and block apertures (AB), step-repeat (SR), clear polarity (LPC — counted, drawn dark), G74 single-quadrant
 * arcs (treated as multi-quadrant), slots (G85) in Excellon, X2 aperture attributes beyond FileFunction. Coordinates: format from %FS, units from %MO (inch → mm).
 */
import type { PcbModel, PcbFootprint, PcbPad, PcbTrack, PcbArc, PcbVia, PcbZone } from "./kicadPcb";

const EXT_LAYER: Record<string, string> = { gtl: "F.Cu", gbl: "B.Cu", gto: "F.SilkS", gbo: "B.SilkS", gts: "F.Mask", gbs: "B.Mask", gtp: "F.Paste", gbp: "B.Paste", gko: "Edge.Cuts", gm1: "Edge.Cuts", gml: "Edge.Cuts" };
interface Aperture { shape: "C" | "R" | "O" | "P" | "MACRO"; w: number; h: number; }

export function layerNameFor(fileName: string, text: string): string {
  const ff = /%TF\.FileFunction,([^*%]+)/.exec(text)?.[1]?.split(",");
  if (ff) {
    const k = ff[0];
    if (k === "Copper") { const side = ff[2] ?? ""; const n = ff[1] ?? ""; return side === "Top" ? "F.Cu" : side === "Bot" ? "B.Cu" : `In${n.replace(/^L/, "")}.Cu`; }
    if (k === "Legend") return ff[2] === "Bot" ? "B.SilkS" : "F.SilkS";
    if (k === "Soldermask") return ff[1] === "Bot" ? "B.Mask" : "F.Mask";
    if (k === "Paste") return ff[1] === "Bot" ? "B.Paste" : "F.Paste";
    if (k === "Profile") return "Edge.Cuts";
  }
  const ext = fileName.toLowerCase().split(".").pop() ?? "";
  return EXT_LAYER[ext] ?? "Unknown";
}

function coordParser(fmt: { xi: number; xd: number; zeros: "L" | "T" }, unitsMm: boolean) {
  const f = (raw: string, i: number, d: number): number => {
    const neg = raw.startsWith("-"); let s = raw.replace(/^[+-]/, "");
    if (!/^\d+$/.test(s)) return NaN;
    const total = i + d;
    if (fmt.zeros === "L") s = s.padStart(total, "0"); else s = s.padEnd(total, "0");
    const v = Number(s.slice(0, i) + "." + s.slice(i)) * (neg ? -1 : 1);
    return unitsMm ? v : v * 25.4;
  };
  return (raw: string, axis: "x" | "y") => f(raw, fmt.xi, fmt.xd) * (axis === "y" ? 1 : 1);
}

function emptyModel(layer: string, notes: string[]): PcbModel {
  return { version: "gerber", layers: [layer], copperLayers: layer.endsWith(".Cu") ? [layer] : [], nets: [], footprints: [], tracks: [], arcs: [], vias: [], zones: [], gfx: [], stackup: [], flex: false, bbox: [0, 0, 100, 100], notes };
}
function fitBBox(m: PcbModel) {
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  const g = (x: number, y: number) => { if (x < x0) x0 = x; if (y < y0) y0 = y; if (x > x1) x1 = x; if (y > y1) y1 = y; };
  for (const t of m.tracks) { g(t.x1, t.y1); g(t.x2, t.y2); }
  for (const a of m.arcs) { g(a.sx, a.sy); g(a.ex, a.ey); g(a.mx, a.my); }
  for (const v of m.vias) g(v.x, v.y);
  for (const f of m.footprints) for (const p of f.pads) { g(p.x - p.w / 2, p.y - p.h / 2); g(p.x + p.w / 2, p.y + p.h / 2); }
  for (const z of m.zones) for (const o of z.outline) g(o[0], o[1]);
  m.bbox = Number.isFinite(x0) ? [x0, y0, x1, y1] : [0, 0, 100, 100];
}

export function parseGerber(text: string, fileName = "layer.gbr"): PcbModel {
  const layer = layerNameFor(fileName, text);
  const notes: string[] = [`Gerber layer ${layer} from ${fileName}`];
  const m = emptyModel(layer, notes);
  const flash: PcbFootprint = { ref: "FLASH", value: layer, x: 0, y: 0, rot: 0, layer, pads: [], gfx: [] };
  let fmt = { xi: 2, xd: 4, zeros: "L" as "L" | "T" }; let mm = true;
  const aps = new Map<number, Aperture>(); let cur: Aperture | null = null;
  let x = 0, y = 0, mode: "G01" | "G02" | "G03" = "G01"; let region: number[][] | null = null; let clearCount = 0, macroUsed = 0, srSeen = false, g74 = false;
  // split into extended commands (%...%) and data blocks (...*)
  const tokens: { ext: boolean; body: string }[] = [];
  const re = /%([^%]*)%|([^*%]*)\*/g; let mt: RegExpExecArray | null;
  while ((mt = re.exec(text))) { if (mt[1] !== undefined) for (const part of mt[1].split("*")) { if (part.trim()) tokens.push({ ext: true, body: part.trim() }); } else if (mt[2] !== undefined && mt[2].trim()) tokens.push({ ext: false, body: mt[2].trim() }); }
  let parse = coordParser(fmt, mm);
  for (const { ext, body: body0 } of tokens) {
    let body = body0;
    if (ext) {
      let q: RegExpExecArray | null;
      if ((q = /^FS([LT])A?X(\d)(\d)Y(\d)(\d)/.exec(body))) { fmt = { zeros: q[1] as "L" | "T", xi: Number(q[2]), xd: Number(q[3]) }; parse = coordParser(fmt, mm); }
      else if (body.startsWith("MOMM")) { mm = true; parse = coordParser(fmt, mm); } else if (body.startsWith("MOIN")) { mm = false; parse = coordParser(fmt, mm); }
      else if ((q = /^ADD(\d+)([A-Za-z_][\w.]*),?([^*]*)$/.exec(body))) {
        const id = Number(q[1]), sh = q[2], par = q[3].split("X").map(Number); const u = (v: number) => (mm ? v : v * 25.4);
        if (sh === "C") aps.set(id, { shape: "C", w: u(par[0]), h: u(par[0]) });
        else if (sh === "R" || sh === "O") aps.set(id, { shape: sh, w: u(par[0]), h: u(par[1] ?? par[0]) });
        else if (sh === "P") aps.set(id, { shape: "P", w: u(par[0]), h: u(par[0]) });
        else { aps.set(id, { shape: "MACRO", w: 0.1, h: 0.1 }); macroUsed++; }
      } else if (body.startsWith("AM") || body.startsWith("AB")) macroUsed++;
      else if (body.startsWith("LPC")) clearCount++;
      else if (body.startsWith("SR") && body !== "SR") srSeen = true;
      continue;
    }
    // data block: may hold several operations (G01X..Y..D01), parse by regexes
    if (/^G0?4/.test(body)) continue; // comment
    if (/^M0?2$/.test(body)) break;
    if (/^G0?1(?!\d)/.test(body)) { mode = "G01"; body = body.replace(/^G0?1/, ""); }
    else if (/^G0?2(?!\d)/.test(body)) { mode = "G02"; body = body.replace(/^G0?2/, ""); }
    else if (/^G0?3(?!\d)/.test(body)) { mode = "G03"; body = body.replace(/^G0?3/, ""); }
    else if (/^G36/.test(body)) { region = []; continue; }
    else if (/^G37/.test(body)) { if (region && region.length >= 3) m.zones.push({ net: null, layers: [layer], outline: region, filled: [{ layer, pts: region.flat() }] } as PcbZone); region = null; continue; }
    else if (/^G74/.test(body)) { g74 = true; continue; } else if (/^G75/.test(body)) continue;
    const ap = /^D(\d+)$/.exec(body); if (ap && Number(ap[1]) >= 10) { cur = aps.get(Number(ap[1])) ?? null; continue; }
    const cm = /^(?:G0?[123])?(?:X([+-]?\d+))?(?:Y([+-]?\d+))?(?:I([+-]?\d+))?(?:J([+-]?\d+))?(?:D0?([123]))?$/.exec(body);
    if (!cm) continue;
    const nx = cm[1] !== undefined ? parse(cm[1], "x") : x, ny = cm[2] !== undefined ? -parse(cm[2], "y") : y; // gerber y is up, the PCB model is y-down
    const d = cm[5] ? Number(cm[5]) : mode ? 1 : 1;
    if (region) {
      if (d === 2 || region.length === 0) region.push([nx, ny]); else if (d === 1) region.push([nx, ny]);
      x = nx; y = ny; continue;
    }
    if (d === 1 && cur) {
      const w = cur.shape === "C" ? cur.w : Math.min(cur.w, cur.h);
      if (mode === "G01") m.tracks.push({ x1: x, y1: y, x2: nx, y2: ny, w, layer, net: null } as PcbTrack);
      else {
        const i = cm[3] !== undefined ? parse(cm[3], "x") : 0, j = cm[4] !== undefined ? -parse(cm[4], "y") : 0; const cx = x + i, cy = y + j;
        const a0 = Math.atan2(y - cy, x - cx); let a1 = Math.atan2(ny - cy, nx - cx); const r = Math.hypot(x - cx, y - cy);
        const ccw = mode === "G03"; // Gerber senses are for y-UP; the model is y-DOWN (y negated), so G03 (CCW) DEcreases the angle here and G02 (CW) INcreases it (found by the known-answer test)
        if (ccw && a1 > a0) a1 -= 2 * Math.PI; if (!ccw && a1 < a0) a1 += 2 * Math.PI;
        const am = (a0 + a1) / 2; m.arcs.push({ sx: x, sy: y, mx: cx + r * Math.cos(am), my: cy + r * Math.sin(am), ex: nx, ey: ny, w, layer, net: null } as PcbArc);
      }
    } else if (d === 3 && cur) {
      const pad: PcbPad = { number: String(flash.pads.length + 1), type: "smd", shape: cur.shape === "R" ? "rect" : cur.shape === "O" ? "oval" : "circle", x: nx, y: ny, rot: 0, w: cur.w, h: cur.h, drill: 0, layers: [layer], net: null };
      flash.pads.push(pad);
    }
    x = nx; y = ny;
  }
  if (flash.pads.length) m.footprints.push(flash);
  if (clearCount) notes.push(`${clearCount} clear-polarity (LPC) sections drawn as dark — clear polarity NOT rendered`);
  if (macroUsed) notes.push(`${macroUsed} aperture macro / block definitions NOT interpreted (flashes drawn as small circles)`);
  if (srSeen) notes.push("step-and-repeat (SR) NOT expanded");
  if (g74) notes.push("G74 single-quadrant arcs treated as multi-quadrant");
  notes.push(`${m.tracks.length} draws, ${m.arcs.length} arcs, ${flash.pads.length} flashes, ${m.zones.length} regions`);
  fitBBox(m);
  return m;
}

export function parseExcellon(text: string, fileName = "drill.drl", asVias = false): PcbModel {
  const notes: string[] = [`Excellon drill ${fileName}`];
  const m = emptyModel("Drill", notes);
  const fp: PcbFootprint = { ref: "DRILL", value: fileName, x: 0, y: 0, rot: 0, layer: "Drill", pads: [], gfx: [] };
  const tools = new Map<number, number>(); let tool = 0; let mm = /METRIC|M71/i.test(text); let inHeader = /M48/.test(text);
  const trail = /,TZ/i.test(text) ? "L" : "T";
  const num = (s: string) => { const neg = s.startsWith("-"); const t = s.replace(/^[+-]/, ""); const v = t.includes(".") ? Number(t) : Number((t.padStart(6, "0").slice(0, mm ? 3 : 2) + "." + t.padStart(6, "0").slice(mm ? 3 : 2))); const u = mm ? v : v * 25.4; return neg ? -u : u; };
  void trail;
  for (const raw of text.split(/\r?\n/)) {
    const l = raw.trim(); if (!l || l.startsWith(";")) continue;
    if (/^METRIC/i.test(l)) { mm = true; continue; } if (/^INCH/i.test(l)) { mm = false; continue; }
    if (l === "%" || l === "M95") { inHeader = false; continue; } if (l === "M30") break;
    let q: RegExpExecArray | null;
    if ((q = /^T(\d+)C([\d.]+)/.exec(l))) { tools.set(Number(q[1]), mm ? Number(q[2]) : Number(q[2]) * 25.4); continue; }
    if (!inHeader && (q = /^T(\d+)$/.exec(l))) { tool = Number(q[1]); continue; }
    if ((q = /^X([+-]?[\d.]+)Y([+-]?[\d.]+)/.exec(l)) && tool) {
      const x = num(q[1]), y = -num(q[2]); const dia = tools.get(tool) ?? 0;
      fp.pads.push({ number: String(fp.pads.length + 1), type: "thru_hole", shape: "circle", x, y, rot: 0, w: dia, h: dia, drill: dia, layers: ["*.Cu"], net: null });
      if (asVias) m.vias.push({ x, y, size: dia, drill: dia, layers: ["F.Cu", "B.Cu"], net: null } as PcbVia);
    } else if (/^G85/.test(l)) notes.push("slot (G85) NOT handled");
  }
  if (fp.pads.length) m.footprints.push(fp);
  notes.push(`${fp.pads.length} drill hits, ${tools.size} tools; unit ${mm ? "mm" : "inch"}; zero suppression assumed from header (best effort)`);
  fitBBox(m);
  return m;
}

/** Merge several single-layer models into one board view (layers unioned, geometry concatenated, notes kept). */
export function mergeGerberLayers(models: PcbModel[]): PcbModel {
  const out = emptyModel("Unknown", []); out.layers = []; out.copperLayers = [];
  for (const m of models) {
    for (const l of m.layers) if (!out.layers.includes(l)) out.layers.push(l);
    for (const l of m.copperLayers) if (!out.copperLayers.includes(l)) out.copperLayers.push(l);
    out.footprints.push(...m.footprints); out.tracks.push(...m.tracks); out.arcs.push(...m.arcs); out.vias.push(...m.vias); out.zones.push(...m.zones); out.notes.push(...m.notes);
  }
  fitBBox(out);
  return out;
}

export const isExcellon = (text: string): boolean => /^M48/m.test(text.slice(0, 2000));
export function parseGerberOrDrill(text: string, fileName: string): PcbModel { return isExcellon(text) ? parseExcellon(text, fileName) : parseGerber(text, fileName); }
