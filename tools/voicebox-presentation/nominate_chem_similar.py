#!/usr/bin/env python3
"""SimilarTo NOMINATOR for chemistry (written 2026-11-26, EDITED, not run). Scans every recorded graph (no cap) for nodes carrying a SMILES notation, asks the chemistry
pipeline's native `SimilarityNeighbours` for each molecule's k nearest others (Tanimoto on the native circular fingerprint; ties kept), and writes one CANDIDATE row per
unordered pair for judge_relationships.py. The score is EVIDENCE for the judge, never an edge. No threshold: k is the stated breadth of the search.
Usage: nominate_chem_similar.py <candidates.jsonl> [--k 3] [--graphs DIR]"""
import glob, json, os, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
GR = os.path.join(HERE, "..", "..", "zsei_data", "graphs")
CB = os.environ.get("OZONE_CHEM_BIN", os.path.join(HERE, "..", "..", "target", "pipelines", "release", "chemistry"))
def main(a):
    out = a[0]; k = int(a[a.index("--k") + 1]) if "--k" in a else 3; gdir = a[a.index("--graphs") + 1] if "--graphs" in a else GR
    items, where = [], {}
    for f in sorted(glob.glob(os.path.join(gdir, "*.json"))):
        try: g = json.load(open(f))
        except Exception: continue
        cid = os.path.basename(f).rsplit("_", 1)[-1].split(".")[0]
        for n in g.get("nodes", []):
            pr = n.get("properties") or {}; sm = n.get("smiles") or pr.get("smiles") or pr.get("ligand_smiles")
            if isinstance(sm, str) and sm.strip():
                iid = f"{cid}:{n.get('node_id')}"; items.append([iid, sm.strip()]); where[iid] = {"graph": int(cid) if cid.isdigit() else cid, "graph_file": os.path.basename(f), "modality": g.get("modality"), "node": n}
    if len(items) < 2: print("fewer than two SMILES-bearing nodes — nothing to nominate"); return
    j = json.loads(subprocess.run([CB], input=json.dumps({"action": {"type": "SimilarityNeighbours", "items": items, "k": k}}), capture_output=True, text=True, timeout=86400).stdout)
    if not j.get("success"): raise SystemExit(f"SimilarityNeighbours failed: {j.get('error')}")
    seen, rows = set(), 0
    with open(out, "w") as fo:
        for it in j["result"]["items"]:
            for nb in it["neighbours"]:
                pair = tuple(sorted((it["id"], nb["id"])))
                if pair in seen: continue
                seen.add(pair); A, B = where[pair[0]], where[pair[1]]
                fo.write(json.dumps({"type": "SimilarTo", "modality": "chemistry", "a": {"graph": A["graph"], "graph_file": A["graph_file"], "node_id": A["node"].get("node_id"), "record": A["node"]},
                                     "b": {"graph": B["graph"], "graph_file": B["graph_file"], "node_id": B["node"].get("node_id"), "record": B["node"]},
                                     "nominated_by": {"measure": "tanimoto (native circular fingerprint r2)", "value": nb["tanimoto"], "k": k}}) + "\n"); rows += 1
    print(len(items), "molecules →", rows, "candidate pairs;", len(j["result"]["rejected"]), "rejected →", out)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 2 else print(__doc__)
