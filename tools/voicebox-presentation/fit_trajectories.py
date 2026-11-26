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
def _sk(lo, hi, nb=1500):
    from sketch import Sk
    return Sk(lo, hi, nb)
ONLY = set(json.load(open(os.environ["OZONE_FIT_ONLY_CELLS"]))) if os.environ.get("OZONE_FIT_ONLY_CELLS") else None   # F4: loaded once per process
ONLY_PLACE = {k.rsplit('|', 1)[0] for k in ONLY} if ONLY else set()
def worker(cid):
    """partial result for ONE container: per-cell sketches of onset/offset F1–F3 deflections and per-place transition times (all vowel tokens; class filter from OZONE_FIT_CLASS + OZONE_FIT_SEXMAP)."""
    cache = json.load(open(os.environ["OZONE_FIT_CACHE"])); cls = os.environ.get("OZONE_FIT_CLASS") or None
    sexmap = json.load(open(os.environ["OZONE_FIT_SEXMAP"])) if os.environ.get("OZONE_FIT_SEXMAP") else {}
    part = {"onset": {}, "offset": {}, "in": {}, "out": {}, "recordings": 0}
    for r, ms in FA.stream([cid], cache, track=N):
        if cls and sexmap.get(r["speaker"]) != cls: continue
        part["recordings"] += 1; toks = r["tokens"]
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
            for side, nb, idxs, store, tk in (("L", left, (0, 1), part["onset"], "in"), ("R", right, (7, 8), part["offset"], "out")):
                if not nb: continue
                e = [edge(F[j], idxs) for j in range(3)]
                if all(x is not None for x in e):
                    # K3 (EDITED 2026-11-25, uncompiled/untested): TWO cell levels per token — the place cell `V|own` (as before) and the CONTEXT cell `V|own|other` (own = the neighbour on this side, other = the neighbour on the far side, "sil" at an edge/silence), which the engine's backoff lookup tries first
                    far = (place(right) if right else "sil") if side == "L" else (place(left) if left else "sil")
                    for key in (f'{t["ph"]}|{place(nb)}', f'{t["ph"]}|{place(nb)}|{far}'):
                        if ONLY is not None and key not in ONLY and key not in ONLY_PLACE: continue   # F4: only the error-attributed cells (and their place cells)
                        cell = store.setdefault(key, [_sk(-2500, 2500), _sk(-2500, 2500), _sk(-2500, 2500)])
                        for j in range(3): cell[j].add(e[j] - nuc[j])
                ti = conv_time(F[1], dur, nuc[1], from_end=(side == "R"))
                if ti is not None: part[tk].setdefault(place(nb), _sk(0, 400, 800)).add(ti)
    return part
def main(a):
    cls = a[a.index("--class") + 1] if "--class" in a else None; a = [x for i, x in enumerate(a) if x != "--class" and not (i and a[i - 1] == "--class")]
    sexmap_p = a[a.index("--sexmap") + 1] if "--sexmap" in a else None
    if "--sexmap" in a: i = a.index("--sexmap"); a = a[:i] + a[i + 2:]
    os.environ["OZONE_FIT_CACHE"] = os.path.abspath(os.path.expanduser(a[0])); out = a[1]; ids = [int(x) for x in a[2:]]
    if cls: os.environ["OZONE_FIT_CLASS"] = cls
    if sexmap_p: os.environ["OZONE_FIT_SEXMAP"] = os.path.abspath(os.path.expanduser(sexmap_p))
    import fanout
    merged = fanout.run("trajectories_" + os.path.basename(out).replace(".json", "") + (f"_{cls}" if cls else ""), ids, worker, workers=int(os.environ.get("OZONE_FIT_WORKERS", "4")))
    med3 = lambda cell: [round(c.median(), 1) for c in cell]
    tin = {p: sk for p, sk in merged["in"].items()}; tout = {p: sk for p, sk in merged["out"].items()}
    res = {"transitions": {"in_ms": {p: round(sk.median(), 1) for p, sk in tin.items() if sk.n >= MIN_N}, "out_ms": {p: round(sk.median(), 1) for p, sk in tout.items() if sk.n >= MIN_N},
                           "onset": {k: med3(c) for k, c in merged["onset"].items() if c[0].n >= MIN_N}, "offset": {k: med3(c) for k, c in merged["offset"].items() if c[0].n >= MIN_N}},   # keys `V|place` AND `V|place|farplace`; a context cell under MIN_N tokens is ABSENT so the engine backs off to the place cell
           "counts": {"in": {p: sk.n for p, sk in tin.items()}, "out": {p: sk.n for p, sk in tout.items()}, "onset_cells": len(merged["onset"]), "offset_cells": len(merged["offset"])},
           "class": cls, "source": "graph:" + ",".join(map(str, ids)), "recordings": merged["recordings"], "measure_spec": FA.SPEC, "method": "map–reduce, Measure track=9 (cached), mergeable sketches, medians per neighbour place class; cells under MIN_N absent"}
    from sketch import Sk
    allin = Sk(0, 400, 800); allout = Sk(0, 400, 800)
    for sk in tin.values(): allin.merge(sk)
    for sk in tout.values(): allout.merge(sk)
    if allin.n >= MIN_N: res["transitions"]["default_in_ms"] = round(allin.median(), 1)
    if allout.n >= MIN_N: res["transitions"]["default_out_ms"] = round(allout.median(), 1)
    json.dump(res, open(out, "w"), indent=1); print(json.dumps({"in_ms": res["transitions"]["in_ms"], "out_ms": res["transitions"]["out_ms"], "onset_cells": len(res["transitions"]["onset"]), "offset_cells": len(res["transitions"]["offset"])}))
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
