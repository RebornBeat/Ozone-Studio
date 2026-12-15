#!/usr/bin/env python3
"""Wildman-Crippen logP and molar refractivity of the chemistry pipeline against RDKit's Crippen.MolLogP / MolMR on the 5,000 NCI structures that ship with RDKit.
Reports how many equal (within 0.002), how many differ and by how much, and what the notes say where a value is absent.
usage (repo root, after the chemistry pipeline is rebuilt): ~/ozone-data/refenv/bin/python tools/calibration/sweep_crippen.py"""
import collections, json, os, subprocess, rdkit
from rdkit import Chem, RDLogger
from rdkit.Chem import Crippen
RDLogger.DisableLog("rdApp.*")
P = os.path.join(os.path.dirname(rdkit.__file__), "Data/NCI/first_5k.tpsa.csv")
rows = [l.rstrip().rsplit(",", 1)[0] for l in open(P) if l.strip() and not l.startswith("#")]
ok = off = absent = unparsed = 0; worst = []; why = collections.Counter()
for smi in rows:
    m = Chem.MolFromSmiles(smi)
    if m is None: continue
    want = (Crippen.MolLogP(m), Crippen.MolMR(m))
    p = subprocess.run(["target/pipelines/release/chemistry"], input=json.dumps({"action": {"type": "AnalyzeMolecule", "molecule": {"SMILES": smi}, "compute_properties": True, "find_functional_groups": False}}), capture_output=True, text=True)
    try: r = json.loads(p.stdout[p.stdout.find("{"):])
    except Exception: unparsed += 1; continue
    if not r.get("success"): unparsed += 1; continue
    mol = r["analysis"]["molecules"][0]; pr = mol.get("properties") or {}
    lp, mr = pr.get("log_p"), pr.get("molar_refractivity")
    if lp is None or mr is None:
        absent += 1; why[next((n[:80] for n in (r["analysis"].get("processing_notes") or []) + (mol.get("notes") or []) if "log_p" in n or "Crippen" in n), "no note")] += 1
    elif abs(lp - want[0]) < 0.002 and abs(mr - want[1]) < 0.002: ok += 1
    else: off += 1; worst.append((round(abs(lp - want[0]) + abs(mr - want[1]), 3), smi[:60], round(lp, 3), round(want[0], 3), round(mr, 3), round(want[1], 3)))
worst.sort(reverse=True)
print(f"structures {len(rows)} | equal to RDKit {ok} | different {off} | absent (reason named) {absent} | not parsed {unparsed}")
print("absent because:", dict(why.most_common(4))); print("largest differences (|dlogP|+|dMR|, smiles, ours logP, RDKit logP, ours MR, RDKit MR):", worst[:6])
