# LEGACY — FOR COMPARISON ONLY UNTIL THE NATIVE CONVERGENCE IS BUILT, RUN AND COMPARED (operator 2026-11-27). The pre-convergence numpy
# extractor; grid.py now maps the native thermal engine's ComputeTileZones (real.rs, a faithful port — which also keeps the single-tile zones
# this file only counted). Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""Grid graph (thermal / depth / any 2-D numeric field): the same tile traversal as the image value zones — a 32x32 tile grid, tile value = mean, class = tercile of the tile means (low / mid /
high, RELATIVE to this field), same-class neighbouring tiles joined (4-connectivity) into Zone nodes (every zone of >= 2 tiles kept; zones under 0.5 % are 'detail' and PartOf the zone they touch
most), AdjacentTo + LeftOf/RightOf/Above/Below between touching zones, plus the raw tile class map in `analysis` (nothing dropped)."""
import os
import numpy as np
from graph_extract import G
def extract(path):
    if path.endswith(".mat"):
        import sys as _s; _s.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "shared")); from native_mat import loadmat   # native (scipy removed 2026-11-25)      # MATLAB arrays (e.g. the real Indian Pines hyperspectral cube): the first non-metadata array; 3-D cubes are averaged over the last axis
        d = loadmat(path); k = [k for k in d if not k.startswith("__")][0]; a = np.asarray(d[k], float)
    else:
        a = np.load(path) if path.endswith(".npy") else np.genfromtxt(path, delimiter=",")
    a = np.asarray(a, float)
    if a.ndim == 3: a = a.mean(axis=2)
    if a.ndim != 2: raise ValueError("expected a 2-D array (or HxWxC averaged over C)")
    h, w = a.shape; gx, gy = min(32, w), min(32, h)
    tv = np.zeros((gy, gx)); tn = np.zeros((gy, gx))
    ys = (np.arange(h) * gy // h)[:, None]; xs = (np.arange(w) * gx // w)[None, :]
    np.add.at(tv, (np.broadcast_to(ys, (h, w)), np.broadcast_to(xs, (h, w))), a); np.add.at(tn, (np.broadcast_to(ys, (h, w)), np.broadcast_to(xs, (h, w))), 1)
    tm = tv / np.maximum(tn, 1)
    q1, q2 = np.quantile(tm, [1 / 3, 2 / 3]); cls = (tm > q1).astype(int) + (tm > q2).astype(int)
    comp = -np.ones((gy, gx), int); zones = []
    for y0 in range(gy):
        for x0 in range(gx):
            if comp[y0, x0] != -1: continue
            zid = len(zones); comp[y0, x0] = zid; st = [(y0, x0)]; tiles = []
            while st:
                y, x = st.pop(); tiles.append((y, x))
                for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    yy, xx = y + dy, x + dx
                    if 0 <= yy < gy and 0 <= xx < gx and comp[yy, xx] == -1 and cls[yy, xx] == cls[y0, x0]: comp[yy, xx] = zid; st.append((yy, xx))
            zones.append((int(cls[y0, x0]), tiles))
    keep = sorted([i for i in range(len(zones)) if len(zones[i][1]) >= 2], key=lambda i: -len(zones[i][1]))   # 2026-11-26: every zone of >= 2 tiles (the 64-zone cap removed)
    new = {o: n for n, o in enumerate(keep)}; total = gx * gy; major = max(2, int(np.ceil(total * 0.005)))
    g = G(); root = g.node("Field", os.path.basename(path), f"{h}x{w} field, min {a.min():.4g}, max {a.max():.4g}", height=h, width=w, min=float(a.min()), max=float(a.max()), mean=float(a.mean()))
    names = ["low", "mid", "high"]; zn, cen = [], []
    for o in keep:
        c, tiles = zones[o]; ty = [t[0] for t in tiles]; tx = [t[1] for t in tiles]
        v = float(np.mean([tm[t] for t in tiles])); sc = "major" if len(tiles) >= major else "detail"
        n = g.node("Zone", f"{names[c]} zone", f"{names[c]} zone ({sc}) covering {len(tiles) / total:.1%} of the field, mean value {v:.4g}", value_class=names[c], scale=sc, tiles=len(tiles), area_share=len(tiles) / total, mean_value=v,
                   bbox=[min(tx) / gx, min(ty) / gy, (max(tx) + 1) / gx, (max(ty) + 1) / gy])
        g.edge(root, n, "Contains"); zn.append(n); cen.append((np.mean(tx) / gx, np.mean(ty) / gy))
    shared = {}
    for y in range(gy):
        for x in range(gx):
            for dy, dx in ((0, 1), (1, 0)):
                yy, xx = y + dy, x + dx
                if yy < gy and xx < gx:
                    a_, b_ = new.get(int(comp[y, x])), new.get(int(comp[yy, xx]))
                    if a_ is not None and b_ is not None and a_ != b_: k = (min(a_, b_), max(a_, b_)); shared[k] = shared.get(k, 0) + 1
    for (i, j), n in shared.items():
        g.edge(zn[i], zn[j], "AdjacentTo", shared_tile_edges=n); dx, dy = cen[i][0] - cen[j][0], cen[i][1] - cen[j][1]
        g.edge(zn[i], zn[j], ("LeftOf" if dx < 0 else "RightOf") if abs(dx) >= abs(dy) else ("Above" if dy < 0 else "Below"))
    for i, o in enumerate(keep):
        if len(zones[o][1]) < major:
            best = max(((n, 1 if len(zones[keep[j]][1]) >= major else 0, j) for (a_, b_), n in shared.items() for j in ((b_,) if a_ == i else (a_,) if b_ == i else ())), key=lambda t: (t[1], t[0]), default=None)
            if best: g.edge(zn[i], zn[best[2]], "PartOf")
    listed = sum(len(zones[o][1]) for o in keep)
    return g.out([f"Field {os.path.basename(path)}: {len(keep)} value zones from a {gx}x{gy} tile traversal."], tile_classes=cls.flatten().tolist(), tile_cols=gx, tile_rows=gy, unlisted_tiles=total - listed, entry_points=[root])
