#!/usr/bin/env python3
"""Auto-run analysis tools that CROSS-CHECK and ENRICH the graph extractors. Since 2026-11-25 every one runs a NATIVE pipeline action (the third-party Python libraries were removed — see docs/NON_NATIVE_PARSERS_AUDIT_2026-11-25.md); `cinema` still uses the own Python study (craft-mcp studies/video.py) — to be ported:
  scenes      NATIVE video MeasureFile (every frame; ffmpeg decoder labelled; clip-derived threshold) — PySceneDetect removed
  mesh_check  NATIVE 3D StudyMesh: watertight, winding, Euler number, genus, volume, bodies, surface area (convex-hull ratio native since 2026-11-25) — trimesh removed
  geo         NATIVE geospatial GeoStudy: validity (with reason), WGS84 area (authalic) + Vincenty perimeter, centroid — every feature (pyproj/shapely removed)
  protein     NATIVE proteomics pipeline SequenceProperties (ported ProtParam methods; instability index listed not_native_yet)
  cinema      cinematography measurements of a video: pacing (grouped transitions, average shot length, rhythm), per-shot composition + grading consistency (ArtStudy keyframes), audio-visual sync
              (distance from each transition to the nearest audio onset)
  vfx         NATIVE image VisionStudy: matte edge width, grain vs plate, CIELAB match — OpenCV removed
  chem        NATIVE chemistry pipeline over every molecule (SSSR rings, Lipinski counts, functional groups, graph identity) — RDKit removed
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
        out.append({"name": m["name"], "vertices": m["vertices"], "faces": m["faces"], "watertight": w.get("closed", m["closed"]), "winding_consistent": m["oriented"], "euler_number": m.get("euler_number"), "bodies": m.get("components"), "genus": m.get("genus"), "volume": m.get("volume"), "surface_area": m.get("surface_area"), "convex_hull_volume_ratio": m.get("convex_hull_volume_ratio"), "not_computed": m.get("not_computed")})
    r = out[0] if len(out) == 1 else {"meshes": out}
    if len(out) == 1: r["watertight"] = out[0]["watertight"]
    return r

def geo(path):
    """NATIVE (2026-11-25): the geospatial pipeline's `GeoStudy` over EVERY feature (the old path stopped at 3000) — WGS84 area (authalic sphere), Vincenty perimeter /
    length, shapely-style validity with the reason, planar centroid. pyproj and shapely removed."""
    import subprocess
    binp = os.environ.get("OZONE_GEO_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "geospatial"))
    p = subprocess.run([binp], input=json.dumps({"action": {"type": "GeoStudy", "file_path": os.path.abspath(path)}}), capture_output=True, text=True, timeout=86400)
    j = json.loads(p.stdout)
    if not j.get("success"): raise RuntimeError(f"native GeoStudy failed: {j.get('error')}")
    return j["geo_study"]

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
                    "not_native_yet": ["logp (Crippen)", "double-bond stereo identity (tetrahedral is native)"]})
    return {"molecules": out, "rejected": rejected, "total": len(items), "engine": "native chemistry pipeline (molparse)"}

def vfx(path, plate=None):
    """NATIVE (2026-11-25): the image pipeline's VisionStudy `vfx` — alpha-matte edge width (4-neighbour boundary length), grain (residual std over the flattest 40 %),
    CIELAB means vs the plate. OpenCV removed; the native path does not resample a plate of a different size (it says so)."""
    import subprocess
    binp = os.environ.get("OZONE_IMAGE_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "image"))
    act = {"type": "VisionStudy", "path": os.path.abspath(path), "vfx": True, **({"plate": os.path.abspath(plate)} if plate else {})}
    p = subprocess.run([binp], input=json.dumps({"action": act}), capture_output=True, text=True, timeout=86400); j = json.loads(p.stdout)
    if not j.get("success"): raise RuntimeError(f"native VisionStudy failed: {j.get('error')}")
    out = dict(j["result"].get("vfx") or {})
    out["not_computed"] = ["motion-blur consistency (needs a frame sequence + motion vectors)", "spill / key quality (needs a green-screen plate with a known matte)", "camera-track solve error", "lighting direction match (use art_study)"]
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
