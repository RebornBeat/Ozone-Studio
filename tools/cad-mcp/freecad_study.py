"""CAD study — run INSIDE FreeCAD (`FreeCAD --console freecad_study.py` with OZONE_CAD_FILE / OZONE_CAD_OUT, or OZONE_CAD_SELFTEST=1). Read-only on the input.
What CAD guides teach (sources, web 2026-11-18: Autodesk Inventor help 'About Sketch Constraints', FreeCAD Sketcher docs, Loughborough 'Introduction to 3D CAD modelling',
Autodesk Learn 'sketch constraints'): a sketch should be FULLY CONSTRAINED before 3D features (geometric constraints first, then dimensional; under-constrained geometry can
move, over-constrained = conflicting/redundant); a fully constrained model updates predictably when a dimension changes (design intent). The searches returned nothing usable on
dimensioning/tolerance practice, feature trees, design-for-manufacturing or GD&T, so those are NOT computed and NOT claimed.
Measured: per sketch -> geometry count, constraint counts by kind (geometric / dimensional / other), fully-constrained flag, solver status (conflicting / redundant);
per solid -> volume, surface area, faces / edges, faces by surface type (planar / cylindrical / other), cylinder count (holes + bosses), validity, bounding box, closed shell."""
import json, os, math
import FreeCAD

GEOMETRIC = {"Coincident", "PointOnObject", "Vertical", "Horizontal", "Parallel", "Perpendicular", "Tangent", "Equal", "Symmetric", "Block", "InternalAlignment"}
DIMENSIONAL = {"Distance", "DistanceX", "DistanceY", "Radius", "Diameter", "Angle", "SnellsLaw", "Weight"}

def study_sketch(sk):
    kinds = {"geometric": 0, "dimensional": 0, "other": 0}
    for c in sk.Constraints:
        k = "geometric" if c.Type in GEOMETRIC else "dimensional" if c.Type in DIMENSIONAL else "other"
        kinds[k] += 1
    solve = sk.solve()
    free = None
    try:                                              # REAL-DATA ADDITION: how much of an under-constrained sketch is still free (FreeCAD: geometry points whose parameters no constraint determines)
        free = len(sk.getGeometryWithDependentParameters())
    except Exception:
        pass
    return {"free_geometry_points": free, "name": sk.Name, "geometry": sk.GeometryCount, "constraints": kinds, "fully_constrained": bool(getattr(sk, "FullyConstrained", False)),
            "solver_status": solve, "conflicting": list(getattr(sk, "ConflictingConstraints", []) or []), "redundant": list(getattr(sk, "RedundantConstraints", []) or [])}

def study_shape(name, shape):
    types = {"planar": 0, "cylindrical": 0, "other": 0}
    for f in shape.Faces:
        t = type(f.Surface).__name__
        types["planar" if t == "Plane" else "cylindrical" if t == "Cylinder" else "other"] += 1
    # REAL-DATA ADDITION (608ZZ ball bearing, FreeCAD library, 2026-11-18): holes and bosses were only COUNTED; their radii make them checkable (bore 8 mm = radius 4, outer 22 mm = radius 11)
    radii = sorted({round(float(f.Surface.Radius), 4) for f in shape.Faces if type(f.Surface).__name__ == "Cylinder"})
    bb = shape.BoundBox
    return {"name": name, "valid": bool(shape.isValid()), "solids": len(shape.Solids), "volume": round(shape.Volume, 4), "area": round(shape.Area, 4),
            "faces": len(shape.Faces), "edges": len(shape.Edges), "face_types": types, "cylinder_radii_mm": radii,
            "bbox": [round(bb.XLength, 4), round(bb.YLength, 4), round(bb.ZLength, 4)],
            "closed_shell": all(s.isClosed() for s in shape.Shells) if shape.Shells else False}

def study_file(path):
    import Part
    out = {"file": os.path.basename(path), "sketches": [], "solids": []}
    low = path.lower()
    if low.endswith(".fcstd"):
        doc = FreeCAD.openDocument(path)
        for o in doc.Objects:
            if o.TypeId == "Sketcher::SketchObject":
                out["sketches"].append(study_sketch(o))
            elif hasattr(o, "Shape") and not o.Shape.isNull() and o.Shape.Solids and not o.getParentGeoFeatureGroup():
                st = study_shape(o.Label, o.Shape)
                # REAL-DATA ADDITION: a FreeCAD file keeps every feature's shape (Revolution -> Chamfer ...); only the one nothing else consumes is the FINAL part
                consumers = [d.Name for d in o.InList if d.TypeId not in ("PartDesign::Body", "App::Part", "App::DocumentObjectGroup") and hasattr(d, "Shape")]
                st["feature_type"] = o.TypeId; st["is_final_part"] = not consumers; st["consumed_by"] = consumers
                out["solids"].append(st)
            elif hasattr(o, "Shape") and not o.Shape.isNull() and o.Shape.Solids and o.TypeId in ("PartDesign::Body",):
                out["solids"].append(study_shape(o.Label, o.Shape))
        FreeCAD.closeDocument(doc.Name)
    elif low.endswith((".step", ".stp", ".iges", ".igs", ".brep", ".brp")):   # 2026-11-26: .brp = OCC text BRep
        s = Part.read(path)
        out["solids"].append(study_shape(os.path.basename(path), s))
    else:
        raise ValueError("unsupported CAD file type")
    out["not_computed"] = ["dimensioning / tolerance practice", "feature-tree quality", "design-for-manufacturing checks", "GD&T"]
    return out

def selftest():
    import Part, Sketcher
    doc = FreeCAD.newDocument("st")
    sk = doc.addObject("Sketcher::SketchObject", "Loose")
    P = [FreeCAD.Vector(0, 0, 0), FreeCAD.Vector(40, 0, 0), FreeCAD.Vector(40, 20, 0), FreeCAD.Vector(0, 20, 0)]
    for i in range(4): sk.addGeometry(Part.LineSegment(P[i], P[(i + 1) % 4]))
    for i in range(4): sk.addConstraint(Sketcher.Constraint("Coincident", i, 2, (i + 1) % 4, 1))
    sk.addConstraint(Sketcher.Constraint("Horizontal", 0)); sk.addConstraint(Sketcher.Constraint("Vertical", 1))
    doc.recompute()
    loose = study_sketch(sk)
    sk.addConstraint(Sketcher.Constraint("Horizontal", 2)); sk.addConstraint(Sketcher.Constraint("Vertical", 3))
    sk.addConstraint(Sketcher.Constraint("Coincident", 0, 1, -1, 1))
    sk.addConstraint(Sketcher.Constraint("DistanceX", 0, 1, 0, 2, 40)); sk.addConstraint(Sketcher.Constraint("DistanceY", 1, 1, 1, 2, 20))
    doc.recompute()
    tight = study_sketch(sk)
    block = Part.makeBox(40, 20, 10).cut(Part.makeCylinder(3, 10, FreeCAD.Vector(20, 10, 0)))
    s = study_shape("block_with_hole", block)
    ok = (not loose["fully_constrained"]) and tight["fully_constrained"] and tight["constraints"]["dimensional"] == 2 and abs(s["volume"] - (8000 - math.pi * 9 * 10)) < 1e-2 \
        and s["face_types"]["cylindrical"] == 1 and s["faces"] == 7 and s["valid"] and s["closed_shell"]
    return {"selftest_ok": bool(ok), "loose": loose, "tight": tight, "solid": s, "expected_volume": round(8000 - math.pi * 9 * 10, 4)}

res = {}
try:
    if os.environ.get("OZONE_CAD_SELFTEST"):
        res = selftest()
    else:
        res = {"success": True, "output": study_file(os.environ["OZONE_CAD_FILE"])}
except Exception as e:
    res = {"success": False, "error": str(e)[:300]}
with open(os.environ.get("OZONE_CAD_OUT", "/dev/null"), "w") as fh:
    json.dump(res, fh)
os._exit(0)
