#!/usr/bin/env python3
"""X4/X10/X13 (written 2026-11-25, EDITED — not run): fit CONSONANT spectra from the aligned graph. `Measure {moments: true}` gives, per aligned consonant token, the spectral moments of the whole span and of its first / last 20 ms.
Per consonant phone (all tokens, no sampling; held-out speakers excluded; `--class` per speaker class): fricatives/affricates → `noise_hz` = median centroid of the span (and spread, skew, level kept as evidence); stops → `burst_hz` = median centroid of the LAST 20 ms
(burst + aspiration), plus the burst spread/level; nasals/liquids/glides → level and tilt kept (no noise band). Output = the `phones` section of a table file (merge-compatible with fit_phone_acoustics.py output: entries with `noise_hz` / `burst_hz`,
no `ms`), cells under MIN_N tokens absent. Usage: fit_consonants.py <phones_cache.json> <out.json> <graph_container_id> [...]"""
import collections, json, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fit_phone_acoustics as FA
MIN_N = 30; FRIC = set("F V S Z SH ZH TH DH HH CH JH".split()); STOP = set("P B T D K G".split())
def _sk(lo, hi, nb=1200):
    from sketch import Sk
    return Sk(lo, hi, nb)
def worker(cid):
    cache = json.load(open(os.environ["OZONE_FIT_CACHE"])); part = {}
    for r, ms in FA.stream([cid], cache, moments=True):
        for t, m in zip(r["tokens"], ms):
            if t["ph"] not in FRIC | STOP or not m.get("moments"): continue
            e = part.setdefault(t["ph"], {"n": 0, "c": _sk(0, 8000), "sp": _sk(0, 4000), "sk": _sk(-6, 12, 900), "lv": _sk(-30, 90, 1200), "bc": _sk(0, 8000), "bs": _sk(0, 4000), "bl": _sk(-30, 90, 1200)})
            e["n"] += 1; sp = m["moments"].get("span"); tl = m["moments"].get("tail")
            if sp: e["c"].add(sp["centroid_hz"]); e["sp"].add(sp["spread_hz"]); e["sk"].add(sp["skew"]); e["lv"].add(sp["level_db"])
            if tl: e["bc"].add(tl["centroid_hz"]); e["bs"].add(tl["spread_hz"]); e["bl"].add(tl["level_db"])
    return part
def main(a):
    os.environ["OZONE_FIT_CACHE"] = os.path.abspath(os.path.expanduser(a[0])); out = a[1]; ids = [int(x) for x in a[2:]]
    import fanout
    merged = fanout.run("consonants_" + os.path.basename(out).replace(".json", ""), ids, worker, workers=int(os.environ.get("OZONE_FIT_WORKERS", "4")))
    phones = {}
    for ph, e in merged.items():
        if e["n"] < MIN_N: continue
        ent = {"n": e["n"]}
        if ph in FRIC and e["c"].n >= MIN_N: ent.update({"noise_hz": round(e["c"].median(), 1), "noise_spread_hz": round(e["sp"].median(), 1), "noise_skew": round(e["sk"].median(), 2), "level_db": round(e["lv"].median(), 1)})
        if ph in STOP and e["bc"].n >= MIN_N: ent.update({"burst_hz": round(e["bc"].median(), 1), "burst_spread_hz": round(e["bs"].median(), 1), "burst_level_db": round(e["bl"].median(), 1)})
        if len(ent) > 1: phones[ph] = ent
    json.dump({"profile": "consonants", "source": "graph:" + ",".join(map(str, ids)), "measure_spec": FA.SPEC, "phones": phones, "method": "map–reduce; Measure moments (cached); medians from mergeable sketches; absent = under MIN_N"}, open(out, "w"), indent=1)
    print(len(phones), "consonants fitted;", {p: (e.get("noise_hz") or e.get("burst_hz")) for p, e in phones.items()})
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
