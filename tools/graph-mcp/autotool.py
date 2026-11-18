#!/usr/bin/env python3
"""Auto-run analysis tools: independent open-source libraries (user-level venv ~/ozone-models/tools-venv) that CROSS-CHECK and ENRICH the graph extractors. autotool.py <tool> <path> -> JSON on the last stdout line.
  scenes      PySceneDetect ContentDetector + AdaptiveDetector scene boundaries (a second opinion for the video transitions)
  mesh_check  trimesh: watertight, winding consistency, Euler number, genus, volume, bodies, convex-hull ratio (a second opinion for StudyMesh)
  geo         shapely + pyproj: per-feature validity (with reason), GEODESIC area (km2) and perimeter, centroid
  protein     Biopython ProtParam: molecular weight, isoelectric point, GRAVY, aromaticity, instability index, secondary-structure fractions (adds the pI the protein graph lacks)
  chem        RDKit: canonical SMILES, formula, molecular weight, SSSR rings, Lipinski-style descriptors, common functional groups (SMARTS) from an SDF / SMILES file
Each tool is read-only on its input."""
import json, os, sys

def scenes(path):
    from scenedetect import detect, ContentDetector, AdaptiveDetector, open_video
    v = open_video(path); fps = float(v.frame_rate)      # a Fraction otherwise (not JSON serialisable)
    out = {"fps": float(fps)}
    for name, det in (("content", ContentDetector(threshold=27.0)), ("adaptive", AdaptiveDetector())):
        sc = detect(path, det)
        out[name] = {"scene_count": len(sc), "cuts_s": [round(s[0].frame_num / fps, 3) for s in sc[1:]]}
    return out

def mesh_check(path):
    import trimesh
    raw = trimesh.load(path, force="mesh", process=False)
    # rebuild from POSITIONS and FACES only: the OBJ loader splits vertices along UV / normal seams (Spot: 2930 positions became 3225 vertices in 13 "bodies"), which makes closed surfaces look open
    m = trimesh.Trimesh(vertices=raw.vertices, faces=raw.faces, process=True)
    bodies = m.split(only_watertight=False)
    r = {"vertices": int(len(m.vertices)), "faces": int(len(m.faces)), "watertight": bool(m.is_watertight), "winding_consistent": bool(m.is_winding_consistent), "euler_number": int(m.euler_number), "bodies": len(bodies)}
    if m.is_watertight:
        r["volume"] = float(m.volume); r["genus"] = int((2 - m.euler_number) // 2) if len(bodies) == 1 else None
        try: r["convex_hull_volume_ratio"] = round(float(m.volume / m.convex_hull.volume), 4)
        except Exception: pass
    r["surface_area"] = float(m.area)
    return r

def geo(path):
    from pyproj import Geod
    from shapely.geometry import shape
    from shapely.validation import explain_validity
    g = Geod(ellps="WGS84"); d = json.load(open(path)); feats = d["features"] if d.get("type") == "FeatureCollection" else [d]
    out = []
    for f in feats[:3000]:
        s = shape(f["geometry"]); p = f.get("properties") or {}
        name = str(p.get("NAME") or p.get("name") or p.get("ADMIN") or "")
        item = {"name": name, "type": s.geom_type, "valid": bool(s.is_valid)}
        if not s.is_valid: item["why"] = explain_validity(s)
        if s.geom_type in ("Polygon", "MultiPolygon"):
            polys = [s] if s.geom_type == "Polygon" else list(s.geoms); area = per = 0.0
            for pg in polys:
                a, pm = g.geometry_area_perimeter(pg); area += abs(a); per += pm
            item["geodesic_area_km2"] = round(area / 1e6, 1); item["perimeter_km"] = round(per / 1e3, 1)
        c = s.centroid; item["centroid"] = [round(c.x, 4), round(c.y, 4)]; out.append(item)
    return {"features": out, "invalid": sum(1 for i in out if not i["valid"])}

def protein(path):
    from Bio import SeqIO
    from Bio.SeqUtils.ProtParam import ProteinAnalysis
    res = []
    for rec in SeqIO.parse(path, "fasta"):
        seq = "".join(c for c in str(rec.seq).upper() if c in "ACDEFGHIKLMNPQRSTVWY")
        if not seq: continue
        pa = ProteinAnalysis(seq); h, t, s = pa.secondary_structure_fraction()
        res.append({"id": rec.id, "length": len(seq), "molecular_weight": round(pa.molecular_weight(), 2), "isoelectric_point": round(pa.isoelectric_point(), 2), "gravy": round(pa.gravy(), 4),
                    "aromaticity": round(pa.aromaticity(), 4), "instability_index": round(pa.instability_index(), 2), "helix_fraction": round(h, 3), "turn_fraction": round(t, 3), "sheet_fraction": round(s, 3)})
    return {"proteins": res}

GROUPS = {"carbonyl": "[CX3]=[OX1]", "amide": "[NX3][CX3](=[OX1])", "carboxylic_acid": "[CX3](=O)[OX2H1]", "hydroxyl": "[OX2H][#6]", "amine": "[NX3;H2,H1;!$(NC=O)]", "aromatic_ring_atom": "a", "halogen": "[F,Cl,Br,I]", "nitro": "[N+](=O)[O-]"}
def chem(path):
    from rdkit import Chem
    from rdkit.Chem import Descriptors, Lipinski, rdMolDescriptors
    if path.endswith(".sdf"): mols = [m for m in Chem.SDMolSupplier(path) if m is not None]
    else: mols = [Chem.MolFromSmiles(l.split()[0]) for l in open(path).read().splitlines() if l.strip()]
    out = []
    for m in mols[:200]:
        if m is None: continue
        out.append({"canonical_smiles": Chem.MolToSmiles(m), "formula": rdMolDescriptors.CalcMolFormula(m), "molecular_weight": round(Descriptors.MolWt(m), 3), "rings": rdMolDescriptors.CalcNumRings(m),
                    "h_bond_donors": Lipinski.NumHDonors(m), "h_bond_acceptors": Lipinski.NumHAcceptors(m), "rotatable_bonds": Lipinski.NumRotatableBonds(m), "logp": round(Descriptors.MolLogP(m), 3),
                    "functional_groups": {k: len(m.GetSubstructMatches(Chem.MolFromSmarts(v))) for k, v in GROUPS.items() if m.HasSubstructMatch(Chem.MolFromSmarts(v))}})
    return {"molecules": out}

TOOLS = {"scenes": scenes, "mesh_check": mesh_check, "geo": geo, "protein": protein, "chem": chem}
if __name__ == "__main__":
    print(json.dumps(TOOLS[sys.argv[1]](sys.argv[2])))
