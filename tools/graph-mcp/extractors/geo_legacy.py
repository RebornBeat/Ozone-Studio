# LEGACY — FOR COMPARISON ONLY UNTIL THE NATIVE CONVERGENCE IS BUILT, RUN AND COMPARED (operator 2026-11-26). The pre-convergence Python
# extractor; geo.py now records the native geospatial structural graph. Known fault kept for the comparison (not built on): polygon HOLES are
# ignored (outer ring only), so a point in a hole is Within. Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""Geospatial graph: GeoJSON -> Feature nodes (geometry type, properties) with Within (point/line vertex inside a polygon), Intersects (line/polygon vertex inside another polygon) and NearTo
(each feature to its nearest other feature, distance in km — parameter-free); GPX -> Track > Segment chunks (50 points) with Precedes, distance and elevation gain per segment, Waypoints LocatedAt."""
import json, math, os, re, xml.etree.ElementTree as ET
from graph_extract import G
R = 6371.0088
def hav(a, b):
    p1, p2 = math.radians(a[1]), math.radians(b[1]); dl = math.radians(b[0] - a[0]); dp = p2 - p1
    h = math.sin(dp / 2) ** 2 + math.cos(p1) * math.cos(p2) * math.sin(dl / 2) ** 2
    return 2 * R * math.asin(min(1, math.sqrt(h)))
def pip(pt, ring):
    x, y = pt; ins = False; n = len(ring)
    for i in range(n):
        x1, y1 = ring[i][:2]; x2, y2 = ring[(i + 1) % n][:2]
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1: ins = not ins
    return ins
def coords(geom):
    t, c = geom["type"], geom.get("coordinates")
    if t == "Point": return "point", [c], None
    if t == "MultiPoint": return "point", c, None
    if t == "LineString": return "line", c, None
    if t == "MultiLineString": return "line", [p for l in c for p in l], None
    if t == "Polygon": return "polygon", c[0], [c[0]]
    if t == "MultiPolygon": return "polygon", [p for poly in c for p in poly[0]], [poly[0] for poly in c]
    return "other", [], None
def extract(path):
    if path.lower().endswith(".gpx"): return gpx(path)
    d = json.load(open(path)); feats = d["features"] if d.get("type") == "FeatureCollection" else [d] if d.get("type") == "Feature" else [{"type": "Feature", "geometry": d, "properties": {}}]
    # 2026-11-26: every feature (the 3000-feature cap removed)
    g = G(); root = g.node("GeoSet", os.path.basename(path), f"{len(feats)} features")
    info = []
    for i, f in enumerate(feats):
        kind, pts, rings = coords(f["geometry"]); props = {k: v for k, v in (f.get("properties") or {}).items() if isinstance(v, (str, int, float, bool))}
        nm = str(props.get("name") or props.get("NAME") or props.get("id") or f"feature {i + 1}")
        n = g.node("Feature", nm, f"{f['geometry']['type']} {nm}", geometry=f["geometry"]["type"], vertices=len(pts), **{f"p_{k}": v for k, v in list(props.items())[:12]})
        g.edge(root, n, "Contains")
        cen = [sum(p[0] for p in pts) / len(pts), sum(p[1] for p in pts) / len(pts)] if pts else None
        info.append((n, kind, pts, rings, cen))
    # bounding boxes for a cheap prefilter (the first version tested every point against every polygon: 54 s for 177 countries)
    bb = []
    for (n_, k_, p_, r_, c_) in info:
        xs = [q[0] for q in p_] or [0]; ys = [q[1] for q in p_] or [0]; bb.append((min(xs), min(ys), max(xs), max(ys)))
    # shared border vertices: two polygons that share >= 2 identical vertices BORDER each other (country borders in Natural Earth share their vertices)
    vtx = {}
    for i, (n_, k_, p_, r_, c_) in enumerate(info):
        if k_ == "polygon":
            for q in p_: vtx.setdefault((round(q[0], 6), round(q[1], 6)), set()).add(i)
    shared = {}
    for s_ in vtx.values():
        if 1 < len(s_) <= 8:
            l = sorted(s_)
            for x in range(len(l)):
                for y in range(x + 1, len(l)): shared[(l[x], l[y])] = shared.get((l[x], l[y]), 0) + 1
    for (i, j), cnt in shared.items():
        if cnt >= 2: g.edge(info[i][0], info[j][0], "Borders", shared_vertices=cnt)
    for a, (na, ka, pa, ra, ca) in enumerate(info):
        for b, (nb, kb, pb, rb, cb) in enumerate(info):
            if a == b or not rb or not pa: continue
            if (bb[a][0] > bb[b][2] or bb[a][2] < bb[b][0] or bb[a][1] > bb[b][3] or bb[a][3] < bb[b][1]): continue
            if ka == "polygon": continue            # polygon-polygon contact is Borders (above); containment of a polygon inside a polygon is not computed
            inside = [any(pip(p, r) for r in rb) for p in pa]   # 2026-11-26: every vertex tested (the 200-point sample could call a line Within when its unsampled tail leaves)
            if all(inside): g.edge(na, nb, "Within")
            elif any(inside) and ka == "line": g.edge(na, nb, "Intersects")
    for a, (na, _, _, _, ca) in enumerate(info):
        best = None
        for b, (nb, _, _, _, cb) in enumerate(info):
            if a != b and ca and cb:
                dd = hav(ca, cb)
                if best is None or dd < best[0]: best = (dd, nb)
        if best: g.edge(na, best[1], "NearTo", distance_km=round(best[0], 3))
    return g.out([f"GeoJSON {os.path.basename(path)}: {len(feats)} features with containment / intersection / nearest-neighbour relationships."], entry_points=[root])
def gpx(path):
    root = ET.parse(path).getroot(); ns = {"g": root.tag.split("}")[0][1:]} if "}" in root.tag else {}
    q = lambda e, t: e.findall(f".//g:{t}", ns) if ns else e.findall(f".//{t}")
    pts = []
    for p in q(root, "trkpt"):
        ev = p.find("g:ele", ns) if ns else p.find("ele"); pts.append((float(p.get("lon")), float(p.get("lat")), float(ev.text) if ev is not None and ev.text else 0.0))
    g = G(); tr = g.node("Track", os.path.basename(path), f"{len(pts)} track points", points=len(pts))
    prev = None
    for i in range(0, len(pts), 50):
        seg = pts[i:i + 50 + 1]; dist = sum(hav(a, b) for a, b in zip(seg, seg[1:])); gain = sum(max(0, b[2] - a[2]) for a, b in zip(seg, seg[1:]))
        s = g.node("Segment", f"points {i + 1}-{i + len(seg)}", f"{dist:.2f} km, +{gain:.0f} m", distance_km=round(dist, 3), elevation_gain_m=round(gain, 1), start_lon=seg[0][0], start_lat=seg[0][1])
        g.edge(tr, s, "Contains")
        if prev: g.edge(prev, s, "Precedes")
        prev = s
    for w in q(root, "wpt"):
        nm = w.find("g:name", ns) if ns else w.find("name"); n = g.node("Waypoint", nm.text if nm is not None else "waypoint", "waypoint", lon=float(w.get("lon")), lat=float(w.get("lat"))); g.edge(tr, n, "LocatedAt")
    return g.out([f"GPX {os.path.basename(path)}: {len(pts)} points in {len(g.nodes)} nodes."], entry_points=[tr])
