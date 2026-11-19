/**
 * Native BEND REGIONS for flexible and rigid-flex boards (operator 2026-11-18: our engine is not limited by what KiCad models — KiCad has no bend-area model, so a bend is OUR
 * annotation on the board, independent of the source format). A bend is a straight band across the board: it starts at `pos` along `axis` ("x" = a line parallel to Y at x = pos,
 * "y" = parallel to X at y = pos), is `width` mm wide in the flat design, and folds by `angleDeg` with the neutral surface keeping its length (radius r = width / angle). Beyond the
 * band the board continues straight along the folded tangent. Several bends compose in order of position. PURE.
 */
export interface BendRegion { id: string; axis: "x" | "y"; pos: number; width: number; angleDeg: number; }
export type V3 = [number, number, number];

/** fold a flat point through all bends (sorted by position; a later bend sees the already-folded surface only through its own flat coordinate, i.e. bends are independent bands) */
export function bendPoint(x: number, y: number, bends: BendRegion[], amount = 1): V3 {
  // Each band acts on the flat coordinate across ITS axis; bands on the same axis stack: the offset a later band sees is the folded offset of the earlier ones.
  const xs = bends.filter((b) => b.axis === "x").sort((a, b) => a.pos - b.pos);
  const ys = bends.filter((b) => b.axis === "y").sort((a, b) => a.pos - b.pos);
  const foldAxis = (list: BendRegion[], idx: 0 | 1): [number, number] => {
    // returns [coordinate along the folded path, z] for the flat coordinate p[idx], composing the bands in order
    let c = idx === 0 ? x : y;
    let px = 0, pz = 0, ang = 0; // position of the end of the last processed band and the current tangent angle
    let cursor = -Infinity;
    let have = false;
    for (const b of list) {
      const th = (b.angleDeg * Math.PI) / 180 * amount;
      if (c <= b.pos) break;
      if (!have) { px = b.pos; pz = 0; ang = 0; have = true; cursor = b.pos; }
      else { // flat run between the previous band's end and this band's start
        const run = b.pos - cursor; px += run * Math.cos(ang); pz += run * Math.sin(ang); cursor = b.pos;
      }
      const s = c - b.pos;
      if (th === 0) { px += Math.min(s, b.width) * Math.cos(ang); pz += Math.min(s, b.width) * Math.sin(ang); cursor = b.pos + Math.min(s, b.width); if (s <= b.width) return [px, pz]; px += 0; continue; }
      const r = b.width / th;
      const sIn = Math.min(s, b.width);
      const phi = sIn / r;
      // circular arc starting at (px, pz) with tangent angle `ang`, turning CCW by phi
      const nx = px + r * (Math.sin(ang + phi) - Math.sin(ang)), nz = pz - r * (Math.cos(ang + phi) - Math.cos(ang));
      if (s <= b.width) return [nx, nz];
      px = nx; pz = nz; ang += th; cursor = b.pos + b.width;
    }
    if (!have) return [c, 0];
    const run = c - cursor;
    return [px + run * Math.cos(ang), pz + run * Math.sin(ang)];
  };
  const [fx, fzx] = foldAxis(xs, 0);
  const [fy, fzy] = foldAxis(ys, 1);
  return [fx, fy, fzx + fzy];
}
