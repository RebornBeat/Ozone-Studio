/**
 * Mesh topology analysis for the viewer's OVERLAYS — computed from the RAW geometry in the browser, so the viewer works offline and for files that have never been
 * studied. It mirrors the measurements of the 3D pipeline's StudyMesh (assets/pipelines/modalities/3D/mesh_study.rs + readers.rs `metrics`) and is cross-checked
 * against that pipeline's own output on the same files (ui/tests/viewers/mesh.test.ts). Definitions are the same:
 *   boundary edge     = undirected edge used by exactly ONE face
 *   non-manifold edge = undirected edge used by MORE than two faces
 *   closed            = every undirected edge used by exactly two faces
 *   oriented          = closed, and every edge is traversed once in each direction (consistent winding)
 *   pole              = an INTERIOR vertex (no boundary / non-manifold edge) whose valence differs from the regular one (4 for quad-dominant, 6 for triangle-dominant meshes)
 * Scale: the edge pass sorts a Float64Array of encoded half-edges (no per-edge objects). Nothing is sampled or truncated: symmetry tests every referenced vertex.
 * PURE: no DOM / React / three — usable in a worker and under plain Node.
 */
import type { MeshModel } from "./meshModel";

export interface MeshReport {
  /** every `v` in the file (raw) */
  vertexCount: number;
  /** vertices that no face uses (stray points kept in the raw data, ignored by every measurement below) */
  unreferencedVertices: number;
  faceCount: number;
  triFaces: number;
  quadFaces: number;
  ngonFaces: number;
  /** indices of polygons with more than 4 corners */
  ngonList: Uint32Array;
  degenerateFaces: number;
  degenerateList: Uint32Array;
  /** pairs of vertex indices (a0,b0,a1,b1,…) */
  boundaryEdges: Uint32Array;
  nonManifoldEdges: Uint32Array;
  edgeCount: number;
  closed: boolean;
  oriented: boolean;
  regularValence: number;
  /** [valence, vertex count] for interior vertices, ascending */
  valenceHistogram: [number, number][];
  poleVertices: Uint32Array;
  /** valence of each pole vertex, aligned with `poleVertices` (lets a viewer colour poles by how irregular they are) */
  poleValence: Uint16Array;
  poleShare: number;
  edgeLengthMean: number;
  edgeLengthCV: number;
  bboxMin: [number, number, number];
  bboxMax: [number, number, number];
  dimensions: [number, number, number];
  longestAxis: "x" | "y" | "z";
  /** share of vertices with a mirror partner across the bounding-box centre plane, per axis (EXACT over every referenced vertex — no sampling) */
  symmetry: [number, number, number];
  /** number of vertices tested for symmetry (= referenced vertices) */
  symmetrySampled: number;
  /** signed volume (only when closed AND oriented), else null */
  volume: number | null;
  surfaceArea: number;
}

/** open-addressing set of non-negative integers below 2^53 (typed arrays; ~5x faster than a JS Set for the millions of symmetry lookups) */
class NumSet {
  private keys: Float64Array;
  private used: Uint8Array;
  private mask: number;
  constructor(expected: number) {
    let size = 1024;
    while (size < expected * 2) size *= 2;
    this.keys = new Float64Array(size);
    this.used = new Uint8Array(size);
    this.mask = size - 1;
  }
  private slot(k: number): number {
    const lo = k % 4294967296, hi = (k - lo) / 4294967296;
    let h = Math.imul(lo | 0, 0x9e3779b1) ^ Math.imul((hi | 0) + 0x7f4a7c15, 0x85ebca6b);
    h ^= h >>> 15; h = Math.imul(h, 0x2c1b3c6d); h ^= h >>> 12;
    return h & this.mask;
  }
  add(k: number) {
    let h = this.slot(k);
    while (this.used[h]) { if (this.keys[h] === k) return; h = (h + 1) & this.mask; }
    this.used[h] = 1; this.keys[h] = k;
  }
  has(k: number): boolean {
    let h = this.slot(k);
    while (this.used[h]) { if (this.keys[h] === k) return true; h = (h + 1) & this.mask; }
    return false;
  }
}

function faceArea2(m: MeshModel, f: number): number {
  // twice the fan area vector length
  const s = m.faceStart[f], e = m.faceStart[f + 1];
  const P = m.positions;
  const i0 = m.faceIndex[s] * 3;
  let ax = 0, ay = 0, az = 0;
  for (let k = s + 1; k + 1 < e; k++) {
    const i1 = m.faceIndex[k] * 3, i2 = m.faceIndex[k + 1] * 3;
    const ux = P[i1] - P[i0], uy = P[i1 + 1] - P[i0 + 1], uz = P[i1 + 2] - P[i0 + 2];
    const vx = P[i2] - P[i0], vy = P[i2 + 1] - P[i0 + 1], vz = P[i2 + 2] - P[i0 + 2];
    ax += uy * vz - uz * vy; ay += uz * vx - ux * vz; az += ux * vy - uy * vx;
  }
  return Math.hypot(ax, ay, az);
}

export function analyzeMesh(m: MeshModel): MeshReport {
  const nv = m.positions.length / 3;
  const nf = m.faceStart.length - 1;
  const P = m.positions;
  const used = new Uint8Array(nv);
  for (let k = 0; k < m.faceIndex.length; k++) used[m.faceIndex[k]] = 1;
  let usedCount = 0;
  for (let v = 0; v < nv; v++) usedCount += used[v];
  let tri = 0, quad = 0, ngon = 0;
  const ngonList: number[] = [];
  const degenerateList: number[] = [];
  let totalHalf = 0;
  let surface = 0;
  for (let f = 0; f < nf; f++) {
    const c = m.faceStart[f + 1] - m.faceStart[f];
    totalHalf += c;
    if (c === 3) tri++; else if (c === 4) quad++; else { ngon++; ngonList.push(f); }
    const a2 = faceArea2(m, f);
    surface += a2 / 2;
    if (a2 < 1e-12) degenerateList.push(f);
  }

  // half-edges encoded as key*2+dir, key = min*nv + max  (nv < 2^25 keeps this exact in float64)
  const enc = new Float64Array(totalHalf);
  let h = 0;
  for (let f = 0; f < nf; f++) {
    const s = m.faceStart[f], e = m.faceStart[f + 1];
    for (let k = s; k < e; k++) {
      const a = m.faceIndex[k], b = m.faceIndex[k + 1 < e ? k + 1 : s];
      const lo = a < b ? a : b, hi = a < b ? b : a;
      enc[h++] = (lo * nv + hi) * 2 + (a < b ? 0 : 1);
    }
  }
  enc.sort();
  const boundary: number[] = [];
  const nonManifold: number[] = [];
  const interiorBad = new Uint8Array(nv); // vertex touched by a boundary / non-manifold edge
  const valence = new Uint32Array(nv);
  let edgeCount = 0;
  let closed = nf > 0;
  let oriented = nf > 0;
  let lenSum = 0, lenSq = 0;
  for (let i = 0; i < enc.length; ) {
    const key = Math.floor(enc[i] / 2);
    let j = i, d0 = 0, d1 = 0;
    while (j < enc.length && Math.floor(enc[j] / 2) === key) { if (enc[j] % 2 === 0) d0++; else d1++; j++; }
    const cnt = j - i;
    const lo = Math.floor(key / nv), hi = key - lo * nv;
    edgeCount++;
    valence[lo]++; valence[hi]++;
    const dx = P[lo * 3] - P[hi * 3], dy = P[lo * 3 + 1] - P[hi * 3 + 1], dz = P[lo * 3 + 2] - P[hi * 3 + 2];
    const L = Math.hypot(dx, dy, dz);
    lenSum += L; lenSq += L * L;
    if (cnt === 1) { boundary.push(lo, hi); interiorBad[lo] = 1; interiorBad[hi] = 1; closed = false; oriented = false; }
    else if (cnt > 2) { nonManifold.push(lo, hi); interiorBad[lo] = 1; interiorBad[hi] = 1; closed = false; oriented = false; }
    else if (!(d0 === 1 && d1 === 1)) oriented = false;
    i = j;
  }
  const mean = edgeCount ? lenSum / edgeCount : 0;
  const cv = mean > 0 ? Math.sqrt(Math.max(0, lenSq / edgeCount - mean * mean)) / mean : 0;

  const regular = tri > quad + ngon ? 6 : 4;
  const hist = new Map<number, number>();
  const poles: number[] = [];
  const poleVal: number[] = [];
  let interior = 0;
  for (let v = 0; v < nv; v++) {
    if (valence[v] === 0 || interiorBad[v]) continue;
    interior++;
    hist.set(valence[v], (hist.get(valence[v]) ?? 0) + 1);
    if (valence[v] !== regular) { poles.push(v); poleVal.push(valence[v]); }
  }

  // bounding box + proportions
  const mn: [number, number, number] = [Infinity, Infinity, Infinity];
  const mx: [number, number, number] = [-Infinity, -Infinity, -Infinity];
  for (let v = 0; v < nv; v++) { if (!used[v]) continue; for (let a = 0; a < 3; a++) { const x = P[v * 3 + a]; if (x < mn[a]) mn[a] = x; if (x > mx[a]) mx[a] = x; } }
  if (!usedCount) { mn.fill(0); mx.fill(0); }
  const dims: [number, number, number] = [mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]];
  const diag = Math.hypot(dims[0], dims[1], dims[2]) || 1e-12;

  // symmetry (sampled)
  const sym: [number, number, number] = [0, 0, 0];
  const tol = diag * 1e-3;
  const cell = (x: number, y: number, z: number) => ((Math.round(x / tol) + 4000) * 16_000_000) + ((Math.round(y / tol) + 4000) * 8000) + (Math.round(z / tol) + 4000);
  const cells = new NumSet(usedCount);
  for (let v = 0; v < nv; v++) if (used[v]) cells.add(cell(P[v * 3], P[v * 3 + 1], P[v * 3 + 2]));
  const step = 1; // exact: every referenced vertex is tested (an earlier version sampled 20 000 — dropped data, removed)
  let sampled = 0;
  for (let a = 0; a < 3; a++) {
    const centre = (mn[a] + mx[a]) / 2;
    let hit = 0; sampled = 0;
    for (let v = 0, seen = 0; v < nv; v++) {
      if (!used[v]) continue;
      if (seen++ % step) continue;
      sampled++;
      const p = [P[v * 3], P[v * 3 + 1], P[v * 3 + 2]];
      p[a] = 2 * centre - p[a];
      const cx = Math.round(p[0] / tol), cy = Math.round(p[1] / tol), cz = Math.round(p[2] / tol);
      let found = cells.has((cx + 4000) * 16_000_000 + (cy + 4000) * 8000 + (cz + 4000)); // the same cell first: most partners are there
      for (let dx = -1; dx <= 1 && !found; dx++) for (let dy = -1; dy <= 1 && !found; dy++) for (let dz = -1; dz <= 1 && !found; dz++) {
        if (cells.has((cx + dx + 4000) * 16_000_000 + (cy + dy + 4000) * 8000 + (cz + dz + 4000))) found = true;
      }
      if (found) hit++;
    }
    sym[a] = sampled ? hit / sampled : 0;
  }
  void cell;

  // signed volume for closed + oriented
  let volume: number | null = null;
  if (closed && oriented) {
    let vol = 0;
    for (let f = 0; f < nf; f++) {
      const s = m.faceStart[f], e = m.faceStart[f + 1];
      const i0 = m.faceIndex[s] * 3;
      for (let k = s + 1; k + 1 < e; k++) {
        const i1 = m.faceIndex[k] * 3, i2 = m.faceIndex[k + 1] * 3;
        vol += (P[i0] * (P[i1 + 1] * P[i2 + 2] - P[i1 + 2] * P[i2 + 1]) - P[i0 + 1] * (P[i1] * P[i2 + 2] - P[i1 + 2] * P[i2]) + P[i0 + 2] * (P[i1] * P[i2 + 1] - P[i1 + 1] * P[i2])) / 6;
      }
    }
    volume = Math.abs(vol);
  }

  const longest = dims[0] >= dims[1] && dims[0] >= dims[2] ? "x" : dims[1] >= dims[2] ? "y" : "z";
  return {
    vertexCount: nv, unreferencedVertices: nv - usedCount, faceCount: nf, triFaces: tri, quadFaces: quad, ngonFaces: ngon,
    ngonList: Uint32Array.from(ngonList), degenerateFaces: degenerateList.length, degenerateList: Uint32Array.from(degenerateList),
    boundaryEdges: Uint32Array.from(boundary), nonManifoldEdges: Uint32Array.from(nonManifold),
    edgeCount, closed, oriented, regularValence: regular,
    valenceHistogram: [...hist.entries()].sort((a, b) => a[0] - b[0]),
    poleVertices: Uint32Array.from(poles), poleValence: Uint16Array.from(poleVal), poleShare: interior ? poles.length / interior : 0,
    edgeLengthMean: mean, edgeLengthCV: cv,
    bboxMin: mn, bboxMax: mx, dimensions: dims, longestAxis: longest,
    symmetry: sym, symmetrySampled: sampled,
    volume, surfaceArea: surface,
  };
}

/** Fan-triangulate polygons into a flat index list for drawing (the model itself keeps its polygons). */
export function triangulate(m: MeshModel): Uint32Array {
  const nf = m.faceStart.length - 1;
  let tris = 0;
  for (let f = 0; f < nf; f++) tris += Math.max(0, m.faceStart[f + 1] - m.faceStart[f] - 2);
  const out = new Uint32Array(tris * 3);
  let o = 0;
  for (let f = 0; f < nf; f++) {
    const s = m.faceStart[f], e = m.faceStart[f + 1];
    for (let k = s + 1; k + 1 < e; k++) { out[o++] = m.faceIndex[s]; out[o++] = m.faceIndex[k]; out[o++] = m.faceIndex[k + 1]; }
  }
  return out;
}
