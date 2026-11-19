"""Run INSIDE FreeCAD (`FreeCAD --console freecad_tessellate.py`): tessellate a STEP/BREP/FCStd into an OBJ (one group per solid) so the UI mesh viewer can draw it, and write the exact
B-rep volume / area to a JSON next to it for the check. Env: OZONE_CAD_FILE, OZONE_CAD_OUT (the .obj path), OZONE_CAD_DEFLECTION (mm, default 0.01).
This is the PROPOSED `cad_tessellate` tool's core (tools/cad-mcp) kept with the viewer tests until that tool exists — see docs/MODALITY_ENGINES_STACKING_AND_VIEWERS_2026-11-18.md §7."""
import json, os
import FreeCAD, Part
f = os.environ["OZONE_CAD_FILE"]; out = os.environ["OZONE_CAD_OUT"]; defl = float(os.environ.get("OZONE_CAD_DEFLECTION", "0.01"))
shapes = []
if f.lower().endswith(".fcstd"):
    doc = FreeCAD.openDocument(f)
    for o in doc.Objects:
        if hasattr(o, "Shape") and not o.Shape.isNull() and o.Shape.Solids and not o.getParentGeoFeatureGroup(): shapes.append((o.Label, o.Shape))
else:
    s = Part.read(f); shapes.append((os.path.basename(f), s))
lines = []; base = 0; vol = 0.0; area = 0.0; solids = 0; faces = 0
for name, sh in shapes:
    for si, solid in enumerate(sh.Solids or [sh]):
        v, tri = solid.tessellate(defl)
        lines.append("o %s_%d" % (name.replace(" ", "_"), si))
        for p in v: lines.append("v %.9g %.9g %.9g" % (p.x, p.y, p.z))
        for t in tri: lines.append("f %d %d %d" % (base + t[0] + 1, base + t[1] + 1, base + t[2] + 1))
        base += len(v); vol += solid.Volume; area += solid.Area; solids += 1; faces += len(solid.Faces)
open(out, "w").write("\n".join(lines) + "\n")
json.dump({"solids": solids, "brep_faces": faces, "volume": vol, "area": area, "deflection": defl, "mesh_vertices": base}, open(out + ".json", "w"))
os._exit(0)
