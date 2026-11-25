#!/usr/bin/env python3
"""Fit the V1 duration-rule ratios FROM THE GRAPH (aligned speech_corpus containers; real human speech; no sampling) — MAP–REDUCE version (H5, rewritten 2026-11-25, EDITED, not run). Two fan-out jobs: (1) per-phone duration sketches → the per-phone medians (the inherent proxy);
(2) given those medians, per-rule RATIO sketches (ratio = token ms / median ms of the same phone) for each context: stress (Lexicon digits), voicing of the next obstruent, phrase-final (pause ≥ 100 ms after), cluster, word-initial, word-final. A rule's value = the median ratio of its cell, n kept, cells under MIN_N absent.
Class-specific: OZONE_FIT_CLASS + OZONE_FIT_SEXMAP (speaker → class). Held-out excluded (OZONE_EXCLUDE_SPEAKERS and Recording.split).
Usage: fit_duration_rules.py <phones_cache.json> <out.json> <graph_container_id> [...] [--class female|male --sexmap <json>]"""
import collections, json, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sketch import Sk
GR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "graphs"); MIN_N = 30
VOW = set("IY IH EH AE AA AO UH UW AH ER EY AY AW OW OY".split()); VCD = set("B D G V Z ZH JH DH".split()); VCL = set("P T K F S SH CH TH HH".split())
def iter_tokens(cid, cache):
    """yields (phone, ms, stress, word_initial, word_final, next_phone, prev_phone, pause_after) for every aligned non-SIL phone token of one container"""
    ex = set(json.load(open(os.environ["OZONE_EXCLUDE_SPEAKERS"]))) if os.environ.get("OZONE_EXCLUDE_SPEAKERS") else set()
    cls = os.environ.get("OZONE_FIT_CLASS"); sexmap = json.load(open(os.environ["OZONE_FIT_SEXMAP"])) if os.environ.get("OZONE_FIT_SEXMAP") else {}
    g = json.load(open(f"{GR}/structured_{cid}.json")); N = {n["node_id"]: n for n in g["nodes"]}
    rec_phones = collections.defaultdict(list); wp = collections.defaultdict(list); spk = {}
    for e in g["edges"]:
        if e["edge_type"] != "Contains": continue
        a, b = N[e["from_node"]], N[e["to_node"]]
        if a["node_type"] == "Recording" and b["node_type"] == "Phone": rec_phones[e["from_node"]].append(b)
        elif a["node_type"] == "Word" and b["node_type"] == "Phone": wp[e["from_node"]].append(b)
        elif a["node_type"] == "Speaker" and b["node_type"] == "Recording": spk[e["to_node"]] = a["name"]
    phone_word = {}
    for w, plist in wp.items():
        plist.sort(key=lambda n: n["properties"]["index"]); lex = cache.get((N[w]["name"] or "").strip(".,;:!?\"'()-").lower(), "").split()
        for i, p in enumerate(plist): phone_word[p["node_id"]] = (i, len(plist), lex[i] if len(lex) == len(plist) else None)
    for rid, ps in rec_phones.items():
        s = spk.get(rid)
        if s in ex or N[rid]["properties"].get("split") == "heldout" or (cls and sexmap.get(s) != cls): continue
        ps.sort(key=lambda n: n["properties"]["index"])
        for k, p in enumerate(ps):
            if p["name"] == "SIL": continue
            nxt = ps[k + 1] if k + 1 < len(ps) else None; prv = ps[k - 1] if k else None; w = phone_word.get(p["node_id"]); lexp = w[2] if w else None
            stress = int(lexp[-1]) if lexp and lexp[-1].isdigit() else None
            pause_after = nxt is None or (nxt["name"] == "SIL" and nxt["properties"]["duration_ms"] >= 100)
            yield (p["name"], p["properties"]["duration_ms"], stress, bool(w and w[0] == 0), bool(w and w[0] == w[1] - 1), None if (nxt is None or nxt["name"] == "SIL") else nxt["name"], None if (prv is None or prv["name"] == "SIL") else prv["name"], pause_after)
def _sk(): return Sk(0, 800, 800)
def worker_medians(cid):
    cache = json.load(open(os.environ["OZONE_FIT_CACHE"])); part = {}
    for ph, ms, *_ in iter_tokens(cid, cache): part.setdefault(ph, _sk()).add(ms)
    return part
def worker_ratios(cid):
    cache = json.load(open(os.environ["OZONE_FIT_CACHE"])); med = json.load(open(os.environ["OZONE_FIT_MEDIANS"])); part = {}
    def add(rule, x): part.setdefault(rule, Sk(0, 8, 1600)).add(x)
    for ph, ms, stress, w_init, w_final, nxt, prv, pause_after in iter_tokens(cid, cache):
        if ph not in med or not med[ph]: continue
        r = ms / med[ph]
        if ph in VOW:
            if stress == 1: add("stress_primary", r)
            elif stress == 2: add("stress_secondary", r)
            elif stress == 0: add("unstressed", r)
            if nxt in VCD: add("before_voiced_obstruent", r)
            if nxt in VCL: add("before_voiceless_obstruent", r)
            if pause_after: add("phrase_final_vowel", r)
            if w_final and not pause_after: add("vowel_word_final_not_phrase_final", r)
        else:
            if (prv and prv not in VOW) or (nxt and nxt not in VOW): add("cluster_consonant", r)
            if w_init: add("word_initial_consonant", r)
            if pause_after: add("phrase_final_coda", r)
    return part
def main(a):
    cls = a[a.index("--class") + 1] if "--class" in a else None; a = [x for i, x in enumerate(a) if x != "--class" and not (i and a[i - 1] == "--class")]
    if "--sexmap" in a: i = a.index("--sexmap"); os.environ["OZONE_FIT_SEXMAP"] = os.path.abspath(os.path.expanduser(a[i + 1])); a = a[:i] + a[i + 2:]
    if cls: os.environ["OZONE_FIT_CLASS"] = cls
    os.environ["OZONE_FIT_CACHE"] = os.path.abspath(os.path.expanduser(a[0])); out = os.path.expanduser(a[1]); ids = [int(x) for x in a[2:]]
    import fanout; tag = os.path.basename(out).replace(".json", "") + (f"_{cls}" if cls else ""); W = int(os.environ.get("OZONE_FIT_WORKERS", "4"))
    meds = fanout.run("duration_medians_" + tag, ids, worker_medians, workers=W); med = {p: sk.median() for p, sk in meds.items() if sk.n}
    mp = os.path.join(os.path.dirname(out), f"phone_medians_{tag}.json"); json.dump(med, open(mp, "w")); os.environ["OZONE_FIT_MEDIANS"] = mp
    rat = fanout.run("duration_ratios_" + tag, ids, worker_ratios, workers=W)
    rules = {k: ({"n": sk.n, "median_ratio": round(sk.median(), 3), "p25": round(sk.quantile(.25), 3), "p75": round(sk.quantile(.75), 3)} if sk.n >= MIN_N else {"n": sk.n, "median_ratio": None}) for k, sk in rat.items()}
    json.dump({"tokens": sum(sk.n for sk in meds.values()), "containers": ids, "class": cls, "phone_median_ms": {p: {"median_ms": med[p], "n": meds[p].n} for p in sorted(med)}, "rules": rules,
               "method": "map–reduce; median ratio to the phone's own median over all tokens (mergeable sketches, 0.01 resolution); real human speech aligned by the own aligner; Lexicon stress"}, open(out, "w"), indent=1)
    print(sum(sk.n for sk in meds.values()), "tokens"); [print(f"{k:36s} {v}") for k, v in rules.items()]
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
