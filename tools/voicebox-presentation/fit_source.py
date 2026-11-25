#!/usr/bin/env python3
"""X5/X9/X11/X13 (written 2026-11-25, EDITED — not run): fit the VOICE SOURCE and F0 MODEL from the aligned graph. `Measure {track: 5}` supplies F0 at five points of every VOWEL token. Per recording the speaker's F0 median is the reference; every vowel
point becomes semitones relative to it. Fitted (all tokens, held-out speakers excluded; `--class` per speaker class): accent_bump_primary_st / accent_bump_secondary_st = median (stress-1 / stress-2 vowel mid-F0) − (stress-0 vowel mid-F0) of the SAME word's neighbourhood
(vowels of the recording, same phrase); declination_statement_st = median over phrases of the F0 fall from the first to the last voiced vowel of the phrase (phrases split at pauses ≥ 100 ms); declination_continuation_st = the same for phrases followed by another phrase
(non-final); final_fall_st = median fall over the last 15 % of the final phrase; question_rise_st is NOT fitted (LibriSpeech is read prose; questions are not separated) — absent, the engine keeps its constant. Source: tilt_db_oct and harmonic_ratio medians over vowel
tokens (per class), written for the profile (`source`), not yet consumed by the engine (X11). Output = {"f0_model": {...}, "source": {...}} + counts. Usage: fit_source.py <phones_cache.json> <out.json> <graph_container_id> [...]"""
import collections, json, math, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fit_phone_acoustics as FA
VOW = FA.VOW; MIN_N = 30
def semi(f, ref): return 12 * math.log2(f / ref)
def _sk(lo, hi, nb=1500):
    from sketch import Sk
    return Sk(lo, hi, nb)
def worker(cid):
    cache = json.load(open(os.environ["OZONE_FIT_CACHE"])); part = {"bump1": _sk(-12, 12), "bump2": _sk(-12, 12), "decl_s": _sk(-12, 24), "decl_c": _sk(-12, 24), "fall": _sk(-12, 24), "tilt": _sk(-40, 30, 700), "hnr": _sk(0, 1, 1000), "recordings": 0}
    for r, ms in FA.stream([cid], cache, track=5):
        part["recordings"] += 1; toks = r["tokens"]; pts = []
        f0s = [x for t, m in zip(toks, ms) if t["ph"] in VOW and "track" in m for x in m["track"]["f0_hz"] if x]
        if len(f0s) < 20: continue
        ref = st.median(f0s); phrase = 0
        for k, (t, m) in enumerate(zip(toks, ms)):
            if k and toks[k]["start_ms"] - toks[k - 1]["end_ms"] >= 100: phrase += 1
            if t["ph"] not in VOW or "track" not in m: continue
            mid = [x for x in m["track"]["f0_hz"][1:4] if x]
            if len(mid) >= 2: pts.append(((t["start_ms"] + t["end_ms"]) / 2, semi(st.median(mid), ref), t["stress"], phrase))
            if m.get("tilt_db_oct") is not None: part["tilt"].add(m["tilt_db_oct"])
            if m.get("harmonic_ratio") is not None: part["hnr"].add(m["harmonic_ratio"])
        if not pts: continue
        s0 = [p[1] for p in pts if p[2] == 0]; s1 = [p[1] for p in pts if p[2] == 1]; s2 = [p[1] for p in pts if p[2] == 2]
        if len(s0) >= 5 and len(s1) >= 5: part["bump1"].add(st.median(s1) - st.median(s0))
        if len(s0) >= 5 and len(s2) >= 3: part["bump2"].add(st.median(s2) - st.median(s0))
        nph = max(p[3] for p in pts) + 1
        for ph in range(nph):
            q = [p for p in pts if p[3] == ph]
            if len(q) >= 4:
                d = st.median([x[1] for x in q[:2]]) - st.median([x[1] for x in q[-2:]]); part["decl_s" if ph == nph - 1 else "decl_c"].add(d)
        last = [p for p in pts if p[3] == nph - 1]
        if len(last) >= 8: part["fall"].add(st.median([x[1] for x in last[: len(last) // 2]]) - st.median([x[1] for x in last[-max(2, int(0.15 * len(last))):]]))
    return part
def main(a):
    os.environ["OZONE_FIT_CACHE"] = os.path.abspath(os.path.expanduser(a[0])); out = a[1]; ids = [int(x) for x in a[2:]]
    import fanout
    p = fanout.run("source_" + os.path.basename(out).replace(".json", ""), ids, worker, workers=int(os.environ.get("OZONE_FIT_WORKERS", "4")))
    m = lambda sk: round(sk.median(), 2) if sk.n >= MIN_N else None
    f0 = {k: v for k, v in {"accent_bump_primary_st": m(p["bump1"]), "accent_bump_secondary_st": m(p["bump2"]), "declination_statement_st": m(p["decl_s"]), "declination_continuation_st": m(p["decl_c"]), "final_fall_st": m(p["fall"])}.items() if v is not None}
    res = {"f0_model": f0, "source": {"tilt_db_oct": m(p["tilt"]), "harmonic_ratio": m(p["hnr"])}, "counts": {k: p[k].n for k in ("bump1", "bump2", "decl_s", "decl_c", "fall", "tilt")}, "source_graph": ",".join(map(str, ids)), "recordings": p["recordings"], "measure_spec": FA.SPEC}
    json.dump(res, open(out, "w"), indent=1); print(json.dumps(res))
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
