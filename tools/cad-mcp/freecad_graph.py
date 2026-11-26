"""CAD graph — run INSIDE FreeCAD (`FreeCAD --console freecad_graph.py` with OZONE_CAD_FILE and OZONE_CAD_OUT; OZONE_CAD_SELFTEST=1 builds a known part and checks the graph).
.FCStd: the document's own DEPENDENCY graph. Nodes: Document > Body > Sketch / Feature (Pad, Pocket, ...) with their parameters, Sketch > Geometry elements and Constraint nodes (type, value),
Solid result (volume, area, faces, validity). Edges: Contains (document -> body -> features; sketch -> geometry), ParametricDrivesFeature (a sketch / feature that a later feature uses as its Profile or Base),
DependsOn (every OutList link), Constrains (constraint -> the geometry elements it fixes), FeatureCreatesBody (last feature -> body result). Sketch constraint state is a property: fully_constrained, dof-bearing.
.step / .stp / .iges / .brep: the B-REP face adjacency graph — Solid > Face (surface type, area), AdjacentFace edges between faces that share an edge (formerly capped at 20000 — cap removed 2026-11-25 faces)."""
import json, os, math
import FreeCAD

def graph_fcstd(path):
    doc = FreeCAD.openDocument(path); nodes, edges = [], []
    def node(t, name, content="", **p):
        nodes.append({"node_id": len(nodes) + 1, "node_type": t, "name": name, "content": content, "properties": p}); return len(nodes)
    def edge(a, b, t, **p): edges.append({"edge_id": len(edges) + 1, "from_node": a, "to_node": b, "edge_type": t, "weight": 1.0, "properties": p})
    root = node("CADDocument", os.path.basename(path), f"{len(doc.Objects)} objects")
    ids = {}
    for o in doc.Objects:
        t = o.TypeId; props = {"type_id": t, "label": o.Label}
        if t == "Sketcher::SketchObject":
            kinds = {"geometric": 0, "dimensional": 0, "other": 0}
            for c in o.Constraints:
                k = "geometric" if c.Type in ("Coincident", "PointOnObject", "Vertical", "Horizontal", "Parallel", "Perpendicular", "Tangent", "Equal", "Symmetric", "Block", "InternalAlignment") else "dimensional" if c.Type in ("Distance", "DistanceX", "DistanceY", "Radius", "Diameter", "Angle") else "other"
                kinds[k] += 1
            n = node("Sketch", o.Label, f"{o.GeometryCount} geometry elements, {len(o.Constraints)} constraints", geometry=o.GeometryCount, constraints=kinds, fully_constrained=bool(getattr(o, "FullyConstrained", False)), **{"type_id": t})
            for gi in range(o.GeometryCount):
                gt = type(o.Geometry[gi]).__name__; gn = node("Geometry", f"{o.Label} g{gi}", gt, geometry_type=gt, index=gi); edge(n, gn, "Contains")
                ids[(o.Name, gi)] = gn
            for ci, c in enumerate(list(o.Constraints)):   # EDITED 2026-11-25: every constraint (the [:300] cap removed)
                cn = node("Constraint", f"{o.Label} c{ci} {c.Type}", f"{c.Type}" + (f" = {c.Value:g}" if c.Type in ("Distance", "DistanceX", "DistanceY", "Radius", "Diameter", "Angle") else ""), constraint_type=c.Type, value=float(c.Value) if c.Type in ("Distance", "DistanceX", "DistanceY", "Radius", "Diameter", "Angle") else None)
                edge(n, cn, "Contains")
                for g_ in {c.First, getattr(c, "Second", -2), getattr(c, "Third", -2)}:
                    if (o.Name, g_) in ids: edge(cn, ids[(o.Name, g_)], "Constrains")
        else:
            kind = "Body" if t == "PartDesign::Body" else "Feature" if t.startswith("PartDesign::") else "Object"
            extra = {}
            for a in ("Length", "Type", "Radius", "Angle", "Height", "Width"):
                if hasattr(o, a):
                    v = getattr(o, a)
                    try: extra[a.lower()] = float(getattr(v, "Value", v)) if not isinstance(v, str) else v
                    except Exception: extra[a.lower()] = str(v)
            if hasattr(o, "Shape") and not o.Shape.isNull() and o.Shape.Solids: extra.update(volume=round(o.Shape.Volume, 4), area=round(o.Shape.Area, 4), faces=len(o.Shape.Faces), valid=bool(o.Shape.isValid()))
            n = node(kind, o.Label, t, **props, **extra)
        ids[o.Name] = n; edge(root, n, "Contains") if not getattr(o, "getParentGeoFeatureGroup", lambda: None)() else None
    for o in doc.Objects:
        parent = o.getParentGeoFeatureGroup() if hasattr(o, "getParentGeoFeatureGroup") else None
        if parent is not None and parent.Name in ids and o.Name in ids: edge(ids[parent.Name], ids[o.Name], "Contains")
        for dep in o.OutList:
            if dep.Name in ids and o.Name in ids and dep.Name != o.Name:
                edge(ids[o.Name], ids[dep.Name], "DependsOn")
                if o.TypeId.startswith("PartDesign::") and o.TypeId != "PartDesign::Body" and (dep.TypeId == "Sketcher::SketchObject" or (dep.TypeId.startswith("PartDesign::") and dep.TypeId != "PartDesign::Body" and getattr(o, "BaseFeature", None) is dep)):      # a Body lists its children as dependencies: not a "drives" relationship
                    edge(ids[dep.Name], ids[o.Name], "ParametricDrivesFeature")
    return {"nodes": nodes, "edges": edges, "summary": [f"CAD {os.path.basename(path)}: {len(doc.Objects)} document objects, {sum(1 for n in nodes if n['node_type']=='Sketch')} sketches, {sum(1 for n in nodes if n['node_type']=='Feature')} features."], "analysis": {"entry_points": [root]}}

def graph_brep(path):
    import Part
    s = Part.read(path); nodes, edges = [], []
    def node(t, name, content="", **p): nodes.append({"node_id": len(nodes) + 1, "node_type": t, "name": name, "content": content, "properties": p}); return len(nodes)
    root = node("Shape", os.path.basename(path), f"{len(s.Solids)} solids, {len(s.Faces)} faces", solids=len(s.Solids), faces=len(s.Faces), edges=len(s.Edges))
    faces = list(s.Faces); fid = []; emap = {}   # EDITED 2026-11-25: every face (the 20000 cap removed — no caps doctrine; size is chunked downstream, never cut)
    for i, f in enumerate(faces):
        n = node("Face", f"face {i + 1}", type(f.Surface).__name__, surface=type(f.Surface).__name__, area=round(f.Area, 6)); fid.append(n); edges.append({"edge_id": len(edges) + 1, "from_node": root, "to_node": n, "edge_type": "Contains", "weight": 1.0, "properties": {}})
        for e in f.Edges: emap.setdefault(e.hashCode(), []).append(i)
    seen = set()
    for lst in emap.values():
        for a in range(len(lst)):
            for b in range(a + 1, len(lst)):
                k = (lst[a], lst[b])
                if lst[a] != lst[b] and k not in seen: seen.add(k); edges.append({"edge_id": len(edges) + 1, "from_node": fid[lst[a]], "to_node": fid[lst[b]], "edge_type": "AdjacentFace", "weight": 1.0, "properties": {}})
    return {"nodes": nodes, "edges": edges, "summary": [f"B-rep {os.path.basename(path)}: {len(faces)} faces with {len(seen)} adjacencies."], "analysis": {"entry_points": [1], "faces_capped": len(s.Faces) > 20000}}

def selftest():
    import Part, Sketcher
    doc = FreeCAD.newDocument("g")
    body = doc.addObject("PartDesign::Body", "Body")
    def rect(name, w, h, x0=0):
        sk = body.newObject("Sketcher::SketchObject", name); sk.AttachmentSupport = [([f for f in body.Origin.OriginFeatures if f.Role == "XY_Plane"][0], "")]; sk.MapMode = "FlatFace"      # FreeCAD 1.x name (was Support)
        P = [FreeCAD.Vector(x0, 0, 0), FreeCAD.Vector(x0 + w, 0, 0), FreeCAD.Vector(x0 + w, h, 0), FreeCAD.Vector(x0, h, 0)]
        for i in range(4): sk.addGeometry(Part.LineSegment(P[i], P[(i + 1) % 4]))
        for i in range(4): sk.addConstraint(Sketcher.Constraint("Coincident", i, 2, (i + 1) % 4, 1))
        sk.addConstraint(Sketcher.Constraint("Horizontal", 0)); sk.addConstraint(Sketcher.Constraint("Horizontal", 2)); sk.addConstraint(Sketcher.Constraint("Vertical", 1)); sk.addConstraint(Sketcher.Constraint("Vertical", 3))
        sk.addConstraint(Sketcher.Constraint("DistanceX", 0, 1, 0, 2, w)); sk.addConstraint(Sketcher.Constraint("DistanceY", 1, 1, 1, 2, h)); sk.addConstraint(Sketcher.Constraint("Coincident", 0, 1, -1, 1)) if x0 == 0 else sk.addConstraint(Sketcher.Constraint("DistanceX", -1, 1, 0, 1, x0))
        sk.addConstraint(Sketcher.Constraint("DistanceY", -1, 1, 0, 1, 0)) if x0 != 0 else None
        return sk
    s1 = rect("BaseSketch", 40, 20); pad = body.newObject("PartDesign::Pad", "BasePad"); pad.Profile = s1; pad.Length = 10; doc.recompute()
    s2 = rect("HoleSketch", 10, 10, 10); pk = body.newObject("PartDesign::Pocket", "HolePocket"); pk.Profile = s2; pk.Type = 1; pk.Length = 5; doc.recompute()
    out = os.environ.get("OZONE_CAD_OUT", "/dev/null"); path = os.path.join(os.path.dirname(out) or ".", "known.FCStd"); doc.saveAs(path); FreeCAD.closeDocument(doc.Name)
    g = graph_fcstd(path)
    nt = {}
    for n in g["nodes"]: nt[n["node_type"]] = nt.get(n["node_type"], 0) + 1
    drives = [(g["nodes"][e["from_node"] - 1]["name"], g["nodes"][e["to_node"] - 1]["name"]) for e in g["edges"] if e["edge_type"] == "ParametricDrivesFeature"]
    sk = {n["name"]: n["properties"] for n in g["nodes"] if n["node_type"] == "Sketch"}
    body_n = [n for n in g["nodes"] if n["node_type"] == "Body"][0]["properties"]
    return {"graph": g, "types": nt, "drives": drives, "sketches": {k: {"fully_constrained": v["fully_constrained"], "constraints": v["constraints"]} for k, v in sk.items()}, "body": body_n,
            "ok": bool(nt.get("Sketch") == 2 and nt.get("Body") == 1 and ("BaseSketch", "BasePad") in drives and ("HoleSketch", "HolePocket") in drives and ("BasePad", "HolePocket") in drives and len(drives) == 3)}

res = {}
try:
    if os.environ.get("OZONE_CAD_SELFTEST"): res = selftest()
    else:
        p = os.environ["OZONE_CAD_FILE"]; res = {"success": True, "output": graph_fcstd(p) if p.lower().endswith(".fcstd") else graph_brep(p)}
except Exception as e:
    import traceback; res = {"success": False, "error": str(e)[:300], "trace": traceback.format_exc()[-600:]}
with open(os.environ.get("OZONE_CAD_OUT", "/dev/null"), "w") as fh: json.dump(res, fh)
os._exit(0)
