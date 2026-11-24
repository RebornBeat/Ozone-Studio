#!/usr/bin/env python3
"""Corpus baseline (written 2026-11-23): measure MANY real recordings with the validated speech ruler (speech_study.py), correct the F0 tracker's octave errors with a continuity
filter (reported, never silent), aggregate PER SPEAKER first and then per language / corpus / overall (counts and measured values only — no confidence scores), and draw SVG graphs.
  corpus_baseline.py measure <manifest.jsonl> <out.jsonl>   manifest rows: {"path","corpus","language","speaker","license","source"}; one output row per analysed window
  corpus_baseline.py aggregate <out.jsonl> <baseline.json> [<charts_dir>]
Continuity filter (the ruler's known limit, docs/VOICE_BOX_ANATOMY_AND_UNIQUENESS_2026-11-19.md §9): in semitones, a frame more than 5 st from the running median of its voiced neighbours is
first tried at an octave up/down (kept if that lands within 1.5 st), else dropped; the share of corrected and dropped frames is stored per window. The RAW range is stored beside the corrected one.
Not computed: formant labels per vowel, jitter/shimmer, per-speaker identity (speaker ids are the corpus's own anonymous ids or an uploader hash)."""
import hashlib, json, math, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import speech_study as S

def continuity(f0, win=15, dev_st=5.0, fix_st=1.5):
    f0 = np.asarray(f0, float); idx = np.where(f0 > 0)[0]
    if len(idx) < 8: return f0.copy(), 0.0, 0.0
    st = 12 * np.log2(f0[idx] / 100.0); out = f0.copy(); fixed = dropped = 0
    for j, i in enumerate(idx):
        lo, hi = max(0, j - win // 2), min(len(idx), j + win // 2 + 1)
        med = float(np.median(st[lo:hi]))
        if abs(st[j] - med) > dev_st:
            for shift in (12.0, -12.0):
                if abs(st[j] + shift - med) <= fix_st:
                    out[i] = f0[i] * (2 ** (shift / 12.0)); fixed += 1; break
            else: out[i] = 0.0; dropped += 1
    n = len(idx); return out, fixed / n, dropped / n

def window_row(x, sr, meta):
    st = S.study_samples(x, sr); f0 = S.f0_track(x, sr); g, fix, drop = continuity(f0); v = g[g > 0]
    row = dict(meta); row["seconds"] = st["seconds"]; row["level_dbfs"] = st["level_dbfs"]
    row["voiced_fraction"] = st["f0"].get("voiced_fraction")
    row["f0_raw_range_st"] = st["f0"].get("range_semitones_p10_p90"); row["f0_raw_median_hz"] = st["f0"].get("median_hz")
    row["octave_fixed_share"] = round(fix, 4); row["octave_dropped_share"] = round(drop, 4)
    if len(v) >= 8:
        row["f0_median_hz"] = round(float(np.median(v)), 1)
        row["f0_range_st"] = round(float(12 * np.log2(np.percentile(v, 90) / np.percentile(v, 10))), 2)
    row["tilt_db_oct"] = st.get("spectral_tilt_db_per_octave_median"); row["syll_per_s"] = st.get("syllable_rate_per_s_estimate")
    row["pause_share"] = st.get("pauses", {}).get("share_of_time")
    fm = st.get("formants_hz", {})
    for k in ("F1", "F2", "F3"):
        if k in fm: row[k.lower() + "_hz"] = fm[k]["median"]
    return row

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

def measure(manifest, out, win_s=12.0, max_windows=3, nonspeech=False, engine=None):
    if engine:
        with open(out, "a") as fo:
            for line in open(manifest):
                for row in engine_rows(engine, json.loads(line), win_s, max_windows, nonspeech): fo.write(json.dumps(row) + "\n"); fo.flush()
        return
    sr = S.SR
    with open(out, "a") as fo:
        for line in open(manifest):
            m = json.loads(line)
            try: x = S.load(m["path"])
            except Exception as e:
                fo.write(json.dumps(dict(m, error=str(e)[:120])) + "\n"); continue
            n = int(win_s * sr); starts = list(range(0, max(1, len(x) - n + 1), n))[:max_windows] or [0]
            for k, a in enumerate(starts):
                seg = x[a:a + n]
                if len(seg) < 3 * sr: continue
                if float(np.sqrt(np.mean(seg ** 2))) < 1e-3: continue
                fo.write(json.dumps((sound_window_row if nonspeech else window_row)(seg, sr, dict(m, window=k))) + "\n"); fo.flush()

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

# ── NON-SPEECH sounds (mammals, birds, instruments, music, environment; written 2026-11-23, NOT yet run) ─────────────────────────────────────────────────────────────────────────
NONSPEECH_DESC = [("f0_median_hz", "Hz", "F0 median (tonal sounds)"), ("f0_range_st", "st", "pitch range"), ("spectral_centroid_hz", "Hz", "spectral centroid"), ("spectral_flatness", "", "spectral flatness"),
                  ("spectral_tilt_db_oct", "dB/oct", "spectral tilt"), ("harmonic_ratio", "", "harmonic ratio"), ("onset_rate_per_s", "1/s", "onset rate"), ("level_dbfs", "dBFS", "level"), ("duration_s", "s", "duration")]
def sound_window_row(x, sr, meta):
    """General descriptors for any sound (no speech assumptions). F0 is reported only when the frame is clearly periodic (normalised autocorrelation peak > 0.5 over 60..4000 Hz)."""
    row = dict(meta); n = len(x); row["duration_s"] = round(n / sr, 2)
    row["level_dbfs"] = round(20 * math.log10(max(float(np.sqrt(np.mean(x ** 2))), 1e-9)), 2)
    X = np.abs(np.fft.rfft(x * np.hanning(n))) ** 2 + 1e-12; fq = np.fft.rfftfreq(n, 1 / sr)
    row["spectral_centroid_hz"] = round(float((fq * X).sum() / X.sum()), 1)
    row["spectral_flatness"] = round(float(np.exp(np.mean(np.log(X))) / np.mean(X)), 4)
    m = (fq >= 100) & (fq <= min(8000, sr / 2 - 1))
    row["spectral_tilt_db_oct"] = round(float(np.polyfit(np.log2(fq[m]), 10 * np.log10(X[m]), 1)[0]), 2)
    size, hop = int(0.040 * sr), int(0.010 * sr); fr = S.frames(x, size, hop); env = np.sqrt((fr ** 2).mean(axis=1)) if len(fr) else np.zeros(0)
    if len(env) > 4:
        d = np.diff(env); thr = np.percentile(np.abs(d), 90); row["onset_rate_per_s"] = round(float(((d > thr) & (d > 0)).sum() / (n / sr)), 2)
    lo, hi = max(2, int(sr / 4000)), int(sr / 60); f0s, hs = [], []
    for f in fr[:: max(1, len(fr) // 120 or 1)]:
        f = f - f.mean()
        if float(np.dot(f, f)) < 1e-8 * size: continue
        ac = np.correlate(f, f, "full")[size - 1:]; ac = ac / (ac[0] + 1e-12)
        neg = np.where(ac[lo:hi + 1] < 0)[0]   # the autocorrelation of any low-frequency signal is high at tiny lags: start after its first zero crossing (found: speech read as 4000 Hz)
        if len(neg) == 0: continue
        start = lo + int(neg[0]); seg = ac[start:hi + 1]
        if len(seg) < 3: continue
        k = int(np.argmax(seg)); hs.append(float(seg[k]))
        if seg[k] > 0.5: f0s.append(sr / (start + k))
    if hs: row["harmonic_ratio"] = round(float(np.median(hs)), 3)
    if len(f0s) >= 8:
        row["f0_median_hz"] = round(float(np.median(f0s)), 1); row["f0_range_st"] = round(float(12 * np.log2(np.percentile(f0s, 90) / np.percentile(f0s, 10))), 2)
    return row

if __name__ == "__main__":
    a = sys.argv
    if len(a) >= 4 and a[1] == "measure": measure(a[2], a[3], nonspeech="--nonspeech" in a, engine=(a[a.index("--engine") + 1] if "--engine" in a else None))
    elif len(a) >= 4 and a[1] == "aggregate": print(json.dumps(aggregate(a[2], a[3], a[4] if len(a) > 4 else None)["overall"]))
    else: print(__doc__)
