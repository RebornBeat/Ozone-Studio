#!/usr/bin/env python3
"""GPX / KML / OSM / GeoPackage / WKT / CSV readers against gpxpy, the OGR library (pyogrio) and shapely.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_geo_formats.py"""
import glob, json, os, sys, warnings
warnings.filterwarnings("ignore")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
import numpy as np, gpxpy, pyogrio
from pyproj import Geod
from shapely.geometry import shape
G = f"{R}/formats/geo/"; geod = Geod(ellps="WGS84")

def ours(src):
    r = run("geospatial", {"type": "Analyze", "data": src, "extract_features": True, "build_topology": False, "compute_terrain": False, "extract_routes": True})
    return r.get("analysis"), r.get("error")

def summary(a):
    return (a["feature_count"], len(a["locations"]), len(a["routes"]), len(a["regions"]), round(sum(x["geometry"]["length_m"] for x in a["routes"]), 1))

for p in sorted(glob.glob(G + "*.gpx")):
    g = gpxpy.parse(open(p))
    segs = [s for t in g.tracks for s in t.segments if len(s.points) > 1] + [r for r in g.routes if len(r.points) > 1]
    want = sum(geod.line_length([q.longitude for q in s.points], [q.latitude for q in s.points]) for s in segs)
    a, e = ours({"GPX": {"file_path": p}})
    if not a: print(os.path.basename(p), e); continue
    got = summary(a)
    print(f"{os.path.basename(p):40} waypoints {got[1]} / {len(g.waypoints)} | lines {got[2]} / {len(segs)} | length m {got[4]} / {want:.1f}")

for p in sorted(glob.glob(G + "*.kml") + glob.glob(G + "*.osm") + glob.glob(G + "*.gpkg")):
    name = os.path.basename(p); layers = [l[0] for l in pyogrio.list_layers(p)]
    kind = p.rsplit(".", 1)[1]
    src = {"KML": {"file_path": p}} if kind == "kml" else {"OSM": {"file_path": p, "extract_features": []}} if kind == "osm" else {"GeoPackage": {"file_path": p, "layers": []}}
    a, e = ours(src)
    counts = {}
    for l in layers:
        try: meta, _, geom, _ = pyogrio.raw.read(p, layer=l); counts[l] = (len(geom), meta.get("crs"), sum(x is not None for x in geom))
        except Exception as x: counts[l] = str(x)[:60]
    print(f"{name}: ours {summary(a) if a else e} (features, points, lines, polygons, length m)\n    OGR layers {counts}")

# WKT and CSV: the Natural Earth polygons and their representative points, written by shapely, read back
F = json.load(open(f"{R}/geo/ne_110m_countries.geojson"))["features"]; S = [shape(f["geometry"]) for f in F]
a, e = ours({"WKT": {"text": "\n".join(s.wkt for s in S), "crs": "EPSG:4326"}})
ref, _ = ours({"GeoJSONText": {"text": json.dumps({"type": "FeatureCollection", "features": F})}})
if a: print("WKT: regions", len(a["regions"]), len(ref["regions"]), "| worst area difference", max(abs(x["area_km2"] - y["area_km2"]) / y["area_km2"] for x, y in zip(a["regions"], ref["regions"])))
else: print("WKT", e)
os.makedirs("/tmp/ozone-sweep", exist_ok=True); p = "/tmp/ozone-sweep/points.csv"
pts = [s.representative_point() for s in S]
open(p, "w").write("name,lat,lon\n" + "\n".join('"%s",%r,%r' % (f["properties"].get("NAME", ""), q.y, q.x) for f, q in zip(F, pts)))
a, e = ours({"CSVPoints": {"file_path": p, "lat_col": "lat", "lon_col": "lon", "alt_col": None, "delimiter": ","}})
if a: print("CSV: points", len(a["locations"]), len(pts), "| worst coordinate difference", max(max(abs(x["point"]["lon"] - q.x), abs(x["point"]["lat"] - q.y)) for x, q in zip(a["locations"], pts)), "| names", [x.get("name") for x in a["locations"][:3]])
else: print("CSV", e)
