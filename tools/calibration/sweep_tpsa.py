#!/usr/bin/env python3
"""TPSA of the chemistry pipeline against the 5,000 NCI structures with published (Ertl / Daylight) values shipped with RDKit (rdkit/Data/NCI/first_5k.tpsa.csv).
usage (repo root): ~/ozone-data/refenv/bin/python tools/calibration/sweep_tpsa.py"""
import collections, os, sys, subprocess, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rdkit
P = os.path.join(os.path.dirname(rdkit.__file__), "Data/NCI/first_5k.tpsa.csv")
rows = [l.rstrip().rsplit(",", 1) for l in open(P) if l.strip() and not l.startswith("#")]
ok = off = absent = unparsed = 0; why = collections.Counter(); worst = []
for smi, t in rows:
    p = subprocess.run(["target/pipelines/release/chemistry"], input=json.dumps({"action": {"type": "AnalyzeMolecule", "molecule": {"SMILES": smi}, "compute_properties": True, "find_functional_groups": False}}), capture_output=True, text=True)
    try: r = json.loads(p.stdout[p.stdout.find("{"):])
    except Exception: unparsed += 1; continue
    if not r.get("success"): unparsed += 1; continue
    a = r["analysis"]; m = a["molecules"][0]; v = (m.get("properties") or {}).get("tpsa")
    if v is None:
        absent += 1; note = next((n for n in (a.get("processing_notes") or []) + (m.get("notes") or []) if "tpsa not computed" in n), "no note"); why[note[:90]] += 1
    elif abs(v - float(t)) < 0.02: ok += 1
    else: off += 1; worst.append((smi, t, round(v, 2)))
print(f"structures {len(rows)} | equal to the published value {ok} | different {off} | absent (reason named) {absent} | not parsed {unparsed}")
print("absent because:", dict(why.most_common(5))); print("different:", worst[:6])
