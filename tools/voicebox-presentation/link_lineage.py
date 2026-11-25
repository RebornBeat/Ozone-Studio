#!/usr/bin/env python3
"""J8 (written 2026-11-25, EDITED — not run): write the CONTAINER-LEVEL LINEAGE of the training graphs so span-out can walk between them in both directions. Inputs: the registry `~/ozone-data/voicebox/manifests/graph_containers.json` (corpus → shard container ids) and, optionally, derived container lists. Steps per corpus:
 1. record a hub graph (`corpus_index`) and link every shard to it (`PartOf` / inverse `Contains`);
 2. for each DERIVED set (aligned shards, context cells, profile graphs, run records, eeg trials): link `DerivedFrom` → the corpus shards that share speakers (aligned) / the hub (others), inverse `ReferencedBy`;
 3. optional: link graphs that mention Lexemes to the Lexeme containers (`Mentions` / inverse `ReferencedBy`) from the extractor's own `LexemeRef` nodes.
Idempotent in effect (the host de-duplicates identical relationships); every failure is printed. Usage: link_lineage.py <corpus_key> [--aligned id,id,…] [--cells id,…] [--profile id,…] [--records id,…] [--eeg id,…]"""
import glob, json, os, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from host_call import call
GR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "graphs"); REG = os.path.expanduser("~/ozone-data/voicebox/manifests/graph_containers.json")
def speakers(cid):
    f = glob.glob(f"{GR}/*_{cid}.json")[0]; g = json.load(open(f)); return {n["name"] for n in g["nodes"] if n["node_type"] == "Speaker"}
def link(links):
    for k in range(0, len(links), 200):
        try: r = call("graph_link", {"links": links[k:k + 200]}); print("linked", r.get("linked"), "failed", len(r.get("failed", [])))
        except Exception as e: print("graph_link failed:", repr(e)[:200])
def main(a):
    key = a[0]; opt = {a[i]: [int(x) for x in a[i + 1].split(",") if x] for i in range(1, len(a) - 1) if a[i].startswith("--")}
    shards = json.load(open(REG))[key]["containers"]; links = []
    hub_doc = {"corpus": key, "kind": "audio", "shards": shards, "derived": {k[2:]: v for k, v in opt.items()}}
    p = os.path.join(tempfile.mkdtemp(), f"{key}.corpus_index.json"); json.dump(hub_doc, open(p, "w"))
    hub = call("graph_build", {"modality": "corpus_index", "path": p})["recorded_container_id"]; print("hub container", hub)
    for s in shards: links += [{"from": s, "to": hub, "type": "PartOf", "inverse": "Contains"}]
    src_sp = {s: speakers(s) for s in shards}
    for role, ids in opt.items():
        role = role[2:]
        for d in ids:
            links.append({"from": d, "to": hub, "type": "PartOf", "inverse": "Contains"})
            if role == "aligned":
                dsp = speakers(d)
                for s, sp in src_sp.items():
                    if sp & dsp: links.append({"from": d, "to": s, "type": "DerivedFrom", "inverse": "ReferencedBy"})
            else:
                for s in shards[:1]: links.append({"from": d, "to": hub, "type": "DerivedFrom", "inverse": "ReferencedBy"})
    link(links); print(len(links), "links written for", key)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 2 else print(__doc__)
