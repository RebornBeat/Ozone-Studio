#!/usr/bin/env python3
"""W4 data side (written 2026-11-24, EDITED — not run): fit the PAUSE MODEL and rate/range references from the aligned corpus ON THE GRAPH — every word gap of every aligned recording (no sampling).
hazard[k-1] = P(the gap after a word is a pause (silence slot >= 100 ms) | k words since the last pause or the utterance start), k = 1..K (K+ pooled in the last bin); pause_len_ms = p10/p50/p90 of those pauses;
rate_ph_per_s = per-speaker phones per second of SPEECH time (silence slots excluded), p10/p50/p90 over speakers; counts are kept. Written as the `timing` section merged into the profile baseline file
(`<data_dir>/voice/baselines/<profile>.json`) with `--install`; otherwise only to the output path. Honours OZONE_EXCLUDE_SPEAKERS=<json list file> (declared held-out speakers are never fitted on).
Usage: fit_variation.py <out.json> <graph_container_id> [...] [--install [--profile ozone-default]]"""
import collections, json, os, statistics as st, sys
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."); GR = os.path.join(ROOT, "zsei_data", "graphs"); K = 12; PAUSE_MS = 100
def recs(ids):
    ex = set(json.load(open(os.environ["OZONE_EXCLUDE_SPEAKERS"]))) if os.environ.get("OZONE_EXCLUDE_SPEAKERS") else set()
    for gid in ids:
        g = json.load(open(f"{GR}/structured_{gid}.json")); N = {n["node_id"]: n for n in g["nodes"]}
        ph = collections.defaultdict(list); spk = {}
        for e in g["edges"]:
            if e["edge_type"] != "Contains": continue
            a, b = N[e["from_node"]], N[e["to_node"]]
            if a["node_type"] == "Recording" and b["node_type"] == "Phone": ph[e["from_node"]].append(b)
            elif a["node_type"] == "Speaker" and b["node_type"] == "Recording": spk[e["to_node"]] = a["name"]
        for rid, pl in ph.items():
            if spk.get(rid) in ex: continue
            pl.sort(key=lambda n: n["properties"]["index"]); yield spk.get(rid, "unknown"), pl
def main(a):
    install = "--install" in a; profile = a[a.index("--profile") + 1] if "--profile" in a else "ozone-default"
    a = [x for i, x in enumerate(a) if x not in ("--install", "--profile") and not (i and a[i - 1] == "--profile")]
    out, ids = a[0], a[1:]
    gaps = collections.Counter(); pauses_at = collections.Counter(); lens = []; spk_speech = collections.defaultdict(float); spk_ph = collections.Counter(); n_rec = 0
    for spk, pl in recs(ids):
        n_rec += 1; since = 0
        for i, p in enumerate(pl):
            L = p["properties"]["duration_ms"]
            if p["name"] != "SIL": spk_speech[spk] += L / 1000.0; spk_ph[spk] += 1; continue
            if i == 0 or i == len(pl) - 1: continue            # utterance edges are not word gaps
            since += 1; k = min(since, K); gaps[k] += 1
            if L >= PAUSE_MS: pauses_at[k] += 1; lens.append(L); since = 0
    q = lambda v, p: sorted(v)[int(p * (len(v) - 1))]
    rates = [spk_ph[s] / spk_speech[s] for s in spk_speech if spk_speech[s] > 5.0]
    res = {"profile": profile, "recordings": n_rec, "word_gaps": sum(gaps.values()), "pauses": len(lens), "speakers": len(spk_speech),
           "pause_hazard_by_words_since": [round(pauses_at[k] / gaps[k], 4) if gaps[k] else 0.0 for k in range(1, K + 1)], "hazard_n": [gaps[k] for k in range(1, K + 1)],
           "pause_len_ms": {"p10": q(lens, .1), "p50": q(lens, .5), "p90": q(lens, .9), "n": len(lens)},
           "rate_ph_per_s": {"p10": round(q(rates, .1), 2), "p50": round(q(rates, .5), 2), "p90": round(q(rates, .9), 2), "speakers": len(rates)},
           "method": "every aligned word gap on the graph (own aligner, real speech); gap = silence slot between words; pause = slot >= 100 ms"}
    json.dump(res, open(out, "w"), indent=1); print(json.dumps({k: res[k] for k in ("recordings", "word_gaps", "pauses", "pause_hazard_by_words_since", "pause_len_ms", "rate_ph_per_s")}))
    if install:
        f = os.path.join(ROOT, "zsei_data", "voice", "baselines", f"{profile}.json"); b = json.load(open(f)); b["timing"] = {k: res[k] for k in ("pause_hazard_by_words_since", "pause_len_ms", "rate_ph_per_s", "recordings", "word_gaps", "method")}
        json.dump(b, open(f, "w"), indent=1); print("merged timing into", f)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 3 else print(__doc__)
