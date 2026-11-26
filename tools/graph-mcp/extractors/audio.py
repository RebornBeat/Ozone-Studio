"""Audio timeline graph from the music study's real chord / section / onset detection: Track > Section nodes (Precedes chain, boundaries from chroma novelty), Chord nodes (Precedes chain,
triad templates), Onset nodes (spectral-flux peaks). Edges: Contains (track->section, section->chord), Precedes, OccursDuring (onset -> the chord it falls in). Time is in seconds on every node."""
import os, sys
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "ears-mcp"))
import music_study as M
from graph_extract import G
def extract(path):
    a = M.load(path); mono = (a[0] + a[1]) / 2; dur = len(mono) / M.SR
    ch = M.chords(mono); sec = M.sections(mono)["boundaries_s"]
    # onsets: spectral flux peaks on a fine hop
    N2, H2 = 2048, 512; win = np.hanning(N2); prev = None; flux = []
    for s0 in range(0, max(1, len(mono) - N2), H2):
        seg = mono[s0:s0 + N2]
        if len(seg) < N2: seg = np.pad(seg, (0, N2 - len(seg)))
        mg = np.abs(np.fft.rfft(seg * win))
        if prev is not None: flux.append(float(np.sum(np.maximum(mg - prev, 0))))
        prev = mg
    f = np.array(flux); thr = f.mean() + 1.5 * f.std() if len(f) else 0
    on = [i for i in range(1, len(f) - 1) if f[i] > thr and f[i] >= f[i - 1] and f[i] >= f[i + 1]]   # 2026-11-26: every onset (the [:2000] cap removed)
    g = G(); tr = g.node("Track", os.path.basename(path), f"{dur:.1f} s", seconds=round(dur, 2))
    bounds = [0.0] + [b for b in sec if 0 < b < dur] + [dur]; sn = []
    for k, (s, e) in enumerate(zip(bounds, bounds[1:])):
        n = g.node("Section", f"section {k + 1}", f"{s:.1f}-{e:.1f} s", start_s=round(s, 2), end_s=round(e, 2)); g.edge(tr, n, "Contains")
        if sn: g.edge(sn[-1][0], n, "Precedes")
        sn.append((n, s, e))
    cn = []
    for c in ch:
        n = g.node("Chord", c["chord"], f"{c['chord']} {c['start_s']}-{c['end_s']} s", chord=c["chord"], start_s=c["start_s"], end_s=c["end_s"])
        for sec_n, s, e in sn:
            if s <= c["start_s"] < e: g.edge(sec_n, n, "Contains"); break
        if cn: g.edge(cn[-1][0], n, "Precedes")
        cn.append((n, c["start_s"], c["end_s"]))
    for i in on:
        t = i * H2 / M.SR; n = g.node("Onset", f"{t:.2f} s", f"onset at {t:.2f} s", time_s=round(t, 3), flux=round(float(f[i]), 3))
        for cnode, s, e in cn:
            if s <= t < e: g.edge(n, cnode, "OccursDuring"); break
    return g.out([f"Audio {os.path.basename(path)}: {len(sn)} sections, {len(cn)} chord segments, {len(on)} onsets on a timeline."], onset_rule="spectral-flux peak above mean + 1.5 std (project choice)", entry_points=[tr])
