#!/usr/bin/env python3
"""X4/X10/X13 (written 2026-11-25, EDITED — not run): fit CONSONANT spectra from the aligned graph. `Measure {moments: true}` gives, per aligned consonant token, the spectral moments of the whole span and of its first / last 20 ms.
Per consonant phone (all tokens, no sampling; held-out speakers excluded; `--class` per speaker class): fricatives/affricates → `noise_hz` = median centroid of the span (and spread, skew, level kept as evidence); stops → `burst_hz` = median centroid of the LAST 20 ms
(burst + aspiration), plus the burst spread/level; nasals/liquids/glides → level and tilt kept (no noise band). Output = the `phones` section of a table file (merge-compatible with fit_phone_acoustics.py output: entries with `noise_hz` / `burst_hz`,
no `ms`), cells under MIN_N tokens absent. Usage: fit_consonants.py <phones_cache.json> <out.json> <graph_container_id> [...]"""
import collections, json, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fit_phone_acoustics as FA
MIN_N = 30; FRIC = set("F V S Z SH ZH TH DH HH CH JH".split()); STOP = set("P B T D K G".split())
def main(a):
    cache = json.load(open(a[0])); out = a[1]; ids = a[2:]
    recs = FA.load(ids, cache); meas = FA.measure(recs, moments=True)
    by = collections.defaultdict(list)
    for r in recs:
        for t, m in zip(r["tokens"], meas.get(r["id"], [])):
            if t["ph"] in FRIC | STOP and m.get("moments"): by[t["ph"]].append(m["moments"])
    med = lambda xs: round(st.median(xs), 1) if xs else None
    phones = {}
    for ph, ms in by.items():
        if len(ms) < MIN_N: continue
        e = {"n": len(ms)}
        if ph in FRIC:
            sp = [m["span"] for m in ms if m.get("span")]
            if len(sp) >= MIN_N: e.update({"noise_hz": med([x["centroid_hz"] for x in sp]), "noise_spread_hz": med([x["spread_hz"] for x in sp]), "noise_skew": round(st.median([x["skew"] for x in sp]), 2), "level_db": med([x["level_db"] for x in sp])})
        if ph in STOP:
            tl = [m["tail"] for m in ms if m.get("tail")]
            if len(tl) >= MIN_N: e.update({"burst_hz": med([x["centroid_hz"] for x in tl]), "burst_spread_hz": med([x["spread_hz"] for x in tl]), "burst_level_db": med([x["level_db"] for x in tl])})
        if len(e) > 1: phones[ph] = e
    json.dump({"profile": "consonants", "source": "graph:" + ",".join(ids), "recordings": len(recs), "phones": phones, "method": "Measure moments on aligned real speech; medians; absent = under MIN_N"}, open(out, "w"), indent=1)
    print(len(phones), "consonants fitted;", {p: (e.get("noise_hz") or e.get("burst_hz")) for p, e in phones.items()})
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
