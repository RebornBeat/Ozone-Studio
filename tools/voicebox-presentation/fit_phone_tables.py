#!/usr/bin/env python3
# LEGACY — FOR TRAINING / COMPARISON ONLY UNTIL THE GRAPH PATH FULLY REPLACES IT (operator 2026-11-26).
# Kept because real data came from this path (~/ozone-data/voicebox/tables_dtw, phone_tables_*.json) and the graph replacement is
# EDITED but not yet built, run or gated. Rules: (1) NOTHING new is built on this file; (2) everything it does is being TRANSFERRED to the
# graph path (fit_phone_acoustics.py: same phone_tables format, from the graph, native Measure); (3) it is retired only after the replacement has run on the same data and passed its gate, with the comparison
# recorded. Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""Fit per-phone ARTICULATION TABLES from aligned real speech (S5 of the intelligibility plan; written 2026-11-24, NOT yet run on enough data). Input: phones_<voice>.jsonl from align_phones.py
(rows {speaker, word, phone, stress, ms, f1, f2, f3, f0, rel_db}) + the paired manifest (speaker -> id) + the corpus's SPEAKERS.TXT (sex per speaker; no names). Output: <out>/phone_tables_<profile>.json
{"profile","source","speakers","phones":{"IY":{"ms":median,"ms_stressed":..,"ms_unstressed":..,"f":[f1,f2,f3],"rel_db":..,"n":..}}}. Only phones with >= MIN_N measured occurrences from >= MIN_SPK speakers
are written (an unmeasured phone stays ABSENT and the engine keeps its hand table for it — no invented defaults). Profiles: all, male, female. Medians per speaker first, then across speakers (a talkative
speaker does not dominate). Stop-consonant and fricative statistics beyond duration/level need burst/VOT/noise-band measurements that align_phones.py does not produce yet (planned): their table
entries carry only ms and rel_db.
Usage: fit_phone_tables.py <phones_real.jsonl> <SPEAKERS.TXT> <outdir> [--min-n 12] [--min-spk 6]"""
import collections, json, os, sys
import numpy as np
def main(a):
    inp, spk_txt, out = a[1], a[2], a[3]; min_n = int(a[a.index("--min-n") + 1]) if "--min-n" in a else 12; min_spk = int(a[a.index("--min-spk") + 1]) if "--min-spk" in a else 6
    sex = {}
    for l in open(spk_txt):
        if l.startswith(";"): continue
        p = [x.strip() for x in l.split("|")]
        if len(p) >= 3: sex["ls-" + p[0]] = p[1]
    rows = [json.loads(l) for l in open(inp)]; os.makedirs(out, exist_ok=True)
    for prof in ("all", "male", "female"):
        sel = [r for r in rows if prof == "all" or sex.get(r["speaker"]) == ("M" if prof == "male" else "F")]
        per = collections.defaultdict(lambda: collections.defaultdict(list))   # phone -> speaker -> rows
        for r in sel: per[r["phone"]][r["speaker"]].append(r)
        phones = {}
        for ph, spk in per.items():
            n = sum(len(v) for v in spk.values())
            if n < min_n or len(spk) < min_spk: continue
            med = lambda key, f=None: [float(np.median([r[key] for r in v if r.get(key) is not None and (f is None or f(r))])) for v in spk.values() if any(r.get(key) is not None and (f is None or f(r)) for r in v)]
            e = {"n": n, "speakers": len(spk), "ms": round(float(np.median(med("ms"))), 1), "rel_db": round(float(np.median(med("rel_db"))), 1)}
            st = med("ms", lambda r: r.get("stress") in (1, 2)); un = med("ms", lambda r: r.get("stress") == 0)
            if len(st) >= 3: e["ms_stressed"] = round(float(np.median(st)), 1)
            if len(un) >= 3: e["ms_unstressed"] = round(float(np.median(un)), 1)
            f = [med(k) for k in ("f1", "f2", "f3")]
            if all(len(x) >= min_spk for x in f): e["f"] = [round(float(np.median(x)), 0) for x in f]
            phones[ph] = e
        json.dump({"profile": prof, "source": os.path.basename(inp), "speakers": len({r["speaker"] for r in sel}), "phones": phones}, open(f"{out}/phone_tables_{prof}.json", "w"), indent=1)
        print(prof, "speakers", len({r["speaker"] for r in sel}), "phones", len(phones))
if __name__ == "__main__":
    main(sys.argv) if len(sys.argv) >= 4 else print(__doc__)
