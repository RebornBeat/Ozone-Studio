#!/usr/bin/env python3
"""I1 (written 2026-11-25, EDITED — not run): build the COMPOUND identity hub. Scans EVERY recorded graph file (zsei_data/graphs) for nodes carrying a SMILES notation
(chemistry Molecule nodes, proteomics Ligand nodes, any node with a `smiles` field or property) — no cap; sends them to the chemistry pipeline's native `IdentityKeys`
(groups confirmed by graph isomorphism; undecided and unparsable reported); writes the hub JSON and records it through graph-mcp (`identity_hub`); then links every
source graph container to the hub container (`graph_link`: source —Mentions→ hub, inverse ReferencedBy). Names (drug names, ligand names) are kept as alternates on
the member refs; a name-only match between different notations is NEVER an identity (that is a judgement → review).
Usage: build_identity_hub.py <out_hub.json>"""
import glob, json, os, subprocess, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from host_call import call
GR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "graphs")
CB = os.environ.get("OZONE_CHEM_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "chemistry"))
def main(a):
    out = a[0]; items, sources, names = [], [], {}
    for f in sorted(glob.glob(os.path.join(GR, "*.json"))):
        try: g = json.load(open(f))
        except Exception: continue
        cid = os.path.basename(f).rsplit("_", 1)[-1].split(".")[0]; hit = False
        for n in g.get("nodes", []):
            sm = n.get("smiles") or (n.get("properties") or {}).get("smiles") or (n.get("properties") or {}).get("ligand_smiles")
            if isinstance(sm, str) and sm.strip():
                iid = f"{cid}:{n.get('node_id')}"; items.append([iid, sm.strip()]); hit = True
                nm = n.get("label") or n.get("name") or (n.get("properties") or {}).get("ligand_name")
                if nm: names[iid] = nm
        if hit: sources.append(int(cid) if cid.isdigit() else cid)
    if not items: print("no SMILES-bearing nodes in the recorded graphs"); return
    j = json.loads(subprocess.run([CB], input=json.dumps({"action": {"type": "IdentityKeys", "items": items}}), capture_output=True, text=True, timeout=86400).stdout)
    if not j.get("success"): raise SystemExit(f"IdentityKeys failed: {j.get('error')}")
    r = j["result"]
    for grp in r["groups"]:
        for m in grp["members"]:
            if m["id"] in names: m["names"] = [names[m["id"]]]
    doc = {"domain": "compound", "groups": r["groups"], "undecided_pairs": r["undecided_pairs"], "rejected": r["rejected"], "sources": sources}
    json.dump(doc, open(out, "w"))
    hub = call("graph_build", {"modality": "identity_hub", "path": os.path.abspath(out)})["recorded_container_id"]
    links = [{"from": s, "to": hub, "type": "Mentions", "inverse": "ReferencedBy"} for s in sources if isinstance(s, int)]
    for k in range(0, len(links), 200): call("graph_link", {"links": links[k:k + 200]})
    from identity_index import update_index; update_index("compound", hub, r["groups"])   # I9
    print(len(items), "notations →", len(r["groups"]), "identities;", len(r["rejected"]), "unresolved;", len(r["undecided_pairs"]), "undecided; hub container", hub)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 2 else print(__doc__)
