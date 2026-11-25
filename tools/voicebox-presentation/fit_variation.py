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
    cls = os.environ.get("OZONE_FIT_CLASS") or None; sexmap = json.load(open(os.environ["OZONE_FIT_SEXMAP"])) if os.environ.get("OZONE_FIT_SEXMAP") else {}   # K11: per-class fit (same flags as the other fitters)
    for gid in ids:
        g = json.load(open(f"{GR}/structured_{gid}.json")); N = {n["node_id"]: n for n in g["nodes"]}
        ph = collections.defaultdict(list); spk = {}
        for e in g["edges"]:
            if e["edge_type"] != "Contains": continue
            a, b = N[e["from_node"]], N[e["to_node"]]
            if a["node_type"] == "Recording" and b["node_type"] == "Phone": ph[e["from_node"]].append(b)
            elif a["node_type"] == "Speaker" and b["node_type"] == "Recording": spk[e["to_node"]] = a["name"]
        for rid, pl in ph.items():
            if spk.get(rid) in ex or N[rid]["properties"].get("split") in ("heldout", "reference"): continue   # H12: held-out as a graph fact too; K10: reference voices never
            if cls and sexmap.get(spk.get(rid)) != cls: continue
            pl.sort(key=lambda n: n["properties"]["index"]); yield spk.get(rid, "unknown"), pl
def _sk(lo, hi, nb=1500):
    from sketch import Sk
    return Sk(lo, hi, nb)
def worker(cid):
    """ONE container (whole speakers): word-gap counts by words-since-pause, pause lengths, per-speaker speech rate."""
    part = {"gaps": {str(k): 0 for k in range(1, K + 1)}, "pauses_at": {str(k): 0 for k in range(1, K + 1)}, "len": _sk(0, 3000, 1500), "rate": _sk(0, 30, 1500), "recordings": 0, "speakers": 0}
    spk_speech = collections.defaultdict(float); spk_ph = collections.Counter()
    for spk, pl in recs([cid]):
        part["recordings"] += 1; since = 0
        for i, p in enumerate(pl):
            L = p["properties"]["duration_ms"]
            if p["name"] != "SIL": spk_speech[spk] += L / 1000.0; spk_ph[spk] += 1; continue
            if i == 0 or i == len(pl) - 1: continue
            since += 1; k = str(min(since, K)); part["gaps"][k] += 1
            if L >= PAUSE_MS: part["pauses_at"][k] += 1; part["len"].add(L); since = 0
    for s, sec in spk_speech.items():
        if sec > 5.0: part["rate"].add(spk_ph[s] / sec); part["speakers"] += 1
    return part
def main(a):
    install = "--install" in a; profile = a[a.index("--profile") + 1] if "--profile" in a else "ozone-default"
    if "--class" in a: os.environ["OZONE_FIT_CLASS"] = a[a.index("--class") + 1]   # K11: --class female|male (+ --sexmap) fits ONE class's pause hazard/rate; --profile ozone-en-female --install merges it into THAT class's baseline file
    if "--sexmap" in a: os.environ["OZONE_FIT_SEXMAP"] = os.path.abspath(os.path.expanduser(a[a.index("--sexmap") + 1]))
    a = [x for i, x in enumerate(a) if x not in ("--install", "--profile", "--class", "--sexmap") and not (i and a[i - 1] in ("--profile", "--class", "--sexmap"))]
    out, ids = a[0], [int(x) for x in a[1:]]
    import fanout
    p = fanout.run("variation_" + os.path.basename(out).replace(".json", ""), ids, worker, workers=int(os.environ.get("OZONE_FIT_WORKERS", "4")))
    haz = [round(p["pauses_at"][str(k)] / p["gaps"][str(k)], 4) if p["gaps"][str(k)] else 0.0 for k in range(1, K + 1)]
    res = {"profile": profile, "recordings": p["recordings"], "word_gaps": sum(p["gaps"].values()), "pauses": p["len"].n, "speakers": p["speakers"], "pause_hazard_by_words_since": haz, "hazard_n": [p["gaps"][str(k)] for k in range(1, K + 1)],
           "pause_len_ms": {"p10": p["len"].quantile(.1), "p50": p["len"].quantile(.5), "p90": p["len"].quantile(.9), "n": p["len"].n}, "rate_ph_per_s": {"p10": round(p["rate"].quantile(.1), 2), "p50": round(p["rate"].quantile(.5), 2), "p90": round(p["rate"].quantile(.9), 2), "speakers": p["rate"].n},
           "method": "map–reduce over containers; every aligned word gap; mergeable sketches; gap = silence slot between words; pause = slot >= 100 ms"}
    json.dump(res, open(out, "w"), indent=1); print(json.dumps({k: res[k] for k in ("recordings", "word_gaps", "pauses", "pause_hazard_by_words_since", "pause_len_ms", "rate_ph_per_s")}))
    if install:
        f = os.path.join(ROOT, "zsei_data", "voice", "baselines", f"{profile}.json"); b = json.load(open(f)); b["timing"] = {k: res[k] for k in ("pause_hazard_by_words_since", "pause_len_ms", "rate_ph_per_s", "recordings", "word_gaps", "method")}
        json.dump(b, open(f, "w"), indent=1); print("merged timing into", f)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 3 else print(__doc__)
