"""OpenCASCADE reference: properties of CAD files; with --iges-brep, also writes each STEP file as an IGES solid (MSBO, type 186)."""
import sys, os, json
from OCP.STEPControl import STEPControl_Reader
from OCP.IGESControl import IGESControl_Writer, IGESControl_Controller, IGESControl_Reader
from OCP.Interface import Interface_Static
from OCP.GProp import GProp_GProps
from OCP.BRepGProp import BRepGProp
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_SOLID, TopAbs_FACE
from OCP.TopoDS import TopoDS

def props(shape):
    out = {"solids": [], "faces": []}
    ex = TopExp_Explorer(shape, TopAbs_SOLID)
    while ex.More():
        v, a = GProp_GProps(), GProp_GProps()
        BRepGProp.VolumePropertiesGK_s(ex.Current(), v, 1e-10, True, True, True, True, True); BRepGProp.SurfaceProperties_s(ex.Current(), a, 1e-10)
        c = v.CentreOfMass(); m = v.MatrixOfInertia()
        out["solids"].append({"volume": v.Mass(), "area": a.Mass(), "centroid": [c.X(), c.Y(), c.Z()], "inertia_diag": [m.Value(i, i) for i in (1, 2, 3)]})
        ex.Next()
    ex = TopExp_Explorer(shape, TopAbs_FACE)
    while ex.More():
        a = GProp_GProps(); BRepGProp.SurfaceProperties_s(ex.Current(), a, 1e-10); c = a.CentreOfMass()
        out["faces"].append({"area": a.Mass(), "centroid": [c.X(), c.Y(), c.Z()]}); ex.Next()
    return out

brep = "--iges-brep" in sys.argv
for f in [x for x in sys.argv[1:] if not x.startswith("--")]:
    r = STEPControl_Reader() if f.lower().endswith((".step", ".stp")) else IGESControl_Reader()
    r.ReadFile(f); r.TransferRoots(); shape = r.OneShape()
    json.dump(props(shape), open(f + ".occ.json", "w"))
    p = json.load(open(f + ".occ.json"))
    print(os.path.basename(f), [{k: (round(v, 4) if isinstance(v, float) else [round(x, 4) for x in v]) for k, v in s.items() if k != "inertia_diag"} for s in p["solids"]], len(p["faces"]), "faces")
    if brep and f.lower().endswith((".step", ".stp")):
        IGESControl_Controller.Init_s()
        w = IGESControl_Writer("MM", 1)  # mode 1 = BRep entities (186 / 514 / 510)
        w.AddShape(shape); w.ComputeModel()
        out = f.rsplit(".", 1)[0] + "_brep.iges"; w.Write(out); print(" wrote", os.path.basename(out))
