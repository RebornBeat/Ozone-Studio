#!/usr/bin/env python3
"""Y7 (written 2026-11-25, EDITED — not run): graph a corpus manifest in CHUNKS and recover container ids from the graph itself. The 38-shard `train-clean-100` call recorded every shard but its response was lost (size/timeout);
here a manifest is split by WHOLE speakers into chunks of at most --speakers-per-call (default 40) and each chunk is one `graph_build` call, so no single call is large; after each call the registry (`~/ozone-data/voicebox/manifests/graph_containers.json`)
is updated from the graph directory (subject names `<manifest-stem>.shard-NNN.jsonl`) rather than from the response, so a lost response loses nothing. Every row is kept; nothing is sampled.
Usage: graph_corpus.py <manifest.jsonl> <registry_key> [--speakers-per-call 40] | graph_corpus.py recover <registry_key> <manifest_stem>"""
import collections, json, os, re, sys, glob, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
GR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "graphs"); REG = os.path.expanduser("~/ozone-data/voicebox/manifests/graph_containers.json")
def recover(key, stem):
    ids = {}
    for f in glob.glob(f"{GR}/structured_*.json"):
        with open(f) as fh: head = fh.read(600)
        m = re.search(r'"subject":\s*"([^"]+)"', head)
        if m and m.group(1).startswith(stem + "."): ids[int(re.search(r"structured_(\d+)", f).group(1))] = m.group(1)
    ordered = sorted(ids); nrec = 0; spk = set()
    for g in ordered:
        d = json.load(open(f"{GR}/structured_{g}.json")); nrec += sum(1 for n in d["nodes"] if n["node_type"] == "Recording"); spk |= {n["name"] for n in d["nodes"] if n["node_type"] == "Speaker"}
    reg = json.load(open(REG)) if os.path.exists(REG) else {}
    reg[key] = {"containers": ordered, "shards": len(ordered), "recordings": nrec, "speakers": len(spk)}; json.dump(reg, open(REG, "w")); return reg[key]
def main(a):
    if a[0] == "recover": print(json.dumps(recover(a[1], a[2]))); return
    from host_call import call
    manifest, key = os.path.expanduser(a[0]), a[1]; per = int(a[a.index("--speakers-per-call") + 1]) if "--speakers-per-call" in a else 40
    rows = [json.loads(l) for l in open(manifest) if l.strip()]; by = collections.OrderedDict()
    for r in rows: by.setdefault(r.get("speaker"), []).append(r)
    spk = list(by); stem = os.path.splitext(os.path.basename(manifest))[0]; tmpd = tempfile.mkdtemp(prefix="gcorp_")
    for k in range(0, len(spk), per):
        chunk = [r for s in spk[k:k + per] for r in by[s]]; p = os.path.join(tmpd, f"{stem}.part-{k // per:03d}.jsonl")
        open(p, "w").write("\n".join(json.dumps(r) for r in chunk) + "\n")
        try: call("graph_build", {"modality": "speech_corpus", "path": p})
        except Exception as e: print("response lost/failed for chunk", k // per, repr(e)[:120], "— recovering from the graph", flush=True)
        print("registry:", json.dumps(recover(key, stem)), flush=True)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 3 else print(__doc__)
