/**
 * Client-side port of the image modality's tonal-structure analysis (assets/pipelines/modalities/image/art_study.rs): value zones by tile traversal, notan (Otsu), light side,
 * colour temperature. PURE. The picture is cut into a 32×32 grid of chunks; each tile gets a value class (dark / mid / light, RELATIVE to this picture, from its own 3-class
 * k-means); same-class neighbouring tiles join into zones (4-connectivity); every zone of at least 2 tiles is kept (up to 64) — "major" (>= 0.5%) or "detail" with a parent —
 * and the raw tile class map is kept, so nothing is dropped. Same sampling as the Rust code (nearest-neighbour to <= 512 px) so the two agree on lossless images
 * (checked against the Rust pipeline in ui/tests/viewers/image.test.mjs).
 */
export interface ValueZone { value_class: "dark" | "mid" | "light"; tiles: number; scale: "major" | "detail"; parent: number | null; area_share: number; mean_luminance: number; bbox: [number, number, number, number]; centroid: [number, number]; }
export interface ZoneLink { a: number; b: number; shared_tile_edges: number; a_is: "left_of" | "right_of" | "above" | "below"; }
export interface ImageStudy {
  width: number; height: number;
  key: "high-key" | "mid-key" | "low-key"; mean: number; range: number;
  notanThreshold: number; notanDarkShare: number;
  /** the three k-means centres (ascending) the value classes are measured against */
  centres: [number, number, number];
  zones: ValueZone[]; zoneLinks: ZoneLink[];
  tileGrid: { cols: number; rows: number; classes: Uint8Array; unlistedTiles: number; unlistedShare: number };
  light: { side: "from the left" | "from the right" | "no clear side"; sideStrength: number };
  temperature: { inLights: number; inShadows: number; relationship: string };
}

const lum = (r: number, g: number, b: number) => (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
function otsu(hist: Float64Array): number {
  let total = 0, sumAll = 0; for (let i = 0; i < 256; i++) { total += hist[i]; sumAll += i * hist[i]; }
  let wB = 0, sumB = 0, best = -1, bestT = 128;
  for (let t = 0; t < 256; t++) { wB += hist[t]; if (wB === 0) continue; const wF = total - wB; if (wF === 0) break; sumB += t * hist[t]; const mB = sumB / wB, mF = (sumAll - sumB) / wF; const bt = wB * wF * (mB - mF) * (mB - mF); if (bt > best) { best = bt; bestT = t; } }
  return bestT;
}
const pct = (sorted: Float64Array, p: number) => (sorted.length ? sorted[Math.round((sorted.length - 1) * p)] : 0);

/** @param rgba RGBA bytes (canvas ImageData layout), w × h */
export function studyImage(rgba: Uint8ClampedArray | Uint8Array, ow: number, oh: number): ImageStudy {
  const scale = Math.min(Math.fround(512 / Math.max(ow, oh)), 1);
  const w = Math.max(Math.floor(Math.fround(ow * scale)), 1), h = Math.max(Math.floor(Math.fround(oh * scale)), 1);
  const n = w * h;
  const L = new Float64Array(n), R = new Uint8Array(n), G = new Uint8Array(n), B = new Uint8Array(n);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const sx = Math.min(Math.floor(Math.fround(x / scale)), ow - 1), sy = Math.min(Math.floor(Math.fround(y / scale)), oh - 1);
    const o = (sy * ow + sx) * 4, i = y * w + x;
    R[i] = rgba[o]; G[i] = rgba[o + 1]; B[i] = rgba[o + 2]; L[i] = lum(R[i], G[i], B[i]);
  }
  let mean = 0; const hist = new Float64Array(256);
  for (let i = 0; i < n; i++) { mean += L[i]; hist[Math.min(Math.floor(L[i] * 255), 255)]++; }
  mean /= n;
  const sorted = Float64Array.from(L).sort();
  const thr = otsu(hist);
  let dark = 0; for (let i = 0; i < n; i++) if (Math.floor(L[i] * 255) <= thr) dark++;
  // 3-class k-means
  const c = [0.2, 0.5, 0.8];
  for (let it = 0; it < 12; it++) {
    const s = [0, 0, 0], k = [0, 0, 0];
    for (let i = 0; i < n; i++) { const v = L[i]; let a = 0, bd = Math.abs(v - c[0]); for (let j = 1; j < 3; j++) { const d = Math.abs(v - c[j]); if (d < bd) { bd = d; a = j; } } s[a] += v; k[a]++; }
    for (let j = 0; j < 3; j++) if (k[j] > 0) c[j] = s[j] / k[j];
  }
  // tile traversal
  const gx = Math.max(Math.min(32, w), 1), gy = Math.max(Math.min(32, h), 1);
  const tv = new Float64Array(gx * gy), tn = new Float64Array(gx * gy);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) { const t = Math.floor((y * gy) / h) * gx + Math.floor((x * gx) / w); tv[t] += L[y * w + x]; tn[t]++; }
  const order = [0, 1, 2].sort((a, b) => c[a] - c[b]);
  const rank = (k: number) => order.indexOf(k);
  const cls = new Uint8Array(gx * gy);
  for (let t = 0; t < gx * gy; t++) { const v = tn[t] ? tv[t] / tn[t] : 0; let a = 0, bd = Math.abs(v - c[0]); for (let j = 1; j < 3; j++) { const d = Math.abs(v - c[j]); if (d < bd) { bd = d; a = j; } } cls[t] = rank(a); }
  const zoneOf = new Int32Array(gx * gy).fill(-1);
  const comps: { cl: number; tiles: number[] }[] = [];
  for (let st = 0; st < gx * gy; st++) {
    if (zoneOf[st] !== -1) continue;
    const id = comps.length; const stack = [st]; zoneOf[st] = id; const tiles: number[] = [];
    while (stack.length) {
      const t = stack.pop()!; tiles.push(t); const x = t % gx, y = (t - x) / gx;
      const nb: number[] = []; if (x > 0) nb.push(t - 1); if (x + 1 < gx) nb.push(t + 1); if (y > 0) nb.push(t - gx); if (y + 1 < gy) nb.push(t + gx);
      for (const u of nb) if (zoneOf[u] === -1 && cls[u] === cls[st]) { zoneOf[u] = id; stack.push(u); }
    }
    comps.push({ cl: cls[st], tiles });
  }
  const majorTiles = Math.max(Math.ceil(gx * gy * 0.005), 2);
  const idx = comps.map((_, i) => i).filter((i) => comps[i].tiles.length >= 2).sort((a, b) => comps[b].tiles.length - comps[a].tiles.length); // every zone of >= 2 tiles: no cap (the Rust port caps at 64 and 160 links — truncation, noted for the pipeline)
  const newOf = new Int32Array(comps.length).fill(-1); idx.forEach((o, k) => { newOf[o] = k; });
  const names: ("dark" | "mid" | "light")[] = ["dark", "mid", "light"];
  const total = gx * gy;
  const zones: ValueZone[] = idx.map((o) => {
    const { cl, tiles } = comps[o]; let x0 = gx, y0 = gy, x1 = 0, y1 = 0, sx = 0, sy = 0, sv = 0;
    for (const t of tiles) { const x = t % gx, y = (t - x) / gx; x0 = Math.min(x0, x); y0 = Math.min(y0, y); x1 = Math.max(x1, x + 1); y1 = Math.max(y1, y + 1); sx += x + 0.5; sy += y + 0.5; sv += tn[t] ? tv[t] / tn[t] : 0; }
    const k = tiles.length;
    return { value_class: names[cl], tiles: k, scale: k >= majorTiles ? "major" : "detail", parent: null, area_share: k / total, mean_luminance: sv / k, bbox: [x0 / gx, y0 / gy, x1 / gx, y1 / gy], centroid: [sx / k / gx, sy / k / gy] };
  });
  const shared = new Map<number, number>(); // a * 4096 + b (a < b)
  for (let t = 0; t < gx * gy; t++) {
    const x = t % gx, y = (t - x) / gx;
    for (const u of [x + 1 < gx ? t + 1 : -1, y + 1 < gy ? t + gx : -1]) { if (u < 0) continue; const a = newOf[zoneOf[t]], b = newOf[zoneOf[u]]; if (a >= 0 && b >= 0 && a !== b) { const key = Math.min(a, b) * 4096 + Math.max(a, b); shared.set(key, (shared.get(key) ?? 0) + 1); } }
  }
  for (let i = 0; i < zones.length; i++) {
    if (zones[i].scale !== "detail") continue;
    let best: [number, number, boolean] | null = null;
    for (const [key, cnt] of shared) { const a = Math.floor(key / 4096), b = key % 4096; const o = a === i ? b : b === i ? a : -1; if (o < 0) continue; const major = zones[o].scale === "major"; if (!best || (major ? 1 : 0) > (best[2] ? 1 : 0) || ((major ? 1 : 0) === (best[2] ? 1 : 0) && cnt > best[1])) best = [o, cnt, major]; }
    zones[i].parent = best ? best[0] : null;
  }
  const links: ZoneLink[] = [...shared].map(([key, cnt]) => {
    const a = Math.floor(key / 4096), b = key % 4096; const dx = zones[a].centroid[0] - zones[b].centroid[0], dy = zones[a].centroid[1] - zones[b].centroid[1];
    return { a, b, shared_tile_edges: cnt, a_is: Math.abs(dx) >= Math.abs(dy) ? (dx < 0 ? "left_of" : "right_of") : dy < 0 ? "above" : "below" } as ZoneLink;
  }).sort((p, q) => q.shared_tile_edges - p.shared_tile_edges);
  const listed = zones.reduce((a, z) => a + z.tiles, 0);
  // light side: 16×16 luminance map, row-detrended horizontal slope
  const g = 16, cell = new Float64Array(g * g), cn = new Float64Array(g * g);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) { const q = Math.floor((y * g) / h) * g + Math.floor((x * g) / w); cell[q] += L[y * w + x]; cn[q]++; }
  for (let i = 0; i < g * g; i++) if (cn[i] > 0) cell[i] /= cn[i];
  let sxd = 0, sxx = 0;
  for (let cy = 0; cy < g; cy++) { let rm = 0; for (let cx = 0; cx < g; cx++) rm += cell[cy * g + cx]; rm /= g; for (let cx = 0; cx < g; cx++) { const x = (cx + 0.5) / g * 2 - 1; sxd += x * (cell[cy * g + cx] - rm); sxx += x * x; } }
  const p2 = pct(sorted, 0.02), p98 = pct(sorted, 0.98), range = p98 - p2;
  const ah = sxd / sxx, sideStrength = Math.min(Math.abs(ah) * 2 / Math.max(range, 0.05), 1);
  // temperature (coloured pixels only)
  const lo = pct(sorted, 0.33), hi = pct(sorted, 0.67);
  let all = [0, 0], li = [0, 0], sh = [0, 0];
  for (let i = 0; i < n; i++) { const mx = Math.max(R[i], G[i], B[i]), mn = Math.min(R[i], G[i], B[i]); const sat = mx === 0 ? 0 : (mx - mn) / mx; if (sat < 0.15) continue; const t = R[i] - B[i]; all[0] += t; all[1]++; if (L[i] >= hi) { li[0] += t; li[1]++; } if (L[i] <= lo) { sh[0] += t; sh[1]++; } }
  const av = (a: number[]) => (a[1] ? a[0] / a[1] / 255 : 0);
  const inL = av(li), inS = av(sh);
  return {
    width: ow, height: oh, key: mean > 0.62 ? "high-key" : mean < 0.38 ? "low-key" : "mid-key", mean, range, notanThreshold: thr / 255, notanDarkShare: dark / n, centres: [...c].sort((a, b) => a - b) as [number, number, number],
    zones, zoneLinks: links,
    tileGrid: { cols: gx, rows: gy, classes: cls, unlistedTiles: total - listed, unlistedShare: (total - listed) / total },
    light: { side: sideStrength < 0.1 ? "no clear side" : ah > 0 ? "from the right" : "from the left", sideStrength },
    temperature: { inLights: inL, inShadows: inS, relationship: all[1] / n < 0.05 ? "neutral (little colour)" : inL - inS > 0.05 ? "warm light / cool shadow" : inS - inL > 0.05 ? "cool light / warm shadow" : "uniform" },
  };
}
