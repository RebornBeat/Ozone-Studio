#!/usr/bin/env python3
"""Modality sweep 2a: geospatial against shapely / pyproj (WGS84 geodesic) on the Natural Earth countries.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_geo.py"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
from shapely.geometry import shape
from pyproj import Geod

p = f"{R}/geo/ne_110m_countries.geojson"
F = json.load(open(p))["features"]
geod = Geod(ellps="WGS84")
ours = run("geospatial", {"type": "GeoStudy", "file_path": p})["geo_study"]
area, per, cen, bad_ref, bad_ours = [], [], [], [], []
for f, o in zip(F, ours["features"]):
    g = shape(f["geometry"])
    a, l = geod.geometry_area_perimeter(g)
    # DEFINITION (2026-12-15): the perimeter of a region is its total BOUNDARY length, the exterior ring AND every interior ring (shapely .length, PostGIS ST_Perimeter, GIS Shape_Length).
    # pyproj's geometry_area_perimeter returns the EXTERIOR ring only for a polygon with holes (South Africa / Lesotho: 5,885.7 km vs 6,539.3 km), so it is not the reference for this definition;
    # the reference is the geodesic length of every ring.
    polys = list(getattr(g, "geoms", [g]))
    l = sum(geod.line_length(*r.xy) for q in polys for r in [q.exterior] + list(q.interiors))
    area.append((abs(o["geodesic_area_km2"] - abs(a) / 1e6) / (abs(a) / 1e6), o["name"]))
    per.append((abs(o["perimeter_km"] - l / 1e3) / (l / 1e3), o["name"]))
    cen.append((max(abs(o["centroid"][0] - g.centroid.x), abs(o["centroid"][1] - g.centroid.y)), o["name"]))
    if not g.is_valid: bad_ref.append(o["name"])
    if not o["valid"]: bad_ours.append(o["name"])
for label, v in (("area (relative)", area), ("perimeter (relative)", per), ("centroid (degrees)", cen)):
    s = sorted(v)
    print(f"{label:22} median {s[len(s)//2][0]:.2e}  worst {s[-1][0]:.2e} ({s[-1][1]})")
print("invalid: ours", sorted(bad_ours), "shapely", sorted(bad_ref))
a = run("geospatial", {"type": "Analyze", "data": {"GeoJSON": {"file_path": p}}, "extract_features": True, "build_topology": True, "compute_terrain": False, "extract_routes": False})["analysis"]
G = [shape(f["geometry"]) for f in F]
verts = []
for f in F:
    g = f["geometry"]; polys = [g["coordinates"]] if g["type"] == "Polygon" else g["coordinates"]
    verts.append({tuple(p) for poly in polys for ring in poly for p in ring})
shared = sum(1 for i in range(len(F)) for j in range(i + 1, len(F)) if verts[i] & verts[j])
G = [g if g.is_valid else g.buffer(0) for g in G]
touch = sum(1 for i in range(len(G)) for j in range(i + 1, len(G)) if G[i].intersects(G[j]))
t = a.get("topology") or {}
print(f"neighbouring pairs: ours {t.get('edge_count')} | shared-vertex recount {shared} | shapely intersects {touch}")
print("nodes", t.get("node_count"), "components", t.get("connected_components"))
