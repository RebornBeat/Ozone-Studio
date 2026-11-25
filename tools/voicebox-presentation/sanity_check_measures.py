#!/usr/bin/env python3
"""Y3 (written 2026-11-25, EDITED — not run): SANITY CHECK of every measure the fits depend on, against PUBLISHED reference ranges, before any fit is trusted (operator: "do a sanity check of all measures once all edits are captured").
The reference table is a CHECK, never training data. For each speaker class (male / female) a recording sample is measured with the audio engine (`Measure` with track + moments) and each measure's class median must fall inside its reference range:
  vowel F1/F2/F3 per vowel (Peterson & Barney 1952 class means; tolerance 25 % on F1/F2 because read speech centralises vowels, 30 % on F3), F0 median by sex (male 85–155 Hz, female 165–255 Hz), fricative span centroids (S 3500–8500, SH 2000–5500, F/TH 2500–9000,
  HH 500–6000 Hz), stop burst centroids (T 2500–7000, K 1000–5000, P 500–5000 Hz — broad, definitional), level ordering (median vowel level > median S level + 3 dB), vowel duration median 50–200 ms and stressed >= unstressed, tilt_db_oct negative for vowels, harmonic_ratio of vowels > 0.3.
The recording sample is DECLARED (--per-class N recordings per sex class per corpus, or --all) — it is a check, not a training cap. Exit code 0 only if every CRITICAL measure passes; the report names each failing measure and class. Usage:
  sanity_check_measures.py <phones_cache.json> <sexmap.json> <report.json> <graph_container_id> [...] [--per-class 150 | --all]"""
import collections, json, math, os, random, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fit_phone_acoustics as FA
REF = {  # Peterson & Barney (1952) class means, Hz: F1, F2, F3
 "male": {"IY": (270, 2290, 3010), "IH": (390, 1990, 2550), "EH": (530, 1840, 2480), "AE": (660, 1720, 2410), "AA": (730, 1090, 2440), "AO": (570, 840, 2410), "UH": (440, 1020, 2240), "UW": (300, 870, 2240), "AH": (640, 1190, 2390), "ER": (490, 1350, 1690)},
 "female": {"IY": (310, 2790, 3310), "IH": (430, 2480, 3070), "EH": (610, 2330, 2990), "AE": (860, 2050, 2850), "AA": (850, 1220, 2810), "AO": (590, 920, 2710), "UH": (470, 1160, 2680), "UW": (370, 950, 2670), "AH": (760, 1400, 2780), "ER": (500, 1640, 1960)}}
F0_RANGE = {"male": (85, 155), "female": (165, 255)}
FRIC = {"S": (3500, 8500), "SH": (2000, 5500), "F": (2500, 9000), "TH": (2500, 9000), "HH": (500, 6000)}; BURST = {"T": (2500, 7000), "K": (1000, 5000), "P": (500, 5000)}
def check(name, cls, value, lo, hi, report, critical=True):
    ok = value is not None and lo <= value <= hi
    report.append({"measure": name, "class": cls, "value": None if value is None else round(value, 2), "expected": [round(lo, 2), round(hi, 2)], "ok": bool(ok), "critical": critical}); return ok
def main(a):
    per = 150; allrec = "--all" in a
    if "--per-class" in a: per = int(a[a.index("--per-class") + 1])
    a = [x for i, x in enumerate(a) if x not in ("--all", "--per-class") and not (i and a[i - 1] == "--per-class")]
    cache = json.load(open(a[0])); sexmap = json.load(open(a[1])); out = a[2]; ids = a[3:]
    recs = [r for r in FA.load(ids, cache) if sexmap.get(r["speaker"]) in ("male", "female")]
    rnd = random.Random(11); sample = []
    for sex in ("male", "female"):
        rs = [r for r in recs if sexmap[r["speaker"]] == sex]; rnd.shuffle(rs); sample += rs if allrec else rs[:per]
    meas = FA.measure(sample, track=5, moments=True)
    rep = []; byc = {"male": collections.defaultdict(list), "female": collections.defaultdict(list)}
    for r in sample:
        sex = sexmap[r["speaker"]]
        for t, m in zip(r["tokens"], meas.get(r["id"], [])):
            if "error" in m: continue
            byc[sex][t["ph"]].append({**m, "stress": t["stress"], "ms": t["ms"]})
    for sex, by in byc.items():
        for ph, (r1, r2, r3) in REF[sex].items():
            ts = [x for x in by.get(ph, []) if x.get("stress") == 1 and x.get("f1_hz") and x.get("f2_hz")]
            if len(ts) < 30: rep.append({"measure": f"{ph} formants", "class": sex, "ok": False, "critical": False, "note": f"only {len(ts)} stressed tokens"}); continue
            check(f"{ph} F1", sex, st.median(x["f1_hz"] for x in ts), r1 * 0.75, r1 * 1.25, rep); check(f"{ph} F2", sex, st.median(x["f2_hz"] for x in ts), r2 * 0.75, r2 * 1.25, rep)
            f3 = [x["f3_hz"] for x in ts if x.get("f3_hz")]
            if f3: check(f"{ph} F3", sex, st.median(f3), r3 * 0.7, r3 * 1.3, rep, critical=False)
        vow = [x for ph, v in by.items() if ph in FA.VOW for x in v]
        f0 = [x["f0_hz"] for x in vow if x.get("f0_hz")]
        if f0: check("F0 median", sex, st.median(f0), *F0_RANGE[sex], rep)
        tilt = [x["tilt_db_oct"] for x in vow if x.get("tilt_db_oct") is not None]; hr = [x["harmonic_ratio"] for x in vow if x.get("harmonic_ratio") is not None]
        if tilt: check("vowel tilt dB/oct (negative)", sex, st.median(tilt), -30, -0.5, rep, critical=False)
        if hr: check("vowel harmonic ratio", sex, st.median(hr), 0.3, 1.0, rep, critical=False)
        dur = [x["ms"] for x in vow]
        if dur: check("vowel duration median ms", sex, st.median(dur), 50, 200, rep)
        s1 = [x["ms"] for ph in FA.VOW for x in by.get(ph, []) if x["stress"] == 1]; s0 = [x["ms"] for ph in FA.VOW for x in by.get(ph, []) if x["stress"] == 0]
        if s1 and s0: check("stressed/unstressed duration ratio", sex, st.median(s1) / st.median(s0), 1.0, 3.0, rep)
        for ph, (lo, hi) in FRIC.items():
            ms = [x["moments"]["span"]["centroid_hz"] for x in by.get(ph, []) if x.get("moments") and x["moments"].get("span")]
            if len(ms) >= 30: check(f"{ph} centroid Hz", sex, st.median(ms), lo, hi, rep, critical=ph != "HH")
        for ph, (lo, hi) in BURST.items():
            ms = [x["moments"]["tail"]["centroid_hz"] for x in by.get(ph, []) if x.get("moments") and x["moments"].get("tail")]
            if len(ms) >= 30: check(f"{ph} burst centroid Hz", sex, st.median(ms), lo, hi, rep, critical=False)
        vl = [x["rel_db"] for x in vow]; sl = [x["rel_db"] for x in by.get("S", [])]
        if vl and sl: check("vowel level − S level dB", sex, st.median(vl) - st.median(sl), 3, 40, rep)
    bad = [r for r in rep if not r["ok"] and r["critical"]]
    json.dump({"sample": {"recordings": len(sample), "per_class": "all" if allrec else per, "containers": ids}, "report": rep, "critical_failures": len(bad)}, open(out, "w"), indent=1)
    print(f"{sum(r['ok'] for r in rep)}/{len(rep)} measures in range; {len(bad)} CRITICAL failures"); [print("  FAIL", r["class"], r["measure"], r.get("value"), "expected", r.get("expected")) for r in bad]
    sys.exit(1 if bad else 0)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 5 else print(__doc__)
