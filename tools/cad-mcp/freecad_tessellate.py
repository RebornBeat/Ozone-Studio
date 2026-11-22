# cad_tessellate (written 2026-11-22, NOT yet run): run inside FreeCAD. Tessellates each FINAL solid (or the single STEP/IGES/BREP shape) to a Wavefront OBJ so the exact B-rep can be
# studied by the mesh modality (mesh_study) and cross-linked CAD <-> mesh. Reports the tessellation deflection used and the face/triangle counts; the OBJ is a derived artefact, the
# B-rep stays the source of truth. Env: OZONE_CAD_FILE, OZONE_CAD_OUT (json), OZONE_CAD_OBJ_DIR, OZONE_CAD_DEFLECTION (default 0.1 model units).
import json, os, re
import FreeCAD, Part

def safe(n): return re.sub(r"[^A-Za-z0-9._-]", "_", n)[:80] or "shape"

def write_obj(shape, path, deflection):
    verts, tris = shape.tessellate(deflection)
    with open(path, "w") as f:
        f.write("# tessellated by ozone cad_tessellate, deflection=%s\n" % deflection)
        for v in verts: f.write("v %.6f %.6f %.6f\n" % (v.x, v.y, v.z))
        for t in tris: f.write("f %d %d %d\n" % (t[0] + 1, t[1] + 1, t[2] + 1))
    return len(verts), len(tris)

def main():
    src = os.environ["OZONE_CAD_FILE"]; out = os.environ["OZONE_CAD_OUT"]
    odir = os.environ.get("OZONE_CAD_OBJ_DIR") or os.path.dirname(out); os.makedirs(odir, exist_ok=True)
    defl = float(os.environ.get("OZONE_CAD_DEFLECTION", "0.1"))
    res = {"success": True, "output": {"deflection": defl, "meshes": []}}
    try:
        shapes = []
        low = src.lower()
        if low.endswith(".fcstd"):
            doc = FreeCAD.openDocument(src)
            for o in doc.Objects:
                if hasattr(o, "Shape") and not o.Shape.isNull() and o.Shape.Solids:
                    consumers = [d for d in o.InList if d.TypeId not in ("PartDesign::Body", "App::Part", "App::DocumentObjectGroup") and hasattr(d, "Shape")]
                    if not consumers and not o.getParentGeoFeatureGroup():
                        shapes.append((o.Label, o.Shape))
            if not shapes:  # parts live inside Bodies: take the Body shapes
                for o in doc.Objects:
                    if o.TypeId == "PartDesign::Body" and not o.Shape.isNull(): shapes.append((o.Label, o.Shape))
        else:
            shapes.append((os.path.basename(src), Part.read(src)))
        for name, sh in shapes:
            p = os.path.join(odir, safe(name) + ".obj")
            nv, nt = write_obj(sh, p, defl)
            res["output"]["meshes"].append({"name": name, "obj": p, "vertices": nv, "triangles": nt, "faces_brep": len(sh.Faces), "volume": round(sh.Volume, 4), "closed_shell": all(s.isClosed() for s in sh.Shells) if sh.Shells else False})
        res["output"]["not_computed"] = ["adaptive/angular deflection control", "per-face colours/materials", "curvature-aware refinement"]
    except Exception as e:
        res = {"success": False, "error": "%s: %s" % (type(e).__name__, e)}
    json.dump(res, open(out, "w"))

main()
