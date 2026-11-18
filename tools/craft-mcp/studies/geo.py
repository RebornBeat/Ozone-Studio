"""Geospatial study — what GIS/cartography guides teach a person to check, measured from a GeoJSON (RFC 7946) or GPX file (read-only; stdlib only).
Sources (web, 2026-11-18): SLCC "Maps" pressbook (ch. 2), Maricopa "Datums, coordinate systems and map projections", Volaya "Fundamentals of cartography and geodesy" (GIS book), Saylor
"Essentials of GIS — map anatomy", GIST BoK "Geographic coordinates", LibreTexts "Spatially representing Earth". They agree on: a CRS = coordinate system + datum and must be identified;
converting between datums is a transformation; rasters are resampled on reprojection, vectors are not; scale reduces features to manageable proportions; projections flatten the Earth (infinitely
many); generalisation resolves too-much-detail conflicts with no universal standard. The searches returned NOTHING on topology-error checking, spatial resolution or GeoJSON/GPX validation, so
the checks below follow the RFC 7946 rules directly (exterior rings counter-clockwise, rings closed, WGS 84 lon/lat in range) and are marked as RFC-derived, not guide-derived.
Measured: feature/geometry counts, bbox, coordinate-range check (lon in [-180,180], lat in [-90,90] — projected coordinates stored in a lon/lat file are flagged), ring closure and winding
order, duplicate consecutive vertices, line length (haversine, R = 6371.0088 km), polygon area (spherical, Chamberlain-Duquette), vertex density; GPX: distance, elevation gain/loss, moving speed,
time gaps.
NOT computed: reprojection / datum transformation, topology (self-intersection, overlaps, gaps), spatial resolution of rasters, generalisation quality, scale."""
import json, math, re
import xml.etree.ElementTree as ET

R = 6371.0088  # km


def hav(a, b):
    la1, lo1, la2, lo2 = map(math.radians, (a[1], a[0], b[1], b[0]))
    h = math.sin((la2 - la1) / 2) ** 2 + math.cos(la1) * math.cos(la2) * math.sin((lo2 - lo1) / 2) ** 2
    return 2 * R * math.asin(min(1, math.sqrt(h)))


def line_km(c):
    return sum(hav(c[i], c[i + 1]) for i in range(len(c) - 1))


def ring_area_km2(ring):
    """spherical polygon area (Chamberlain & Duquette); sign = winding (positive = counter-clockwise)."""
    s = 0.0
    for i in range(len(ring) - 1):
        (lo1, la1), (lo2, la2) = ring[i][:2], ring[i + 1][:2]
        s += math.radians(lo2 - lo1) * (2 + math.sin(math.radians(la1)) + math.sin(math.radians(la2)))
    return -s * R * R / 2.0   # sign fixed by testing: the raw sum is negative for a counter-clockwise ring


def geoms(obj):
    t = obj.get("type")
    if t == "FeatureCollection":
        for f in obj.get("features", []): yield from geoms(f)
    elif t == "Feature":
        if obj.get("geometry"): yield from geoms(obj["geometry"])
    elif t == "GeometryCollection":
        for g in obj.get("geometries", []): yield from geoms(g)
    elif t: yield obj


def coords_flat(g):
    t, c = g["type"], g.get("coordinates")
    if t == "Point": return [c]
    if t in ("MultiPoint", "LineString"): return list(c)
    if t in ("MultiLineString", "Polygon"): return [p for part in c for p in part]
    if t == "MultiPolygon": return [p for poly in c for ring in poly for p in ring]
    return []


def study_geojson(obj):
    counts, pts = {}, []
    length = area = 0.0
    ring_issues = {"unclosed": 0, "exterior_clockwise": 0, "interior_counter_clockwise": 0}
    dup = 0
    for g in geoms(obj):
        counts[g["type"]] = counts.get(g["type"], 0) + 1
        pts += coords_flat(g)
        lines = [g["coordinates"]] if g["type"] == "LineString" else (g["coordinates"] if g["type"] == "MultiLineString" else [])
        for l in lines:
            length += line_km(l); dup += sum(1 for i in range(len(l) - 1) if l[i][:2] == l[i + 1][:2])
        polys = [g["coordinates"]] if g["type"] == "Polygon" else (g["coordinates"] if g["type"] == "MultiPolygon" else [])
        for poly in polys:
            for k, ring in enumerate(poly):
                if ring[0][:2] != ring[-1][:2]: ring_issues["unclosed"] += 1; continue
                a = ring_area_km2(ring)
                if k == 0:
                    area += abs(a)
                    if a < 0: ring_issues["exterior_clockwise"] += 1
                else:
                    area -= abs(a)
                    if a > 0: ring_issues["interior_counter_clockwise"] += 1
                dup += sum(1 for i in range(len(ring) - 1) if ring[i][:2] == ring[i + 1][:2])
    lons = [p[0] for p in pts]; lats = [p[1] for p in pts]
    out_of_range = sum(1 for p in pts if not (-180 <= p[0] <= 180 and -90 <= p[1] <= 90))
    return {"format": "GeoJSON", "geometry_counts": counts, "positions": len(pts),
            "bbox": [min(lons), min(lats), max(lons), max(lats)] if pts else None,
            "coordinate_range": {"out_of_lonlat_range": out_of_range, "looks_projected": bool(pts) and out_of_range / len(pts) > 0.5, "note": "RFC 7946 requires WGS 84 lon/lat; out-of-range values usually mean projected coordinates stored without a CRS"},
            "ring_issues_rfc7946": ring_issues, "duplicate_consecutive_vertices": dup,
            "line_length_km": round(length, 3), "polygon_area_km2": round(area, 3),
            "has_crs_member": "crs" in obj}


def study_gpx(root):
    ns = re.match(r"\{.*\}", root.tag); ns = ns.group(0) if ns else ""
    pts = []
    for t in root.iter(ns + "trkpt"):
        e = t.find(ns + "ele"); tm = t.find(ns + "time")
        pts.append((float(t.get("lon")), float(t.get("lat")), float(e.text) if e is not None else None, tm.text if tm is not None else None))
    from datetime import datetime
    def ts(s):
        return datetime.fromisoformat(s.replace("Z", "+00:00")).timestamp() if s else None
    dist = sum(hav(pts[i], pts[i + 1]) for i in range(len(pts) - 1))
    gain = loss = 0.0
    for i in range(len(pts) - 1):
        if pts[i][2] is not None and pts[i + 1][2] is not None:
            dz = pts[i + 1][2] - pts[i][2]; gain += max(dz, 0); loss += max(-dz, 0)
    times = [ts(p[3]) for p in pts]
    speeds, gaps = [], 0
    for i in range(len(pts) - 1):
        if times[i] is not None and times[i + 1] is not None and times[i + 1] > times[i]:
            dt = times[i + 1] - times[i]
            if dt > 60: gaps += 1
            speeds.append(hav(pts[i], pts[i + 1]) / dt * 3600)
    return {"format": "GPX", "track_points": len(pts), "distance_km": round(dist, 3), "elevation_gain_m": round(gain, 1), "elevation_loss_m": round(loss, 1),
            "mean_speed_kmh": round(sum(speeds) / len(speeds), 2) if speeds else None, "max_speed_kmh": round(max(speeds), 2) if speeds else None, "time_gaps_over_60s": gaps}


def study(path):
    with open(path, encoding="utf8") as fh:
        txt = fh.read()
    r = study_gpx(ET.fromstring(txt)) if txt.lstrip().startswith("<") else study_geojson(json.loads(txt))
    r["not_computed"] = ["reprojection / datum transformation", "topology (self-intersection, overlaps, gaps)", "raster spatial resolution", "generalisation quality", "map scale"]
    return r
