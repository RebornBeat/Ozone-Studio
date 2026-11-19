"""Image HUE-ZONE graph: the tile traversal of the image value zones, over colour instead of tone. A 32x32 tile grid; a tile's class is its mean HSV hue sector (red, orange/yellow, green, cyan, blue, magenta —
60-degree sectors) when its mean saturation >= 0.15 and value >= 0.15, else 'neutral' (grey / white) or 'dark'. Same-class neighbouring tiles join (4-connectivity) into Zone nodes (>= 2 tiles kept; under 0.5 % of the picture
= 'detail', PartOf the zone it touches most), AdjacentTo + LeftOf / RightOf / Above / Below between touching zones, and the raw tile class map is kept in `analysis`."""
import os
import numpy as np
from graph_extract import G
import cv2
NAMES = ["red", "yellow", "green", "cyan", "blue", "magenta", "neutral", "dark"]
def extract(path):
    img = cv2.imread(path)
    if img is None: raise ValueError("cannot read image")
    h, w = img.shape[:2]; hsv = cv2.cvtColor(img, cv2.COLOR_BGR2HSV_FULL).astype(float); gx, gy = min(32, w), min(32, h)
    cls = np.zeros((gy, gx), int)
    for ty in range(gy):
        for tx in range(gx):
            t = hsv[ty * h // gy:(ty + 1) * h // gy, tx * w // gx:(tx + 1) * w // gx].reshape(-1, 3)
            hh = np.deg2rad(t[:, 0] * 360 / 256.0); s = t[:, 1].mean() / 255.0; v = t[:, 2].mean() / 255.0
            if v < 0.15: cls[ty, tx] = 7
            elif s < 0.15: cls[ty, tx] = 6
            else:
                ang = (np.degrees(np.arctan2(np.sin(hh).mean(), np.cos(hh).mean())) + 360) % 360
                cls[ty, tx] = int(((ang + 30) % 360) // 60)       # red 330-30, yellow 30-90, green 90-150, cyan 150-210, blue 210-270, magenta 270-330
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
    keep = sorted([i for i in range(len(zones)) if len(zones[i][1]) >= 2], key=lambda i: -len(zones[i][1]))[:64]
    new = {o: n for n, o in enumerate(keep)}; total = gx * gy; major = max(2, int(np.ceil(total * 0.005)))
    g = G(); root = g.node("Image", os.path.basename(path), f"{w}x{h}", width=w, height=h); zn, cen = [], []
    for o in keep:
        c, tiles = zones[o]; ty = [t[0] for t in tiles]; tx = [t[1] for t in tiles]; sc_ = "major" if len(tiles) >= major else "detail"
        n = g.node("HueZone", f"{NAMES[c]} zone", f"{NAMES[c]} zone ({sc_}) covering {len(tiles) / total:.1%} of the picture", hue_class=NAMES[c], scale=sc_, tiles=len(tiles), area_share=len(tiles) / total, bbox=[min(tx) / gx, min(ty) / gy, (max(tx) + 1) / gx, (max(ty) + 1) / gy])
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
    return g.out([f"Image hue zones {os.path.basename(path)}: {len(keep)} zones from a {gx}x{gy} tile traversal."], tile_classes=cls.flatten().tolist(), class_names=NAMES, tile_cols=gx, tile_rows=gy, unlisted_tiles=total - sum(len(zones[o][1]) for o in keep), entry_points=[root])
