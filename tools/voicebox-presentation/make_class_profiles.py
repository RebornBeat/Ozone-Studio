#!/usr/bin/env python3
"""Z2 (written 2026-11-25, EDITED — not run): PER-CLASS VOICE PROFILES from MEASURED class medians instead of one hand profile. From the baseline's `by_language_sex` partitions (and `overall`) it writes, for each class: a custom profile
`<data_dir>/voice/profiles/ozone-<class>.json` (f0_hz = the class's measured median F0, rate = measured syllable rate ÷ the pooled median, tract scaled from the class's median F3 relative to the pooled median when formants were measured with the validated path;
every other field left to the engine default), and the class's baseline file `<data_dir>/voice/baselines/ozone-<class>.json` (the variation draws then sample THIS class's distribution, not a pooled one). Nothing is invented: a descriptor the baseline lacks is absent. The pooled `ozone-default` baseline is kept ONLY as a labelled pooled reference.
K2 (EDITED 2026-11-25, uncompiled/untested): `--calibration <source_calibration.json>` (from calibrate_source.py: the engine measured with the SAME Measure as humans) INVERTS the class's measured vowel tilt (dB/oct) to the engine's `brightness` and, when the baseline carries `harmonic_ratio`, the class's harmonic ratio to `breathiness` — piecewise-linear over the measured (setting, value) points, NO extrapolation: a target outside the engine's measured range leaves the field at the engine default and is listed under `source_notes` in the baseline file. `--no-source` skips it (the ablation).
Usage: make_class_profiles.py <baseline.json> [--data-dir zsei_data] [--calibration source_calibration.json] [--no-source]"""
import json, os, sys
def invert(rows, key, target):
    pts = sorted((r[key], r["setting"]) for r in rows if r.get(key) is not None)
    if len(pts) < 2 or target is None: return None, "no calibration points"
    lo, hi = pts[0][0], pts[-1][0]
    if not (lo <= target <= hi): return None, f"target {target} outside the engine's measured range [{lo:.2f}, {hi:.2f}]"
    for (x0, s0), (x1, s1) in zip(pts, pts[1:]):
        if x0 <= target <= x1: return (s0 if x1 == x0 else s0 + (s1 - s0) * (target - x0) / (x1 - x0)), None
    return None, "not bracketed (calibration not monotone)"
def main(a):
    b = json.load(open(os.path.expanduser(a[0]))); dd = a[a.index("--data-dir") + 1] if "--data-dir" in a else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data")
    pdir, bdir = os.path.join(dd, "voice", "profiles"), os.path.join(dd, "voice", "baselines"); os.makedirs(pdir, exist_ok=True); os.makedirs(bdir, exist_ok=True)
    cal = json.load(open(os.path.expanduser(a[a.index("--calibration") + 1]))) if "--calibration" in a else None
    pooled = b["overall"]; med = lambda g, k: (g.get(k) or {}).get("median")
    keep = ["syll_per_s", "f0_range_st", "pause_share", "f0_median_hz", "tilt_db_oct", "harmonic_ratio", "f1_hz", "f2_hz", "f3_hz"]
    for cls, g in (b.get("by_language_sex") or {}).items():
        name = "ozone-" + cls.replace("|", "-").replace("/", "-"); prof = {"name": name}
        if med(g, "f0_median_hz"): prof["f0_hz"] = round(med(g, "f0_median_hz"), 1)
        if med(g, "syll_per_s") and med(pooled, "syll_per_s"): prof["rate"] = round(med(g, "syll_per_s") / med(pooled, "syll_per_s"), 3)
        if med(g, "f3_hz") and med(pooled, "f3_hz"): prof["tract"] = round(med(pooled, "f3_hz") / med(g, "f3_hz"), 3)   # a shorter tract (higher formants) = tract < 1
        notes = []
        if cal and "--no-source" not in a:
            v, why = invert(cal["grid"].get("brightness", []), "tilt_db_oct", med(g, "tilt_db_oct"))
            if v is not None: prof["brightness"] = round(v, 3)
            elif why: notes.append("brightness: " + why)
            v, why = invert(cal["grid"].get("breathiness", []), "harmonic_ratio", med(g, "harmonic_ratio"))
            if v is not None: prof["breathiness"] = round(v, 3)
            else: notes.append("breathiness: " + (why if med(g, "harmonic_ratio") is not None else "the baseline has no harmonic_ratio for this class"))
        json.dump(prof, open(os.path.join(pdir, name + ".json"), "w"), indent=1)
        json.dump({"profile": name, "partition": cls, "speakers": g.get("speakers"), "source": a[0], "source_notes": notes, "overall": {k: g[k] for k in keep if g.get(k)}}, open(os.path.join(bdir, name + ".json"), "w"), indent=1)
        print(name, prof, "speakers", g.get("speakers"))
    for cat, g in (b.get("by_category") or {}).items():   # H16: species / instrument / environment classes (taxonomy domain/class/profile) get the same per-class baseline file
        name = "class-" + str(cat).replace("|", "-").replace("/", "-"); json.dump({"profile": name, "partition": cat, "speakers": g.get("speakers"), "source": a[0], "overall": {k: g[k] for k in g if isinstance(g[k], dict)}}, open(os.path.join(bdir, name + ".json"), "w"), indent=1); print(name, "baseline written")
    json.dump({"profile": "ozone-default", "partition": "POOLED (reference only — pools sexes; not for synthesis)", "speakers": b.get("speakers"), "source": a[0], "overall": {k: pooled[k] for k in keep if pooled.get(k)}}, open(os.path.join(bdir, "ozone-default.json"), "w"), indent=1)
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 2 else print(__doc__)
