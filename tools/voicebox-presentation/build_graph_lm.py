#!/usr/bin/env python3
"""A1 (written 2026-11-25, EDITED — not run): the recogniser's LANGUAGE MODEL counted from the GRAPH. For every graphed speech-corpus container: every Recording's
transcript (the Recording node's `transcript`), tokenised exactly as the evaluation does (lower-case, letters/digits/apostrophe), counted into unigrams and bigrams
(<s> and </s> marked). Held-out speakers (OZONE_EXCLUDE_SPEAKERS) and `split` heldout/reference recordings are EXCLUDED — a recogniser evaluated on held-out speech
must not have counted that speech's text. No cap: every recording of every container given. Output JSON {unigram, bigram, total, source} (= recognize::Lm).
Usage: build_graph_lm.py <out_lm.json> <graph_container_id> [...]"""
import collections, json, os, re, sys
GR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "graphs")
def main(a):
    out, ids = a[0], a[1:]; ex = set(json.load(open(os.environ["OZONE_EXCLUDE_SPEAKERS"]))) if os.environ.get("OZONE_EXCLUDE_SPEAKERS") else set()
    uni, bi, total, recs, skipped = collections.Counter(), collections.defaultdict(collections.Counter), 0, 0, 0
    for gid in ids:
        g = json.load(open(f"{GR}/structured_{gid}.json")); N = {n["node_id"]: n for n in g["nodes"]}
        spk = {e["to_node"]: N[e["from_node"]]["name"] for e in g["edges"] if e["edge_type"] == "Contains" and N[e["from_node"]]["node_type"] == "Speaker"}
        for n in g["nodes"]:
            if n["node_type"] != "Recording": continue
            p = n.get("properties", {})
            if spk.get(n["node_id"]) in ex or p.get("split") in ("heldout", "reference"): skipped += 1; continue
            toks = ["<s>"] + re.findall(r"[a-z0-9']+", (p.get("transcript") or "").lower()) + ["</s>"]
            if len(toks) <= 2: continue
            recs += 1
            for w in toks[1:-1]: uni[w] += 1; total += 1
            for v, w in zip(toks, toks[1:]): bi[v][w] += 1
    json.dump({"unigram": uni, "bigram": {k: dict(v) for k, v in bi.items()}, "total": total, "source": f"graph:{','.join(ids)} ({recs} recordings; {skipped} held-out/reference excluded)"}, open(out, "w"))
    print(recs, "recordings,", total, "words,", len(uni), "types; excluded", skipped)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 3 else print(__doc__)
