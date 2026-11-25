#!/usr/bin/env python3
"""W9 (written 2026-11-24, EDITED — not run): DECLARE the held-out evaluation split on the graph — whole SPEAKERS (never utterances of a trained-on speaker), chosen by a stable hash of the speaker name so it is
reproducible, ~10 % of the speakers per corpus, sizes stated. Fitters honour it through OZONE_EXCLUDE_SPEAKERS=<out file>; `stage_wer.py --heldout` evaluates ONLY on those speakers' recordings (all of them, no sampling).
This is an evaluation design, not a cap on training data: every other speaker's every recording is used. Usage: heldout_split.py <out.json> <graph_container_id> [...]"""
import hashlib, json, os, sys
GR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "graphs")
out = sys.argv[1]; args = sys.argv[2:]
whole = []   # Y6: containers whose EVERY speaker is held out (standard test sets: test-clean, test-other) — `--all-speakers-of <ids,...>`
if "--all-speakers-of" in args:
    i = args.index("--all-speakers-of"); whole = args[i + 1].split(","); args = args[:i] + args[i + 2:]
if "--annotate" in args: args = args[:args.index("--annotate")]
ids = args
spk = {}; nrec = {}
for gid in ids:
    g = json.load(open(f"{GR}/structured_{gid}.json")); N = {n["node_id"]: n for n in g["nodes"]}
    for e in g["edges"]:
        if e["edge_type"] == "Contains" and N[e["from_node"]]["node_type"] == "Speaker" and N[e["to_node"]]["node_type"] == "Recording":
            s = N[e["from_node"]]["name"]; spk[s] = True; nrec[s] = nrec.get(s, 0) + 1
held = sorted(s for s in spk if int(hashlib.sha256(s.encode()).hexdigest(), 16) % 10 == 0)
for gid in whole:
    g = json.load(open(f"{GR}/structured_{gid}.json")); held += [n["name"] for n in g["nodes"] if n["node_type"] == "Speaker"]
held = sorted(set(held))
json.dump(held, open(out, "w")); print(f"{len(held)} speakers held out ({len(whole)} whole-corpus container(s) + the hash split of the others): {out}")
if "--annotate" in sys.argv:   # H12 (EDITED 2026-11-25): held-out as a GRAPH FACT — write `<manifest>.split.jsonl` with a `split` field (heldout | train) on every row; graph_build then records Recording.split and fitters skip split == heldout by property
    for mp in sys.argv[sys.argv.index("--annotate") + 1:]:
        mp = os.path.expanduser(mp); hs = set(held)
        with open(mp.replace(".jsonl", ".split.jsonl"), "w") as fo:
            for l in open(mp):
                r = json.loads(l); r["split"] = "heldout" if r["speaker"] in hs else "train"; fo.write(json.dumps(r) + "\n")
        print("annotated", mp)
