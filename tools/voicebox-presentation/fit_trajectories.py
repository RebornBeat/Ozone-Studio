#!/usr/bin/env python3
"""X3/X8/X13 (written 2026-11-25, EDITED — not run): fit formant TRAJECTORY facts from the aligned graph. For every VOWEL token (stress-agnostic, all tokens, no sampling) the audio engine's `Measure {track: 9}` gives F1–F3 at nine points
across the span (windows may reach into the neighbours — that is where the transition is). Per token: nucleus = median of the central three points; onset deflection = mean(points 0–1) − nucleus; offset deflection = mean(points 7–8) − nucleus;
transition-in time = first point where |F2 − nucleus_F2| < 12 % of nucleus (ms from the span start, interpolated), transition-out likewise from the end. Grouped by the NEIGHBOUR's place class (labial / alveolar / palatal / velar / glottal / vowel / other;
neighbour = adjacent aligned phone in the same recording, not across a silence slot). Output sections (the engine's `parse_traj`): {"transitions": {"in_ms": {place: ms}, "out_ms": {...}, "default_in_ms", "default_out_ms",
"onset": {"<VOWEL>|<place>": [dF1,dF2,dF3]}, "offset": {...}}} with n per cell in "counts"; cells with fewer than MIN_N tokens are ABSENT (the engine keeps its hand value). `--class female|male` fits one speaker class (X13); speakers are never pooled
across classes unless no class is given. Held-out speakers excluded (OZONE_EXCLUDE_SPEAKERS). Usage: fit_trajectories.py <phones_cache.json> <out.json> <graph_container_id> [...] [--class female|male] [--sexmap <SPEAKERS-derived json>]"""
import collections, json, os, statistics as st, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fit_phone_acoustics as FA
VOW = FA.VOW; MIN_N = 30; N = 9
PLACE = {**{p: "labial" for p in "P B M F V W".split()}, **{p: "alveolar" for p in "T D N S Z L R TH DH".split()}, **{p: "palatal" for p in "SH ZH CH JH Y".split()}, **{p: "velar" for p in "K G NG".split()}, "HH": "glottal"}
def place(ph): return "vowel" if ph in VOW else PLACE.get(ph, "other")
def conv_time(track, dur_ms, nuc, from_end=False):
    pts = track[::-1] if from_end else track
    for i, v in enumerate(pts):
        if v is not None and abs(v - nuc) < 0.12 * nuc: return dur_ms * (i + 0.5) / len(pts)
    return None
def main(a):
    cls = a[a.index("--class") + 1] if "--class" in a else None; a = [x for i, x in enumerate(a) if x != "--class" and not (i and a[i - 1] == "--class")]
    sexmap = json.load(open(os.path.expanduser(a[a.index("--sexmap") + 1]))) if "--sexmap" in a else {}
    if "--sexmap" in a: i = a.index("--sexmap"); a = a[:i] + a[i + 2:]
    cache = json.load(open(a[0])); out = a[1]; ids = a[2:]
    onset = collections.defaultdict(list); offset = collections.defaultdict(list); tin = collections.defaultdict(list); tout = collections.defaultdict(list); n_rec = 0
    for r, ms in FA.stream(ids, cache, track=N):          # STREAMING: one container + one chunk of recordings in memory at a time
        if cls and sexmap.get(r["speaker"]) != cls: continue
        n_rec += 1; toks = r["tokens"]
        for k, (t, m) in enumerate(zip(toks, ms)):
            if t["ph"] not in VOW or "track" not in m: continue
            tr = m["track"]; F = [tr["f1_hz"], tr["f2_hz"], tr["f3_hz"]]
            mid = [[x for x in f[3:6] if x is not None] for f in F]
            if any(len(x) < 2 for x in mid): continue
            nuc = [st.median(x) for x in mid]
            def edge(f, idxs): v = [f[i] for i in idxs if f[i] is not None]; return sum(v) / len(v) if v else None
            left = toks[k - 1]["ph"] if k and abs(toks[k - 1]["end_ms"] - t["start_ms"]) < 1.0 else None
            right = toks[k + 1]["ph"] if k + 1 < len(toks) and abs(toks[k + 1]["start_ms"] - t["end_ms"]) < 1.0 else None
            dur = t["end_ms"] - t["start_ms"]
            if left:
                e = [edge(F[j], (0, 1)) for j in range(3)]
                if all(x is not None for x in e): onset[f'{t["ph"]}|{place(left)}'].append([e[j] - nuc[j] for j in range(3)])
                ti = conv_time(F[1], dur, nuc[1]);  
                if ti is not None: tin[place(left)].append(ti)
            if right:
                e = [edge(F[j], (7, 8)) for j in range(3)]
                if all(x is not None for x in e): offset[f'{t["ph"]}|{place(right)}'].append([e[j] - nuc[j] for j in range(3)])
                to = conv_time(F[1], dur, nuc[1], from_end=True)
                if to is not None: tout[place(right)].append(to)
    med3 = lambda xs: [round(st.median([x[j] for x in xs]), 1) for j in range(3)]
    res = {"transitions": {"in_ms": {p: round(st.median(v), 1) for p, v in tin.items() if len(v) >= MIN_N}, "out_ms": {p: round(st.median(v), 1) for p, v in tout.items() if len(v) >= MIN_N},
                           "onset": {k: med3(v) for k, v in onset.items() if len(v) >= MIN_N}, "offset": {k: med3(v) for k, v in offset.items() if len(v) >= MIN_N}},
           "counts": {"in": {p: len(v) for p, v in tin.items()}, "out": {p: len(v) for p, v in tout.items()}, "onset_cells": len(onset), "offset_cells": len(offset)},
           "class": cls, "source": "graph:" + ",".join(ids), "recordings": n_rec, "method": "Measure track=9 on aligned real speech; medians per neighbour place class; cells under MIN_N absent"}
    allin = [x for v in tin.values() for x in v]; allout = [x for v in tout.values() for x in v]
    if len(allin) >= MIN_N: res["transitions"]["default_in_ms"] = round(st.median(allin), 1)
    if len(allout) >= MIN_N: res["transitions"]["default_out_ms"] = round(st.median(allout), 1)
    json.dump(res, open(out, "w"), indent=1); print(json.dumps({"in_ms": res["transitions"]["in_ms"], "out_ms": res["transitions"]["out_ms"], "onset_cells": len(res["transitions"]["onset"]), "offset_cells": len(res["transitions"]["offset"])}))
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
