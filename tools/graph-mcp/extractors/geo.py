"""Geospatial graph — CONVERGED onto the native geospatial engine (2026-11-26; EDITED, not run). Measurement AND geometric relations are native:
`Analyze` reads GeoJSON / GPX / KML (geodesic lengths / areas / centroids), then `CreateGraph {structural_only: true}` builds the STRUCTURAL
graph (locations, routes, regions, POIs, elevation profiles; exact region topology Within / Encloses / Overlaps / Borders; exact
point-in-polygon Within with HOLES honoured; NearTo with distance; route ConnectsTo at exact shared endpoints) — no model hook, nothing saved
by the engine. The extractor maps that graph to the graph tool's form and records it. The previous Python body is geo_legacy.py."""
import json, os, subprocess
from graph_extract import G
BIN = os.environ.get("OZONE_GEOSPATIAL_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "geospatial"))

def call(action):
    p = subprocess.run([BIN], input=json.dumps({"action": action}), capture_output=True, text=True, timeout=86400)
    if p.returncode != 0: raise RuntimeError(f"native geospatial engine failed: {p.stderr[:500]}")
    o = json.loads(p.stdout)
    if not o.get("success"): raise RuntimeError(f"native geospatial engine: {o.get('error')}")
    return o

def extract(path):
    low = path.lower(); ap = os.path.abspath(path)
    src = {"GPX": {"file_path": ap}} if low.endswith(".gpx") else {"KML": {"file_path": ap}} if low.endswith((".kml", ".kmz")) else {"GeoJSON": {"file_path": ap}}   # 2026-11-27: .kmz read natively
    a = call({"type": "Analyze", "data": src, "extract_features": True, "build_topology": True, "compute_terrain": True, "extract_routes": True})["analysis"]
    gr = call({"type": "CreateGraph", "analysis": a, "project_id": 0, "structural_only": True})["graph"]
    g = G(); ids = {}
    for n in gr.get("nodes") or []:
        props = {k: v for k, v in n.items() if k not in ("node_id", "node_type", "content", "version_notes", "keywords", "hotness_score", "provisional", "provisional_status", "materialized_path") and v is not None}
        ids[n["node_id"]] = g.node(str(n.get("node_type")), (n.get("name") or str(n.get("node_type")))[:80], n.get("content", ""), **props)
    for e in gr.get("edges") or []:
        if e["from_node"] in ids and e["to_node"] in ids:
            g.edge(ids[e["from_node"]], ids[e["to_node"]], str(e.get("edge_type")), **(e.get("properties") or {}))
    root = ids.get(gr.get("root_node_id"))
    return g.out([f"Geospatial {os.path.basename(path)}: {len(ids)} nodes, {len(gr.get('edges') or [])} edges (native engine, structural graph)."],
                 domain="geospatial", engine="native geospatial Analyze + CreateGraph(structural_only)", entry_points=[root] if root is not None else [])
