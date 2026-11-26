#!/usr/bin/env python3
"""Auto-run analysis tools: independent open-source libraries (user-level venv ~/ozone-models/tools-venv) that CROSS-CHECK and ENRICH the graph extractors. autotool.py <tool> <path> -> JSON on the last stdout line.
  scenes      NATIVE video MeasureFile (every frame; ffmpeg decoder labelled; clip-derived threshold) — PySceneDetect removed
  mesh_check  NATIVE 3D StudyMesh: watertight, winding, Euler number, genus, volume, bodies, surface area (convex-hull ratio listed not_computed) — trimesh removed
  geo         shapely + pyproj: per-feature validity (with reason), GEODESIC area (km2) and perimeter, centroid
  protein     NATIVE proteomics pipeline SequenceProperties (ported ProtParam methods; instability index listed not_native_yet)
  cinema      cinematography measurements of a video: pacing (grouped transitions, average shot length, rhythm), per-shot composition + grading consistency (ArtStudy keyframes), audio-visual sync
              (distance from each transition to the nearest audio onset)
  vfx         VFX integration measurements of a CG render against a plate (two images): grain / noise match, colour match (CIELAB means + deltaE), matte edge softness (10-90 % alpha width)
  chem        RDKit: canonical SMILES, formula, molecular weight, SSSR rings, Lipinski-style descriptors, common functional groups (SMARTS) from an SDF / SMILES file
Each tool is read-only on its input."""
import json, os, sys

def scenes(path):
    """NATIVE detection (2026-11-25): the video PIPELINE's `MeasureFile` — every frame (ffmpeg as the labelled decoder), luma-histogram distances, the clip's OWN
    data-derived threshold (median + 4·1.4826·MAD) instead of PySceneDetect's fixed 27. PySceneDetect removed."""
    import subprocess
    binp = os.environ.get("OZONE_VIDEO_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "video"))
    p = subprocess.run([binp], input=json.dumps({"action": {"type": "MeasureFile", "path": os.path.abspath(path)}}), capture_output=True, text=True, timeout=86400)
    j = json.loads(p.stdout)
    if not j.get("success"): raise RuntimeError(f"native video MeasureFile failed: {j.get('error')}")
    r = j["result"]
    return {"fps": r["fps"], "native": {"scene_count": r["scene_count"], "cuts_s": r["shot_boundaries_s"], "threshold": r["boundary_threshold"], "threshold_basis": r["boundary_threshold_basis"], "frames": r["frames"]}, "decoder": r["decoder"]}

def mesh_check(path):
    """NATIVE (2026-11-25): the 3D pipeline's `StudyMesh` (own OBJ/STL/PLY/glTF readers; welded topology = the positions-only rebuild trimesh did): watertight (closed),
    winding consistency (oriented), Euler number, bodies (components), genus, volume, surface area. trimesh removed; the convex-hull volume ratio is listed in
    `not_computed` by the engine until a native hull exists."""
    import subprocess
    binp = os.environ.get("OZONE_3D_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "3D"))
    p = subprocess.run([binp], input=json.dumps({"action": {"type": "StudyMesh", "data": {"FromFile": {"file_path": os.path.abspath(path), "object_name": None}}}}), capture_output=True, text=True, timeout=3600)
    j = json.loads(p.stdout)
    if not j.get("success"): raise RuntimeError(f"native StudyMesh failed: {j.get('error')}")
    st = j["query_result"]; out = []
    for m in st:
        w = m.get("welded") or {}
        out.append({"name": m["name"], "vertices": m["vertices"], "faces": m["faces"], "watertight": w.get("closed", m["closed"]), "winding_consistent": m["oriented"], "euler_number": m.get("euler_number"), "bodies": m.get("components"), "genus": m.get("genus"), "volume": m.get("volume"), "surface_area": m.get("surface_area"), "not_computed": m.get("not_computed")})
    r = out[0] if len(out) == 1 else {"meshes": out}
    if len(out) == 1: r["watertight"] = out[0]["watertight"]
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
    """NATIVE (2026-11-25): every FASTA record measured by the proteomics PIPELINE's `SequenceProperties` (ported ProtParam methods: average-mass MW, charge-bisection pI,
    Kyte–Doolittle GRAVY, aromaticity, Biopython's composition-proxy fractions — labelled). Biopython removed; the instability index is listed in `not_native_yet` per protein."""
    import subprocess
    binp = os.environ.get("OZONE_PROTEOMICS_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "proteomics"))
    p = subprocess.run([binp], input=json.dumps({"action": {"type": "SequenceProperties", "file_path": os.path.abspath(path)}}), capture_output=True, text=True, timeout=3600)
    try: j = json.loads(p.stdout)
    except Exception: raise RuntimeError(f"native proteomics pipeline returned no JSON: {(p.stderr or p.stdout)[:300]}")
    if not j.get("success"): raise RuntimeError(f"native proteomics failed: {j.get('error')}")
    sp = j.get("sequence_properties") or {}
    return {"proteins": sp.get("proteins", []), "records": sp.get("records"), "engine": sp.get("engine")}

GROUPS = {"carbonyl": "[CX3]=[OX1]", "amide": "[NX3][CX3](=[OX1])", "carboxylic_acid": "[CX3](=O)[OX2H1]", "hydroxyl": "[OX2H][#6]", "amine": "[NX3;H2,H1;!$(NC=O)]", "aromatic_ring_atom": "a", "halogen": "[F,Cl,Br,I]", "nitro": "[N+](=O)[O-]"}
def chem(path):
    """NATIVE (EDITED 2026-11-25, uncompiled/untested — operator: remove non-native parsers, drop nothing; RDKit removed). Every molecule of the file (NO cap — the old
    path kept only the first 200) is parsed by the chemistry PIPELINE (molparse): .smi/.smiles = one SMILES per line (first token), .sdf = molfile blocks split at `$$$$`.
    Fields: formula, molecular weight, exact mass, rings (native SSSR) and aromatic rings, rotatable bonds and functional groups (native), H-bond donors/acceptors by
    Lipinski's counting definition computed on the native atoms (donor = N/O carrying ≥1 H; acceptor = N/O atom), identity_basis = molecular-graph isomorphism
    (replaces canonical SMILES). Not native yet (listed per result, never silently missing): logP (Crippen), stereo identity. A molecule the native parser rejects is
    reported with the parser's error in `rejected`, not dropped."""
    import subprocess
    binp = os.environ.get("OZONE_CHEM_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "chemistry"))
    text = open(path).read()
    if path.endswith(".sdf"): items = [("MolFile", blk.strip("\n") + "\n") for blk in text.split("$$$$") if blk.strip()]
    else: items = [("SMILES", l.split()[0]) for l in text.splitlines() if l.strip() and not l.lstrip().startswith("#")]
    out, rejected = [], []
    for k, (kind, data) in enumerate(items):
        act = {"action": {"type": "AnalyzeMolecule", "molecule": {kind: data}, "compute_properties": True, "find_functional_groups": True, "generate_3d": False}}
        p = subprocess.run([binp], input=json.dumps(act), capture_output=True, text=True, timeout=600)
        try: j = json.loads(p.stdout)
        except Exception: rejected.append({"index": k, "input": data[:200], "error": (p.stderr or p.stdout)[:300]}); continue
        if not j.get("success"): rejected.append({"index": k, "input": data[:200], "error": j.get("error")}); continue
        r = j.get("result") or {}; m = r if "atoms" in r else ((r.get("molecules") or [None])[0] or r.get("molecule"))
        if not m or "atoms" not in m: rejected.append({"index": k, "input": data[:200], "error": "native analysis returned no atoms"}); continue
        atoms = m["atoms"]; nh = lambda a: (a.get("implicit_hydrogens") or 0) + (a.get("explicit_hydrogens") or 0)
        rings = m.get("rings") or []
        out.append({"index": k, "input": data[:200] if kind == "SMILES" else f"molfile block {k}", "formula": m.get("formula"), "molecular_weight": m.get("molecular_weight"), "exact_mass": m.get("exact_mass"),
                    "rings": len(rings), "aromatic_rings": sum(1 for x in rings if x.get("is_aromatic")),
                    "h_bond_donors": sum(1 for a in atoms if a.get("element") in ("N", "O") and nh(a) > 0), "h_bond_acceptors": sum(1 for a in atoms if a.get("element") in ("N", "O")),
                    "rotatable_bonds": (m.get("properties") or {}).get("rotatable_bonds"), "functional_groups": m.get("functional_groups") or [], "identity_basis": "molecular-graph isomorphism (native)",
                    "not_native_yet": ["logp (Crippen)", "stereo identity"]})
    return {"molecules": out, "rejected": rejected, "total": len(items), "engine": "native chemistry pipeline (molparse)"}

def _noise(gray):
    """high-frequency noise std in FLAT areas: residual after a 5x5 Gaussian blur, measured only where the local gradient is small (the lowest-gradient 40 % of pixels)."""
    import cv2, numpy as np
    g = gray.astype("float32"); res = g - cv2.GaussianBlur(g, (5, 5), 1.2)
    gx = cv2.Sobel(cv2.GaussianBlur(g, (5, 5), 1.2), cv2.CV_32F, 1, 0); gy = cv2.Sobel(cv2.GaussianBlur(g, (5, 5), 1.2), cv2.CV_32F, 0, 1); mag = np.hypot(gx, gy)
    flat = mag <= np.quantile(mag, 0.4)
    return float(res[flat].std())

def vfx(path, plate=None):
    """path = the CG render (PNG with alpha preferred), plate = the live-action / background image."""
    import cv2, numpy as np
    r = cv2.imread(path, cv2.IMREAD_UNCHANGED)
    if r is None: raise ValueError("cannot read render")
    alpha = r[:, :, 3].astype("float32") / 255.0 if r.ndim == 3 and r.shape[2] == 4 else None
    rgb = r[:, :, :3]; out = {}
    if alpha is not None:
        # matte edge softness: for the pixels with 0.05 < alpha < 0.95 count them against the edge length (perimeter of alpha > 0.5): mean transition width in pixels
        edge = ((alpha > 0.05) & (alpha < 0.95)).sum(); solid = (alpha > 0.5).astype("uint8")
        cnts, _ = cv2.findContours(solid, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE); per = sum(cv2.arcLength(c, True) for c in cnts)
        out["matte"] = {"edge_pixels": int(edge), "perimeter_px": round(float(per), 1), "mean_edge_width_px": round(float(edge / per), 3) if per > 0 else None, "coverage": round(float(alpha.mean()), 4)}
    if plate:
        p = cv2.imread(plate)
        if p is None: raise ValueError("cannot read plate")
        mask = (alpha > 0.95) if alpha is not None else np.ones(rgb.shape[:2], bool)
        if p.shape[:2] != rgb.shape[:2]: p = cv2.resize(p, (rgb.shape[1], rgb.shape[0]))
        gr, gp = cv2.cvtColor(rgb, cv2.COLOR_BGR2GRAY), cv2.cvtColor(p, cv2.COLOR_BGR2GRAY)
        nr = _noise(np.where(mask, gr, gr)); npl = _noise(gp)
        out["grain"] = {"render_noise_std": round(nr, 3), "plate_noise_std": round(npl, 3), "ratio_render_over_plate": round(nr / npl, 3) if npl > 0 else None}
        # float input -> true CIELAB (L 0..100); the 8-bit path rescales L by 2.55 and would distort deltaE
        lr, lp = cv2.cvtColor(rgb.astype("float32") / 255.0, cv2.COLOR_BGR2LAB), cv2.cvtColor(p.astype("float32") / 255.0, cv2.COLOR_BGR2LAB)
        mr, mp = lr[mask].mean(0), lp.reshape(-1, 3).mean(0)
        out["colour"] = {"render_lab_mean": [round(float(x), 2) for x in mr], "plate_lab_mean": [round(float(x), 2) for x in mp], "delta_e_of_means": round(float(np.linalg.norm(mr - mp)), 2), "render_contrast_L": round(float(lr[mask][:, 0].std()), 2), "plate_contrast_L": round(float(lp[:, :, 0].std()), 2)}
    out["not_computed"] = ["motion-blur consistency (needs a frame sequence + motion vectors)", "spill / key quality (needs a green-screen plate with a known matte)", "camera-track solve error", "lighting direction match (use art_study on both)"]
    return out

def cinema(path):
    import subprocess, tempfile, numpy as np
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "craft-mcp")); sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "ears-mcp"))
    from studies import video as V
    import music_study as M
    r = V.study(path); fps = r["stream"]["fps"]; dur = r["stream"]["duration"]; trans = r.get("transitions") or [{"kind": "hard cut", "start_s": c, "end_s": c} for c in r["cut_times_s"]]
    bounds = [0.0] + [t["start_s"] for t in trans] + [dur]; lens = [b - a for a, b in zip(bounds, bounds[1:])]
    out = {"pacing": {"shots": len(lens), "transitions": len(trans), "average_shot_length_s": round(float(np.mean(lens)), 3), "shot_length_cv": round(float(np.std(lens) / np.mean(lens)), 3) if np.mean(lens) > 0 else 0.0,
                      "kinds": {k: sum(1 for t in trans if t["kind"] == k) for k in {t["kind"] for t in trans}}}}
    # per-shot composition + grading consistency from ArtStudy keyframes (image pipeline binary)
    exe = os.environ.get("OZONE_IMAGE_PIPELINE") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "image")
    keys = []
    if os.path.exists(exe):
        with tempfile.TemporaryDirectory() as td:
            for i, (a, b) in enumerate(zip(bounds, bounds[1:])):
                if i >= 60: break
                png = os.path.join(td, f"k{i}.png"); subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-ss", f"{(a + b) / 2:.3f}", "-i", path, "-frames:v", "1", "-y", png], capture_output=True, timeout=60)
                if os.path.exists(png):
                    q = subprocess.run([exe], input=json.dumps({"action": {"type": "ArtStudy", "image_data": {"FilePath": png}}}), capture_output=True, text=True, timeout=60)
                    try: k = json.loads(q.stdout)["result"]; keys.append({"shot": i + 1, "key": k["value"]["key"], "mean": k["value"]["mean"], "temperature": k["colour_temperature"]["relationship"], "warm_balance": k["colour_temperature"]["overall"], "focal_on_thirds": k["composition"]["on_a_thirds_point"], "light_side": k["light"]["side"]})
                    except Exception: pass
    if keys:
        wb = np.array([k["warm_balance"] for k in keys]); mean = np.array([k["mean"] for k in keys])
        out["composition_and_grade"] = {"keyframes": len(keys), "shots_with_focal_point_on_a_thirds_point": sum(1 for k in keys if k["focal_on_thirds"]), "warm_balance_std_across_shots": round(float(wb.std()), 4), "mean_luminance_std_across_shots": round(float(mean.std()), 4),
                                         "temperature_relationship_counts": {t: sum(1 for k in keys if k["temperature"] == t) for t in {k["temperature"] for k in keys}}, "value_key_counts": {t: sum(1 for k in keys if k["key"] == t) for t in {k["key"] for k in keys}}}
    # audio-visual sync: each transition vs the nearest audio onset
    try:
        a = M.load(path); mono = (a[0] + a[1]) / 2
        if np.abs(mono).max() > 1e-4:
            N2, H2 = 2048, 512; win = np.hanning(N2); prev = None; flux = []
            for s0 in range(0, max(1, len(mono) - N2), H2):
                seg = mono[s0:s0 + N2]; seg = np.pad(seg, (0, N2 - len(seg))) if len(seg) < N2 else seg; mg = np.abs(np.fft.rfft(seg * win))
                if prev is not None: flux.append(float(np.sum(np.maximum(mg - prev, 0))))
                prev = mg
            f = np.array(flux); thr = f.mean() + 1.5 * f.std(); onsets = [i * H2 / M.SR for i in range(1, len(f) - 1) if f[i] > thr and f[i] >= f[i - 1] and f[i] >= f[i + 1]]
            if onsets and trans:
                d = [min(abs(t["start_s"] - o) for o in onsets) for t in trans]
                # CHANCE BASELINE: with many onsets even random cut times sit close to one (found on the real Sintel trailer: 85 onsets in 52 s), so a small distance alone is not evidence of sync
                rng = np.random.default_rng(1); rnd = rng.uniform(0, dur, 400); chance = float(np.median([min(abs(t - o) for o in onsets) for t in rnd]))
                out["audio_visual_sync"] = {"transitions": len(trans), "audio_onsets": len(onsets), "median_distance_to_nearest_onset_s": round(float(np.median(d)), 3), "chance_median_distance_s": round(chance, 3),
                                            "closer_than_chance": bool(np.median(d) < 0.7 * chance), "within_0_1_s": sum(1 for x in d if x <= 0.1), "within_0_25_s": sum(1 for x in d if x <= 0.25)}
        else: out["audio_visual_sync"] = {"note": "no audio signal"}
    except Exception as e: out["audio_visual_sync"] = {"note": f"audio not analysed: {str(e)[:80]}"}
    out["not_computed"] = ["shot SIZE (wide / medium / close-up: needs people / subject detection)", "180-degree rule", "match-on-action", "J / L cuts", "camera movement TYPE per grouped shot (the raw study has it per raw shot)"]
    return out

TOOLS = {"scenes": scenes, "mesh_check": mesh_check, "geo": geo, "protein": protein, "chem": chem, "cinema": cinema, "vfx": vfx}
if __name__ == "__main__":
    print(json.dumps(TOOLS[sys.argv[1]](*sys.argv[2:4])))
