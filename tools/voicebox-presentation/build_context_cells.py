#!/usr/bin/env python3
"""H3 (written 2026-11-25, EDITED — not run): MATERIALISE CONTEXT CELLS from the aligned graph. A cell = (phone, left class, right class, stress, word position, phrase-final, speaker class); one cell holds the count, the duration distribution (mean, variance, median, 800-bin histogram) and the ids of EVERY recording that contributed (no cap) — so a fit is a graph aggregation, a thin cell is visible
(H19), and a profile can point at the cells it was fitted from. Map–reduce over containers (fanout.py) with mergeable sketches; output = cell JSONL files split by phone group so each becomes one graph under the recorder's size; then `graph_build modality=context_cells` per file (graph-mcp).
Usage: build_context_cells.py <phones_cache.json> <sexmap.json> <out_dir> <graph_container_id> [...]   (held-out excluded as everywhere)"""
import collections, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sketch import Sk
GR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "graphs")
CLS = {**{p: "vowel" for p in "IY IH EH AE AA AO UH UW AH ER EY AY AW OW OY".split()}, **{p: "stop" for p in "P B T D K G".split()}, **{p: "affricate" for p in "CH JH".split()}, **{p: "fricative" for p in "S Z SH ZH F V TH DH HH".split()}, **{p: "nasal" for p in "M N NG".split()}, **{p: "liquid" for p in "L R".split()}, **{p: "glide" for p in "W Y".split()}}
def worker(cid):
    cache = json.load(open(os.environ["OZONE_FIT_CACHE"])); sexmap = json.load(open(os.environ["OZONE_FIT_SEXMAP"]))
    ex = set(json.load(open(os.environ["OZONE_EXCLUDE_SPEAKERS"]))) if os.environ.get("OZONE_EXCLUDE_SPEAKERS") else set()
    g = json.load(open(f"{GR}/structured_{cid}.json")); N = {n["node_id"]: n for n in g["nodes"]}
    rec_ph = collections.defaultdict(list); wp = collections.defaultdict(list); spk = {}
    for e in g["edges"]:
        if e["edge_type"] != "Contains": continue
        a, b = N[e["from_node"]], N[e["to_node"]]
        if a["node_type"] == "Recording" and b["node_type"] == "Phone": rec_ph[e["from_node"]].append(b)
        elif a["node_type"] == "Word" and b["node_type"] == "Phone": wp[e["from_node"]].append(b)
        elif a["node_type"] == "Speaker" and b["node_type"] == "Recording": spk[e["to_node"]] = a["name"]
    pw = {}
    for w, pl in wp.items():
        pl.sort(key=lambda n: n["properties"]["index"]); lex = cache.get((N[w]["name"] or "").strip(".,;:!?\"'()-").lower(), "").split()
        for i, p in enumerate(pl): pw[p["node_id"]] = (i, len(pl), lex[i] if len(lex) == len(pl) else None)
    cells = {}
    for rid, ps in rec_ph.items():
        s = spk.get(rid)
        if s in ex or N[rid]["properties"].get("split") in ("heldout", "reference"): continue   # K10: reference voices are never training data
        sex = sexmap.get(s, "unknown"); ps.sort(key=lambda n: n["properties"]["index"]); rname = N[rid]["name"]
        for k, p in enumerate(ps):
            if p["name"] == "SIL": continue
            nx = ps[k + 1] if k + 1 < len(ps) else None; pv = ps[k - 1] if k else None; w = pw.get(p["node_id"]); lx = w[2] if w else None
            stress = int(lx[-1]) if lx and lx[-1].isdigit() else -1
            wpos = "single" if (w and w[1] == 1) else ("initial" if (w and w[0] == 0) else ("final" if (w and w[0] == w[1] - 1) else ("medial" if w else "na")))
            pfin = nx is None or (nx["name"] == "SIL" and nx["properties"]["duration_ms"] >= 100)
            key = "|".join([p["name"], "sil" if (pv is None or pv["name"] == "SIL") else CLS.get(pv["name"], "other"), "sil" if (nx is None or nx["name"] == "SIL") else CLS.get(nx["name"], "other"), str(stress), wpos, "1" if pfin else "0", sex])
            c = cells.setdefault(key, {"dur": Sk(0, 800, 800), "recs": []})
            c["dur"].add(p["properties"]["duration_ms"])
            if not c["recs"] or c["recs"][-1] != rname: c["recs"].append(rname)
    return {"cells": cells}
def merge(a, b):
    a.setdefault("cells", {})
    for k, v in b.get("cells", {}).items():
        if k not in a["cells"]: a["cells"][k] = v
        else: a["cells"][k]["dur"].merge(v["dur"]); a["cells"][k]["recs"] = sorted(set(a["cells"][k]["recs"]) | set(v["recs"]))
    return a
def main(a):
    os.environ["OZONE_FIT_CACHE"] = os.path.abspath(os.path.expanduser(a[0])); os.environ["OZONE_FIT_SEXMAP"] = os.path.abspath(os.path.expanduser(a[1])); out = os.path.expanduser(a[2]); ids = [int(x) for x in a[3:]]
    os.makedirs(out, exist_ok=True); import fanout
    # a worker returns Sk objects inside plain dicts/lists — fanout serialises Sk; lists of recording names are plain JSON
    merged = fanout.run("context_cells_" + os.path.basename(out.rstrip("/")), ids, worker, workers=int(os.environ.get("OZONE_FIT_WORKERS", "4")), reduce=merge)
    groups = collections.defaultdict(list)
    for key, c in merged["cells"].items():
        ph = key.split("|")[0]; groups["vowels" if ph in CLS and CLS[ph] == "vowel" else ("stops_aff" if CLS.get(ph) in ("stop", "affricate") else "other_consonants")].append(key)
    n_files = 0
    for gname, keys in groups.items():
        for part in range(0, len(keys), 20000):
            fn = f"{out}/cells_{gname}_{part // 20000:02d}.jsonl"
            with open(fn, "w") as fo:
                for key in keys[part:part + 20000]:
                    c = merged["cells"][key]; ph, lc, rc, stress, wpos, pfin, sex = key.split("|"); d = c["dur"]
                    fo.write(json.dumps({"key": key, "phone": ph, "left_class": lc, "right_class": rc, "stress": int(stress), "word_pos": wpos, "phrase_final": pfin == "1", "speaker_class": sex, "n": d.n, "dur_mean_ms": d.mean(), "dur_var": d.var(), "dur_median_ms": d.median(), "dur_hist_800": d.c, "recordings": c["recs"]}) + "\n")
            n_files += 1; print(fn, len(keys[part:part + 20000]), "cells")
    print(len(merged["cells"]), "cells in", n_files, "files — next: graph_build modality=context_cells per file")
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 5 else print(__doc__)
