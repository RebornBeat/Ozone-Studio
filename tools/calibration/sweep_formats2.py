#!/usr/bin/env python3
"""Mass-spectrum and tree readers against pyteomics / Biopython. usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_formats2.py"""
import collections, glob, os, sys, json, warnings
warnings.filterwarnings("ignore")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
from pyteomics import mzml, mgf
from Bio import Phylo
F = f"{R}/formats/"
def row(name, k, mine, ref): print(f"{name:34} {k:22} {'MATCH ' if mine == ref else 'DIFFERS'} ours={str(mine)[:70]} ref={str(ref)[:70]}")
def mass(p, fmt):
    r = run("proteomics", {"type": "AnalyzeMassSpec", "data": {"file_path": p, "format": fmt, "experiment_type": "DataDependentAcquisition", "instrument": None, "enzyme": "Trypsin", "missed_cleavages": 0, "precursor_mass_tolerance_ppm": 10.0, "fragment_mass_tolerance_da": 0.5, "variable_mods": [], "fixed_mods": []}, "quantification_method": "LabelFree_LFQ", "fdr_threshold": 0.01})
    return r

for p in sorted(glob.glob(F + "*.mzML")):
    name = os.path.basename(p)
    r = mass(p, "mzML")
    try:
        with mzml.MzML(p, use_index=False) as it: S = list(it)
    except Exception as e: print(name, "reference cannot read:", e); continue
    if not r.get("success"): print(name, "ours:", r.get("error"), "| reference spectra", len(S)); continue
    q = r["query_result"]
    row(name, "spectra", q["spectra"], len(S))
    row(name, "by MS level", {str(k): v for k, v in q["spectra_by_ms_level"].items()}, {str(k): v for k, v in collections.Counter(s.get("ms level") for s in S).items()})
    row(name, "peaks declared", q["array_points_declared"], sum(len(s.get("m/z array", [])) for s in S))
    rt = [float(s["scanList"]["scan"][0]["scan start time"]) * (60 if getattr(s["scanList"]["scan"][0]["scan start time"], "unit_info", "") == "minute" else 1) for s in S if s.get("scanList", {}).get("scan") and "scan start time" in s["scanList"]["scan"][0]]
    got = q.get("retention_time_s_range")
    row(name, "retention range s", [round(x, 2) for x in got] if got else None, [round(min(rt), 2), round(max(rt), 2)] if rt else None)
for p in sorted(glob.glob(F + "*.mgf")):
    name = os.path.basename(p); r = mass(p, "MGF")
    with mgf.MGF(p) as it: S = list(it)
    if not r.get("success"): print(name, "ours:", r.get("error")); continue
    q = r["query_result"]
    row(name, "spectra", q["spectra"], len(S))
    print(name, "summary", json.dumps(q)[:300])
for p in sorted(glob.glob(F + "*.nwk")) + glob.glob(f"{R}/bio/*.nwk"):
    name = os.path.basename(p); t = Phylo.read(p, "newick")
    r = run("dna", {"type": "ReadNewick", "path": p})
    if not r.get("success"): print(name, r.get("error")); continue
    q = r.get("result") or r.get("query_result"); q = q.get("Json", q) if isinstance(q, dict) else q
    trees = q.get("trees") or []
    tree = trees[0] if trees else {}
    nodes = tree.get("nodes") or []
    if not nodes: print(name, "keys", list(q)[:12], "tree keys", list(tree)[:12]); continue
    row(name, "nodes", len(nodes), len(list(t.find_clades())))
    norm = lambda x: (x or "").replace("_", " ")   # an unquoted underscore stands for a space
    leaves = sorted(norm(n.get("name") or n.get("label")) for n in nodes if n.get("is_leaf", not n.get("children")))
    want = sorted(norm(c.name) for c in t.get_terminals())
    row(name, "leaf names", leaves == want, True)
    if leaves != want: print("   only ours", sorted(set(leaves) - set(want))[:4], "only ref", sorted(set(want) - set(leaves))[:4])
