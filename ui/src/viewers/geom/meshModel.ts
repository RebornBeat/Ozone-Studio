/**
 * Native mesh model + RAW-file parsers (OBJ / STL / PLY / glTF-GLB) for the UI viewers.
 *
 * PURE: no DOM, no React, no three.js — so it runs in a Web Worker, in the viewer, and under plain Node for the cross-check tests
 * (ui/tests/viewers/). It mirrors assets/pipelines/modalities/3D/readers.rs (parse_obj / parse_stl / parse_ply / parse_gltf): polygons are KEPT as
 * polygons (n-gons are data, not noise) — the renderer fan-triangulates for drawing only.
 *
 * Big files: OBJ is parsed incrementally from text slices (`ObjAccumulator.push`) so a file is never held as one giant string; STL welding uses an
 * open-addressing hash over the float bit patterns (no per-vertex string keys); everything lands in typed arrays. There is no size refusal.
 */

export interface MeshModel {
  name: string;
  /** xyz triples */
  positions: Float64Array;
  /** polygon p uses faceIndex[faceStart[p] .. faceStart[p+1]) */
  faceStart: Uint32Array;
  faceIndex: Uint32Array;
  /** per-corner UV (same layout as faceIndex, 2 floats per corner) when the source had UVs */
  cornerUV?: Float32Array;
  format: string;
  /** object / group structure of the file (OBJ `o` / `g`, glTF primitives): RELATIONSHIPS between parts are data — polygon range [faceStart, faceEnd) per group */
  groups?: MeshGroup[];
  /** material runs (OBJ `usemtl`): polygons from `faceStart` on use `name` until the next run */
  materialRuns?: { name: string; faceStart: number }[];
  /** polylines / line elements (OBJ `l`, glTF line modes) as vertex-index pairs */
  lineIndex?: Uint32Array;
  /** point elements (OBJ `p`, glTF points) as vertex indices */
  pointIndex?: Uint32Array;
  /** honest notes: things the reader could not do or skipped */
  notes: string[];
}

export interface MeshGroup {
  name: string;
  faceStart: number;
  faceEnd: number;
}

// ───────────────────────────── growable typed arrays ─────────────────────────────
class GrowF64 {
  a = new Float64Array(1024);
  n = 0;
  push3(x: number, y: number, z: number) {
    if (this.n + 3 > this.a.length) { const b = new Float64Array(this.a.length * 2); b.set(this.a); this.a = b; }
    this.a[this.n++] = x; this.a[this.n++] = y; this.a[this.n++] = z;
  }
  done() { return this.a.slice(0, this.n); }
}
class GrowU32 {
  a = new Uint32Array(1024);
  n = 0;
  push(v: number) {
    if (this.n >= this.a.length) { const b = new Uint32Array(this.a.length * 2); b.set(this.a); this.a = b; }
    this.a[this.n++] = v;
  }
  done() { return this.a.slice(0, this.n); }
}
class GrowF32 {
  a = new Float32Array(1024);
  n = 0;
  push2(x: number, y: number) {
    if (this.n + 2 > this.a.length) { const b = new Float32Array(this.a.length * 2); b.set(this.a); this.a = b; }
    this.a[this.n++] = x; this.a[this.n++] = y;
  }
  done() { return this.a.slice(0, this.n); }
}

// ─────────────────────────────────── OBJ ───────────────────────────────────
/** Incremental OBJ reader: feed text slices in order, then `finish()`. Lines may be split across slices. */
/** REFERENCE implementation (string based), kept for the equivalence tests; the viewer uses ObjByteParser (adds groups / materials / lines / points). */
export class ObjAccumulator {
  private pos = new GrowF64();
  private vt: number[] = [];
  private fs = new GrowU32();
  private fi = new GrowU32();
  private cuv = new GrowF32();
  private carry = "";
  private sawUV = false;
  private anyFaceWithoutUV = false;
  private badFaces = 0;
  private name = "obj";

  constructor() { this.fs.push(0); }

  push(text: string) {
    const s = this.carry + text;
    let start = 0;
    for (;;) {
      const nl = s.indexOf("\n", start);
      if (nl < 0) break;
      this.line(s, start, nl);
      start = nl + 1;
    }
    this.carry = s.slice(start);
  }

  private line(s: string, from: number, to: number) {
    while (from < to && (s.charCodeAt(from) <= 32)) from++;
    while (to > from && (s.charCodeAt(to - 1) <= 32)) to--;
    if (to <= from) return;
    const c0 = s.charCodeAt(from), c1 = s.charCodeAt(from + 1);
    if (c0 === 35) return; // '#'
    if (c0 === 118 && c1 === 32) { // "v "
      const p = s.slice(from + 2, to).trim().split(/\s+/);
      const x = +p[0], y = +p[1], z = +p[2];
      if (Number.isFinite(x) && Number.isFinite(y) && Number.isFinite(z)) this.pos.push3(x, y, z);
    } else if (c0 === 118 && c1 === 116) { // "vt"
      const p = s.slice(from + 3, to).trim().split(/\s+/);
      this.vt.push(+p[0] || 0, +p[1] || 0);
    } else if (c0 === 102 && c1 === 32) { // "f "
      const toks = s.slice(from + 2, to).trim().split(/\s+/);
      const vc = this.pos.n / 3;
      const idx: number[] = [];
      const uvs: number[] = [];
      let ok = true;
      for (const t of toks) {
        const parts = t.split("/");
        let v = parseInt(parts[0], 10);
        if (!Number.isFinite(v)) { ok = false; break; }
        v = v < 0 ? vc + v : v - 1;
        if (v < 0 || v >= vc) { ok = false; break; }
        idx.push(v);
        if (parts.length > 1 && parts[1] !== "") {
          let t2 = parseInt(parts[1], 10);
          const tc = this.vt.length / 2;
          t2 = t2 < 0 ? tc + t2 : t2 - 1;
          if (t2 >= 0 && t2 < tc) { uvs.push(this.vt[t2 * 2], this.vt[t2 * 2 + 1]); this.sawUV = true; continue; }
        }
        uvs.push(0, 0);
        this.anyFaceWithoutUV = true;
      }
      if (!ok || idx.length < 3) { this.badFaces++; return; }
      for (let i = 0; i < idx.length; i++) { this.fi.push(idx[i]); this.cuv.push2(uvs[i * 2], uvs[i * 2 + 1]); }
      this.fs.push(this.fi.n);
    } else if ((c0 === 111 || c0 === 103) && c1 === 32) { // "o " / "g "
      if (this.name === "obj") this.name = s.slice(from + 2, to).trim() || "obj";
    }
  }

  finish(): MeshModel {
    if (this.carry.trim()) { this.line(this.carry, 0, this.carry.length); this.carry = ""; }
    const notes: string[] = [];
    if (this.badFaces) notes.push(`${this.badFaces} face line(s) skipped (bad or out-of-range indices)`);
    if (this.sawUV && this.anyFaceWithoutUV) notes.push("some corners had no UV (stored as 0,0)");
    return {
      name: this.name,
      positions: this.pos.done(),
      faceStart: this.fs.done(),
      faceIndex: this.fi.done(),
      cornerUV: this.sawUV ? this.cuv.done() : undefined,
      format: "OBJ",
      notes,
    };
  }
}

/**
 * Byte-level OBJ reader (no per-line strings, no regex, no split): scans Uint8Array slices, parses numbers in place. Floats use the exact fast path (an integer mantissa of at
 * most 15 digits divided by an exact power of ten is correctly rounded by IEEE division, i.e. identical to parseFloat); anything outside it falls back to parseFloat on a
 * small slice. Feed slices in order with `push`, then `finish()`. Produces the SAME MeshModel as ObjAccumulator (checked in ui/tests/viewers/mesh.test.ts).
 */
const POW10 = [1, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22];
export class ObjByteParser {
  private pos = new GrowF64();
  private vt = new GrowF32();
  private fs = new GrowU32();
  private fi = new GrowU32();
  private cuv = new GrowF32();
  private carry: Uint8Array = new Uint8Array(0);
  private sawUV = false;
  private anyNoUV = false;
  private bad = 0;
  private name = "obj";
  private scratch: number[] = [];
  private uvScratch: number[] = [];
  private p = 0; // cursor used by the number readers
  private groups: MeshGroup[] = [];
  private mats: { name: string; faceStart: number }[] = [];
  private lines = new GrowU32();
  private points = new GrowU32();
  private sawNormals = false;
  constructor() { this.fs.push(0); }

  push(chunk: Uint8Array) {
    let buf = chunk;
    if (this.carry.length) { buf = new Uint8Array(this.carry.length + chunk.length); buf.set(this.carry, 0); buf.set(chunk, this.carry.length); }
    let start = 0;
    for (;;) {
      const nl = buf.indexOf(10, start);
      if (nl < 0) break;
      this.line(buf, start, nl);
      start = nl + 1;
    }
    this.carry = start < buf.length ? buf.slice(start) : new Uint8Array(0);
  }

  private num(b: Uint8Array, end: number): number {
    // skips spaces, reads one float starting at this.p, leaves this.p after it; NaN when there is none
    let p = this.p;
    while (p < end && (b[p] === 32 || b[p] === 9)) p++;
    const s0 = p;
    let neg = false;
    if (b[p] === 45) { neg = true; p++; } else if (b[p] === 43) p++;
    let mant = 0, digits = 0, frac = 0, seenDot = false, any = false;
    for (; p < end; p++) {
      const c = b[p];
      if (c >= 48 && c <= 57) { any = true; if (digits < 15) { mant = mant * 10 + (c - 48); digits++; if (seenDot) frac++; } else { digits = 99; } /* more than 15 significant digits: not on the exact fast path */ } else if (c === 46 && !seenDot) seenDot = true; else break;
    }
    let exp = 0, hasExp = false;
    if (p < end && (b[p] === 101 || b[p] === 69)) {
      hasExp = true; p++;
      let eneg = false;
      if (b[p] === 45) { eneg = true; p++; } else if (b[p] === 43) p++;
      for (; p < end && b[p] >= 48 && b[p] <= 57; p++) exp = exp * 10 + (b[p] - 48);
      if (eneg) exp = -exp;
    }
    this.p = p;
    if (!any) return NaN;
    if (digits <= 15 && !hasExp && frac <= 22) { const v = mant / POW10[frac]; return neg ? -v : v; }
    // outside the exact fast path: let the platform parse the token
    let q = s0; while (q < end && b[q] > 32) q++;
    let str = ""; for (let i = s0; i < q; i++) str += String.fromCharCode(b[i]);
    this.p = q;
    return parseFloat(str);
  }

  private int(b: Uint8Array, end: number): number {
    // reads an optionally signed integer at this.p (no leading spaces expected); returns NaN when none
    let p = this.p, neg = false;
    if (b[p] === 45) { neg = true; p++; } else if (b[p] === 43) p++;
    let v = 0, any = false;
    for (; p < end && b[p] >= 48 && b[p] <= 57; p++) { v = v * 10 + (b[p] - 48); any = true; }
    this.p = p;
    return any ? (neg ? -v : v) : NaN;
  }

  private line(b: Uint8Array, from: number, to: number) {
    while (from < to && b[from] <= 32) from++;
    while (to > from && b[to - 1] <= 32) to--;
    if (to <= from) return;
    const c0 = b[from], c1 = b[from + 1];
    if (c0 === 35) return;
    if (c0 === 118 && c1 === 32) {
      this.p = from + 2;
      const x = this.num(b, to), y = this.num(b, to), z = this.num(b, to);
      if (x === x && y === y && z === z) this.pos.push3(x, y, z);
    } else if (c0 === 118 && c1 === 116) {
      this.p = from + 3;
      const u = this.num(b, to), v = this.num(b, to);
      this.vt.push2(u === u ? u : 0, v === v ? v : 0);
    } else if (c0 === 102 && c1 === 32) {
      const vc = this.pos.n / 3, tc = this.vt.n / 2;
      const idx = this.scratch; idx.length = 0;
      const uvs = this.uvScratch; uvs.length = 0;
      let p = from + 2, ok = true;
      while (p < to) {
        while (p < to && (b[p] === 32 || b[p] === 9)) p++;
        if (p >= to) break;
        this.p = p;
        let v = this.int(b, to);
        if (v !== v) { ok = false; break; }
        v = v < 0 ? vc + v : v - 1;
        if (v < 0 || v >= vc) { ok = false; break; }
        idx.push(v);
        let uvDone = false;
        if (b[this.p] === 47) {
          this.p++;
          if (b[this.p] !== 47) {
            let t = this.int(b, to);
            if (t === t) { t = t < 0 ? tc + t : t - 1; if (t >= 0 && t < tc) { uvs.push(this.vt.a[t * 2], this.vt.a[t * 2 + 1]); this.sawUV = true; uvDone = true; } }
          }
          while (this.p < to && b[this.p] === 47) { this.p++; this.int(b, to); } // skip /vn
        }
        if (!uvDone) { uvs.push(0, 0); this.anyNoUV = true; }
        p = this.p;
        while (p < to && b[p] > 32) p++;
      }
      if (!ok || idx.length < 3) { this.bad++; return; }
      for (let i = 0; i < idx.length; i++) { this.fi.push(idx[i]); this.cuv.push2(uvs[i * 2], uvs[i * 2 + 1]); }
      this.fs.push(this.fi.n);
    } else if ((c0 === 111 || c0 === 103) && c1 === 32) {
      let s2 = ""; for (let i = from + 2; i < to; i++) s2 += String.fromCharCode(b[i]);
      const name = s2.trim() || "group" + this.groups.length;
      if (this.name === "obj") this.name = name;
      this.groups.push({ name, faceStart: this.fs.n - 1, faceEnd: this.fs.n - 1 });
    } else if (b[from] === 117 && b[from + 1] === 115 && b[from + 2] === 101 && b[from + 3] === 109 && b[from + 4] === 116 && b[from + 5] === 108) { // usemtl
      let s2 = ""; for (let i = from + 7; i < to; i++) s2 += String.fromCharCode(b[i]);
      this.mats.push({ name: s2.trim(), faceStart: this.fs.n - 1 });
    } else if (c0 === 108 && c1 === 32) { // "l a b c" polyline -> consecutive pairs
      const vc = this.pos.n / 3;
      let p = from + 2, prev = -1;
      while (p < to) {
        while (p < to && (b[p] === 32 || b[p] === 9)) p++;
        if (p >= to) break;
        this.p = p;
        let v = this.int(b, to);
        if (v === v) { v = v < 0 ? vc + v : v - 1; if (v >= 0 && v < vc) { if (prev >= 0) { this.lines.push(prev); this.lines.push(v); } prev = v; } }
        p = this.p; while (p < to && b[p] > 32) p++;
      }
    } else if (c0 === 112 && c1 === 32) { // "p a b c" points
      const vc = this.pos.n / 3;
      let p = from + 2;
      while (p < to) {
        while (p < to && (b[p] === 32 || b[p] === 9)) p++;
        if (p >= to) break;
        this.p = p;
        let v = this.int(b, to);
        if (v === v) { v = v < 0 ? vc + v : v - 1; if (v >= 0 && v < vc) this.points.push(v); }
        p = this.p; while (p < to && b[p] > 32) p++;
      }
    } else if (c0 === 118 && c1 === 110) { this.sawNormals = true; }
  }

  finish(): MeshModel {
    if (this.carry.length) { const c = this.carry; this.carry = new Uint8Array(0); this.line(c, 0, c.length); }
    const notes: string[] = [];
    if (this.bad) notes.push(`${this.bad} face line(s) skipped (bad or out-of-range indices)`);
    if (this.sawUV && this.anyNoUV) notes.push("some corners had no UV (stored as 0,0)");
    if (this.sawNormals) notes.push("the file's vertex normals are not stored by the viewer (shading normals are recomputed from the faces)");
    const nFaces = this.fs.n - 1;
    const groups = this.groups.map((g, i) => ({ ...g, faceEnd: i + 1 < this.groups.length ? this.groups[i + 1].faceStart : nFaces })).filter((g) => g.faceEnd > g.faceStart);
    return {
      name: this.name, positions: this.pos.done(), faceStart: this.fs.done(), faceIndex: this.fi.done(), cornerUV: this.sawUV ? this.cuv.done() : undefined, format: "OBJ", notes,
      groups: groups.length ? groups : undefined, materialRuns: this.mats.length ? this.mats : undefined,
      lineIndex: this.lines.n ? this.lines.done() : undefined, pointIndex: this.points.n ? this.points.done() : undefined,
    };
  }
}

export function parseObjText(text: string): MeshModel {
  const acc = new ObjAccumulator();
  const SLICE = 8 * 1024 * 1024;
  for (let i = 0; i < text.length; i += SLICE) acc.push(text.slice(i, i + SLICE));
  return acc.finish();
}

// ─────────────────────────────────── STL ───────────────────────────────────
/** open-addressing weld table over float32 bit patterns (STL stores every triangle corner separately) */
class Welder {
  private table: Int32Array;
  private mask: number;
  readonly pos = new GrowF64();
  count = 0;
  constructor(expected: number) {
    let size = 1024;
    while (size < expected * 2) size *= 2;
    this.table = new Int32Array(size).fill(-1);
    this.mask = size - 1;
  }
  private grow() {
    const old = this.table;
    const size = old.length * 2;
    this.table = new Int32Array(size).fill(-1);
    this.mask = size - 1;
    for (let v = 0; v < this.count; v++) {
      let h = this.hash(this.pos.a[v * 3], this.pos.a[v * 3 + 1], this.pos.a[v * 3 + 2]);
      while (this.table[h] !== -1) h = (h + 1) & this.mask;
      this.table[h] = v;
    }
  }
  private static f32 = new Float32Array(3);
  private static u32 = new Uint32Array(Welder.f32.buffer);
  private hash(x: number, y: number, z: number): number {
    const f = Welder.f32, u = Welder.u32;
    f[0] = x; f[1] = y; f[2] = z;
    let h = 2166136261 >>> 0;
    for (let i = 0; i < 3; i++) { h ^= u[i]; h = Math.imul(h, 16777619) >>> 0; h ^= h >>> 15; }
    return h & this.mask;
  }
  add(x: number, y: number, z: number): number {
    if ((this.count + 1) * 2 > this.table.length) this.grow();
    let h = this.hash(x, y, z);
    for (;;) {
      const v = this.table[h];
      if (v === -1) {
        this.pos.push3(x, y, z);
        this.table[h] = this.count;
        return this.count++;
      }
      const px = this.pos.a[v * 3], py = this.pos.a[v * 3 + 1], pz = this.pos.a[v * 3 + 2];
      if (Math.fround(px) === Math.fround(x) && Math.fround(py) === Math.fround(y) && Math.fround(pz) === Math.fround(z)) return v;
      h = (h + 1) & this.mask;
    }
  }
}

export function parseStl(buf: ArrayBuffer): MeshModel {
  const notes: string[] = [];
  const dv = new DataView(buf);
  const len = buf.byteLength;
  let binary = false;
  if (len >= 84) {
    const n = dv.getUint32(80, true);
    if (84 + n * 50 === len) binary = true;
  }
  const w = new Welder(1024);
  const fi = new GrowU32();
  const fs = new GrowU32();
  fs.push(0);
  if (binary) {
    const n = dv.getUint32(80, true);
    for (let t = 0; t < n; t++) {
      const o = 84 + t * 50 + 12;
      for (let k = 0; k < 3; k++) {
        fi.push(w.add(dv.getFloat32(o + k * 12, true), dv.getFloat32(o + k * 12 + 4, true), dv.getFloat32(o + k * 12 + 8, true)));
      }
      fs.push(fi.n);
    }
  } else {
    const text = new TextDecoder().decode(buf);
    const re = /vertex\s+(\S+)\s+(\S+)\s+(\S+)/g;
    let m: RegExpExecArray | null;
    let k = 0;
    while ((m = re.exec(text))) {
      fi.push(w.add(+m[1], +m[2], +m[3]));
      if (++k % 3 === 0) fs.push(fi.n);
    }
    if (k % 3) notes.push("trailing vertices that do not form a full triangle were ignored");
  }
  return { name: "stl", positions: w.pos.done(), faceStart: fs.done(), faceIndex: fi.done(), format: binary ? "STL (binary)" : "STL (ascii)", notes };
}

// ─────────────────────────────────── PLY ───────────────────────────────────
const PLY_SIZES: Record<string, number> = { char: 1, int8: 1, uchar: 1, uint8: 1, short: 2, int16: 2, ushort: 2, uint16: 2, int: 4, int32: 4, uint: 4, uint32: 4, float: 4, float32: 4, double: 8, float64: 8 };
function plyRead(dv: DataView, o: number, t: string, le: boolean): number {
  switch (t) {
    case "char": case "int8": return dv.getInt8(o);
    case "uchar": case "uint8": return dv.getUint8(o);
    case "short": case "int16": return dv.getInt16(o, le);
    case "ushort": case "uint16": return dv.getUint16(o, le);
    case "int": case "int32": return dv.getInt32(o, le);
    case "uint": case "uint32": return dv.getUint32(o, le);
    case "float": case "float32": return dv.getFloat32(o, le);
    default: return dv.getFloat64(o, le);
  }
}

export function parsePly(buf: ArrayBuffer): MeshModel {
  const bytes = new Uint8Array(buf);
  // header ends at "end_header\n"
  let hdrEnd = -1;
  const probe = new TextDecoder().decode(bytes.subarray(0, Math.min(bytes.length, 65536)));
  const eh = probe.indexOf("end_header");
  if (eh < 0) throw new Error("PLY: no end_header");
  hdrEnd = eh + "end_header".length;
  while (hdrEnd < bytes.length && bytes[hdrEnd] !== 10) hdrEnd++;
  hdrEnd++;
  const header = probe.slice(0, eh).split(/\r?\n/);
  let format = "ascii";
  const elements: { name: string; count: number; props: { name: string; type: string; list?: { count: string; item: string } }[] }[] = [];
  for (const raw of header) {
    const t = raw.trim().split(/\s+/);
    if (t[0] === "format") format = t[1];
    else if (t[0] === "element") elements.push({ name: t[1], count: +t[2], props: [] });
    else if (t[0] === "property" && elements.length) {
      if (t[1] === "list") elements[elements.length - 1].props.push({ name: t[4], type: t[3], list: { count: t[2], item: t[3] } });
      else elements[elements.length - 1].props.push({ name: t[2], type: t[1] });
    }
  }
  const pos = new GrowF64();
  const fi = new GrowU32();
  const fs = new GrowU32();
  fs.push(0);
  const notes: string[] = [];
  if (format === "ascii") {
    const lines = new TextDecoder().decode(bytes.subarray(hdrEnd)).split(/\r?\n/);
    let li = 0;
    for (const el of elements) {
      for (let i = 0; i < el.count; i++) {
        const tok = (lines[li++] ?? "").trim().split(/\s+/);
        if (el.name === "vertex") {
          const ix = el.props.findIndex((p) => p.name === "x");
          pos.push3(+tok[ix], +tok[ix + 1], +tok[ix + 2]);
        } else if (el.name === "face") {
          const n = +tok[0];
          if (n >= 3) { for (let k = 0; k < n; k++) fi.push(+tok[1 + k]); fs.push(fi.n); }
        }
      }
    }
  } else {
    const le = format !== "binary_big_endian";
    const dv = new DataView(buf);
    let o = hdrEnd;
    for (const el of elements) {
      for (let i = 0; i < el.count; i++) {
        const vals: Record<string, number> = {};
        for (const p of el.props) {
          if (p.list) {
            const n = plyRead(dv, o, p.list.count, le);
            o += PLY_SIZES[p.list.count] ?? 1;
            const sz = PLY_SIZES[p.list.item] ?? 4;
            if (el.name === "face" && (p.name === "vertex_indices" || p.name === "vertex_index") && n >= 3) {
              for (let k = 0; k < n; k++) fi.push(plyRead(dv, o + k * sz, p.list.item, le));
              fs.push(fi.n);
            }
            o += n * sz;
          } else {
            const v = plyRead(dv, o, p.type, le);
            o += PLY_SIZES[p.type] ?? 4;
            vals[p.name] = v;
          }
        }
        if (el.name === "vertex") pos.push3(vals.x, vals.y, vals.z);
      }
    }
  }
  return { name: "ply", positions: pos.done(), faceStart: fs.done(), faceIndex: fi.done(), format: `PLY (${format})`, notes };
}

// ────────────────────────────────── glTF / GLB ──────────────────────────────────
const GLTF_COMP: Record<number, { size: number; get: (dv: DataView, o: number) => number }> = {
  5120: { size: 1, get: (d, o) => d.getInt8(o) },
  5121: { size: 1, get: (d, o) => d.getUint8(o) },
  5122: { size: 2, get: (d, o) => d.getInt16(o, true) },
  5123: { size: 2, get: (d, o) => d.getUint16(o, true) },
  5125: { size: 4, get: (d, o) => d.getUint32(o, true) },
  5126: { size: 4, get: (d, o) => d.getFloat32(o, true) },
};
const GLTF_NCOMP: Record<string, number> = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };

function b64ToBytes(s: string): Uint8Array {
  const bin = atob(s);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

type M4 = number[]; // column-major 16
function matMul(a: M4, b: M4): M4 {
  const o = new Array(16).fill(0);
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) { let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + r] * b[c * 4 + k]; o[c * 4 + r] = s; }
  return o;
}
function trsToMat(t: number[], q: number[], s: number[]): M4 {
  const [x, y, z, w] = q;
  const xx = x * x, yy = y * y, zz = z * z, xy = x * y, xz = x * z, yz = y * z, wx = w * x, wy = w * y, wz = w * z;
  return [
    (1 - 2 * (yy + zz)) * s[0], (2 * (xy + wz)) * s[0], (2 * (xz - wy)) * s[0], 0,
    (2 * (xy - wz)) * s[1], (1 - 2 * (xx + zz)) * s[1], (2 * (yz + wx)) * s[1], 0,
    (2 * (xz + wy)) * s[2], (2 * (yz - wx)) * s[2], (1 - 2 * (xx + yy)) * s[2], 0,
    t[0], t[1], t[2], 1,
  ];
}

export function parseGltf(buf: ArrayBuffer, externalBuffers?: Record<string, ArrayBuffer>): MeshModel {
  const notes: string[] = [];
  const u8 = new Uint8Array(buf);
  let json: any;
  let glbBin: Uint8Array | null = null;
  if (u8.length >= 12 && u8[0] === 0x67 && u8[1] === 0x6c && u8[2] === 0x54 && u8[3] === 0x46) {
    const dv = new DataView(buf);
    let o = 12;
    while (o + 8 <= u8.length) {
      const clen = dv.getUint32(o, true), ctype = dv.getUint32(o + 4, true);
      const body = u8.subarray(o + 8, o + 8 + clen);
      if (ctype === 0x4e4f534a) json = JSON.parse(new TextDecoder().decode(body));
      else if (ctype === 0x004e4942) glbBin = body;
      o += 8 + clen + ((4 - (clen % 4)) % 4);
    }
  } else {
    json = JSON.parse(new TextDecoder().decode(u8));
  }
  if (!json) throw new Error("glTF: no JSON chunk");
  const buffers: (Uint8Array | null)[] = (json.buffers ?? []).map((b: any, i: number) => {
    if (b.uri == null) return i === 0 ? glbBin : null;
    if (typeof b.uri === "string" && b.uri.startsWith("data:")) return b64ToBytes(b.uri.slice(b.uri.indexOf(",") + 1));
    const ext = externalBuffers?.[b.uri];
    if (ext) return new Uint8Array(ext);
    notes.push(`external buffer '${b.uri}' not supplied — geometry in it could not be read`);
    return null;
  });
  function readAccessor(idx: number): { data: number[]; n: number; comps: number } | null {
    const a = json.accessors?.[idx];
    if (!a) return null;
    const bv = json.bufferViews?.[a.bufferView];
    const buffer = bv ? buffers[bv.buffer] : null;
    if (!bv || !buffer) return null;
    const comp = GLTF_COMP[a.componentType];
    const nc = GLTF_NCOMP[a.type] ?? 1;
    const stride = bv.byteStride || comp.size * nc;
    const base = (bv.byteOffset ?? 0) + (a.byteOffset ?? 0);
    const dv = new DataView(buffer.buffer, buffer.byteOffset, buffer.byteLength);
    const data: number[] = new Array(a.count * nc);
    for (let i = 0; i < a.count; i++) for (let c = 0; c < nc; c++) data[i * nc + c] = comp.get(dv, base + i * stride + c * comp.size);
    return { data, n: a.count, comps: nc };
  }
  const pos = new GrowF64();
  const fi = new GrowU32();
  const fs = new GrowU32();
  fs.push(0);
  let name = "gltf";
  const lines = new GrowU32();
  const points = new GrowU32();
  const groups: MeshGroup[] = [];
  const emitMesh = (mi: number, world: M4, nodeName: string | undefined) => {
    const mesh = json.meshes?.[mi];
    if (!mesh) return;
    if (mesh.name) name = name === "gltf" ? mesh.name : name;
    let pi = -1;
    for (const prim of mesh.primitives ?? []) {
      pi++;
      const mode = prim.mode ?? 4;
      const p = prim.attributes?.POSITION != null ? readAccessor(prim.attributes.POSITION) : null;
      if (!p) { notes.push("a primitive had unreadable POSITION data"); continue; }
      const base = pos.n / 3;
      for (let i = 0; i < p.n; i++) {
        const x = p.data[i * 3], y = p.data[i * 3 + 1], z = p.data[i * 3 + 2];
        pos.push3(world[0] * x + world[4] * y + world[8] * z + world[12], world[1] * x + world[5] * y + world[9] * z + world[13], world[2] * x + world[6] * y + world[10] * z + world[14]);
      }
      const ix = prim.indices != null ? readAccessor(prim.indices) : null;
      const count = ix ? ix.n : p.n;
      const at = (k: number) => base + (ix ? ix.data[k] : k);
      const faceBefore = fs.n - 1;
      if (mode === 4) { for (let i = 0; i + 2 < count; i += 3) { fi.push(at(i)); fi.push(at(i + 1)); fi.push(at(i + 2)); fs.push(fi.n); } }
      else if (mode === 5) { for (let i = 0; i + 2 < count; i++) { const a = at(i), b = at(i + 1), c = at(i + 2); if (i % 2 === 0) { fi.push(a); fi.push(b); fi.push(c); } else { fi.push(b); fi.push(a); fi.push(c); } fs.push(fi.n); } }
      else if (mode === 6) { for (let i = 1; i + 1 < count; i++) { fi.push(at(0)); fi.push(at(i)); fi.push(at(i + 1)); fs.push(fi.n); } }
      else if (mode === 1) { for (let i = 0; i + 1 < count; i += 2) { lines.push(at(i)); lines.push(at(i + 1)); } }
      else if (mode === 2 || mode === 3) { for (let i = 0; i + 1 < count; i++) { lines.push(at(i)); lines.push(at(i + 1)); } if (mode === 2 && count > 2) { lines.push(at(count - 1)); lines.push(at(0)); } }
      else if (mode === 0) { for (let i = 0; i < count; i++) points.push(at(i)); }
      if (fs.n - 1 > faceBefore) groups.push({ name: `${nodeName ?? mesh.name ?? "mesh"}#${pi}`, faceStart: faceBefore, faceEnd: fs.n - 1 });
    }
  };
  const I: M4 = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
  const walk = (ni: number, parent: M4) => {
    const n = json.nodes?.[ni];
    if (!n) return;
    const local: M4 = n.matrix ?? trsToMat(n.translation ?? [0, 0, 0], n.rotation ?? [0, 0, 0, 1], n.scale ?? [1, 1, 1]);
    const world = matMul(parent, local);
    if (n.mesh != null) emitMesh(n.mesh, world, n.name);
    for (const c of n.children ?? []) walk(c, world);
  };
  const scene = json.scenes?.[json.scene ?? 0];
  if (scene?.nodes?.length) for (const ni of scene.nodes) walk(ni, I);
  else for (let m = 0; m < (json.meshes ?? []).length; m++) emitMesh(m, I, undefined);
  return { name, positions: pos.done(), faceStart: fs.done(), faceIndex: fi.done(), format: glbBin ? "GLB" : "glTF", notes, groups: groups.length ? groups : undefined, lineIndex: lines.n ? lines.done() : undefined, pointIndex: points.n ? points.done() : undefined };
}

// ───────────────────────────── dispatch by file name ─────────────────────────────
export const MESH_EXTENSIONS = ["obj", "stl", "ply", "gltf", "glb"] as const;

export function extOf(name: string): string {
  const i = name.lastIndexOf(".");
  return i < 0 ? "" : name.slice(i + 1).toLowerCase();
}

/** Parse a whole in-memory file. (For huge OBJ use `parseObjStream`.) */
export function parseMeshBuffer(name: string, buf: ArrayBuffer): MeshModel {
  const e = extOf(name);
  let m: MeshModel;
  if (e === "obj") { const bp = new ObjByteParser(); bp.push(new Uint8Array(buf)); m = bp.finish(); }
  else if (e === "stl") m = parseStl(buf);
  else if (e === "ply") m = parsePly(buf);
  else if (e === "gltf" || e === "glb") m = parseGltf(buf);
  else throw new Error(`no mesh reader for '.${e}' (supported: ${MESH_EXTENSIONS.join(" ")})`);
  if (m.name === "obj" || m.name === "stl" || m.name === "ply" || m.name === "gltf") m.name = name.replace(/\.[^.]+$/, "");
  return m;
}

/** Streamed OBJ read of a Blob/File in slices (never one giant string). */
export async function parseObjStream(blob: Blob, sliceBytes = 16 * 1024 * 1024): Promise<MeshModel> {
  const acc = new ObjByteParser();
  for (let o = 0; o < blob.size; o += sliceBytes) acc.push(new Uint8Array(await blob.slice(o, Math.min(blob.size, o + sliceBytes)).arrayBuffer()));
  return acc.finish();
}

export async function parseMeshFile(file: Blob & { name?: string }): Promise<MeshModel> {
  const name = file.name ?? "mesh";
  if (extOf(name) === "obj") {
    const m = await parseObjStream(file);
    m.name = name.replace(/\.[^.]+$/, "");
    return m;
  }
  return parseMeshBuffer(name, await file.arrayBuffer());
}
