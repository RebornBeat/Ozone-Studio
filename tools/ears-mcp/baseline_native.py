#!/usr/bin/env python3
"""NATIVE baseline helpers (split out of corpus_baseline.py 2026-11-26 so the native path no longer imports the LEGACY Python measurement):
engine_rows (audio pipeline `Describe`, shared/acoustics.rs — the measurement of record), aggregate (per speaker first, then per language /
corpus / overall; counts and measured values only), the descriptor lists and the SVG charts. Used by remeasure_baselines.py; corpus_baseline.py
re-imports these, so its CLI is unchanged."""
import hashlib, json, math, os, sys
import numpy as np

def engine_rows(binp, m, win_s, max_windows, nonspeech, min_s=3.0):
    """Rows for one manifest entry measured by the NATIVE engine (audio pipeline 103 `Describe`, shared/acoustics.rs): any format the engine decodes, the same descriptor names as window_row /
    sound_window_row, plus the measurement spec and the codec so a baseline built by an older definition or through a lossy path is recognisable (reproducibility)."""
    import subprocess
    inp = {"action": {"type": "Describe", "audio_data": {"FilePath": m["path"]}, "window_s": win_s, "max_windows": max_windows, "speech": not nonspeech}}
    r = subprocess.run([binp, "--input", json.dumps(inp)], capture_output=True, text=True, timeout=600)
    try: j = json.loads(r.stdout); meta = j["result"]["metadata"]; wins = meta["windows"]
    except Exception: return [dict(m, error=(r.stdout or r.stderr)[-160:] or "engine returned nothing")]
    out = []
    for k, w in enumerate(wins):
        d = w["descriptors"]
        if d["duration_s"] < min_s or d["level_dbfs"] < -60: continue
        row = dict(m, window=k, engine="audio-103/Describe", spec=meta["spec"], codec=meta["codec"], source_rate_hz=meta["sample_rate_hz"])
        if nonspeech:
            row.update({k2: v for k2, v in d.items() if v is not None})
        else:
            sp = w["speech"]; row.update({"seconds": round(sp["seconds"], 2), "level_dbfs": round(sp["level_dbfs"], 2), "voiced_fraction": round(sp["voiced_fraction"], 3), "f0_raw_range_st": sp["f0_raw_range_st"], "f0_raw_median_hz": sp["f0_raw_median_hz"],
                "octave_fixed_share": round(sp["octave_fixed_share"], 4), "octave_dropped_share": round(sp["octave_dropped_share"], 4), "f0_median_hz": sp["f0_median_hz"], "f0_range_st": sp["f0_range_st"], "tilt_db_oct": sp["tilt_db_oct"],
                "syll_per_s": sp["syll_per_s"], "pause_share": sp["pause_share"], "f1_hz": sp["f1_hz"], "f2_hz": sp["f2_hz"], "f3_hz": sp["f3_hz"]})
        out.append(row)
    return out


DESC = [("f0_median_hz", "Hz", "F0 median"), ("f0_range_st", "st", "pitch range p10-p90"), ("tilt_db_oct", "dB/oct", "source tilt"), ("syll_per_s", "syll/s", "speech rate"), ("pause_share", "", "pause share"), ("f1_hz", "Hz", "F1"), ("f2_hz", "Hz", "F2"), ("f3_hz", "Hz", "F3")]

def q(v, p): return round(float(np.percentile(v, p)), 3)

def dist(vals):
    v = [x for x in vals if x is not None and not (isinstance(x, float) and math.isnan(x))]
    if not v: return None
    return {"n": len(v), "median": q(v, 50), "p10": q(v, 10), "p25": q(v, 25), "p75": q(v, 75), "p90": q(v, 90), "min": round(min(v), 3), "max": round(max(v), 3)}


def aggregate(outp, basep, charts=None):
    rows = [json.loads(l) for l in open(outp)]; rows = [r for r in rows if "error" not in r]
    DESCL = NONSPEECH_DESC if rows and "spectral_centroid_hz" in rows[0] else DESC  # non-speech rows carry other descriptors (sound_window_row)
    per = {}
    for r in rows: per.setdefault((r.get("corpus"), r.get("language"), r.get("speaker")), []).append(r)
    spk = []
    for (c, l, s), rs in per.items():
        d = {"corpus": c, "language": l, "speaker": s, "sex": rs[0].get("sex"), "windows": len(rs), "licenses": sorted({r.get("license") for r in rs if r.get("license")}),
             # V11 (EDITED 2026-11-24): the live-training CATEGORY of the individual/recording (taxonomy domain/class/profile), carried from the manifest
             "category": "/".join(str(rs[0][k]) for k in ("domain", "class", "profile") if rs[0].get(k)) or None}
        for key, _u, _n in DESCL:
            vs = [r[key] for r in rs if r.get(key) is not None]
            d[key] = round(float(np.median(vs)), 3) if vs else None
        spk.append(d)
    def group(f):
        g = {}
        for d in spk: g.setdefault(f(d), []).append(d)
        return {k: {"speakers": len(v), **{key: dist([d[key] for d in v]) for key, _u, _n in DESCL}} for k, v in sorted(g.items(), key=lambda kv: str(kv[0]))}
    base = {"method": "per-speaker median of window medians, then distribution across speakers (median, p10..p90, IQR); counts are speakers",
            "windows": len(rows), "speakers": len(spk), "octave_fixed_share_mean": round(float(np.mean([r.get("octave_fixed_share", 0) for r in rows])), 4) if rows else None,
            "octave_dropped_share_mean": round(float(np.mean([r.get("octave_dropped_share", 0) for r in rows])), 4) if rows else None,
            "overall": {key: dist([d[key] for d in spk]) for key, _u, _n in DESCL},
            "by_language": group(lambda d: d["language"]), "by_corpus": group(lambda d: d["corpus"]), "by_category": group(lambda d: d["category"]) if any(d.get("category") for d in spk) else None, "by_language_sex": group(lambda d: f"{d['language']}|{d['sex']}") if any(d.get("sex") for d in spk) else None,
            "not_computed": ["per-vowel formants", "jitter/shimmer", "individual identity (profiles only)", "sex/age partitions (corpus labels not yet joined)"]}
    json.dump(base, open(basep, "w"), indent=1)
    if charts:
        os.makedirs(charts, exist_ok=True); draw(spk, base, charts, DESCL)
    return base


def svg_strip(title, unit, groups, path, ref=None):
    """groups: {label: [values]} -> dot strip + median tick per label; ref: {label: value} markers."""
    allv = [v for vs in groups.values() for v in vs]
    if not allv: return
    lo, hi = min(allv + (list(ref.values()) if ref else [])), max(allv + (list(ref.values()) if ref else [])); pad = (hi - lo) * 0.06 or 1; lo -= pad; hi += pad
    W, rowh, L = 760, 26, 110; H = 54 + rowh * len(groups)
    sx = lambda v: L + (v - lo) / (hi - lo) * (W - L - 20)
    o = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" font-family="monospace" font-size="11"><rect width="100%" height="100%" fill="#fff"/><text x="8" y="16" font-size="13" font-weight="bold">{title} ({unit})</text>']
    for t in range(6):
        v = lo + (hi - lo) * t / 5; x = sx(v); o.append(f'<line x1="{x:.1f}" y1="26" x2="{x:.1f}" y2="{H-14}" stroke="#e3e8ee"/><text x="{x:.1f}" y="{H-2}" text-anchor="middle" fill="#566877">{v:.0f}</text>')
    for i, (lab, vs) in enumerate(sorted(groups.items(), key=lambda kv: float(np.median(kv[1])))):
        y = 40 + i * rowh; o.append(f'<text x="6" y="{y+4}" fill="#13202b">{lab} (n={len(vs)})</text>')
        for v in vs: o.append(f'<circle cx="{sx(v):.1f}" cy="{y}" r="3" fill="#0b8a8c" fill-opacity=".45"/>')
        m = float(np.median(vs)); o.append(f'<line x1="{sx(m):.1f}" y1="{y-8}" x2="{sx(m):.1f}" y2="{y+8}" stroke="#b8650f" stroke-width="2.5"/>')
    if ref:
        for lab, v in ref.items(): o.append(f'<line x1="{sx(v):.1f}" y1="26" x2="{sx(v):.1f}" y2="{H-14}" stroke="#a23a2a" stroke-dasharray="4 3"/><text x="{sx(v)+3:.1f}" y="34" fill="#a23a2a">{lab}</text>')
    o.append("</svg>"); open(path, "w").write("\n".join(o))


def draw(spk, base, d, descl=None):
    for key, unit, name in (descl or DESC)[:4]:
        g = {}
        for s in spk:
            if s[key] is not None: g.setdefault(s["language"], []).append(s[key])
        ref = {"engine default": {"f0_median_hz": 126.2, "f0_range_st": 3.94, "tilt_db_oct": -12.0, "syll_per_s": None}.get(key)}
        ref = {k: v for k, v in ref.items() if v is not None}
        svg_strip(name, unit, g, os.path.join(d, key + "_by_language.svg"), ref)


NONSPEECH_DESC = [("f0_median_hz", "Hz", "F0 median (tonal sounds)"), ("f0_range_st", "st", "pitch range"), ("spectral_centroid_hz", "Hz", "spectral centroid"), ("spectral_flatness", "", "spectral flatness"),
                  ("spectral_tilt_db_oct", "dB/oct", "spectral tilt"), ("harmonic_ratio", "", "harmonic ratio"), ("onset_rate_per_s", "1/s", "onset rate"), ("level_dbfs", "dBFS", "level"), ("duration_s", "s", "duration")]
