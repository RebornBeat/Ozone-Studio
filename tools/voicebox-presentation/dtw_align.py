#!/usr/bin/env python3
# LEGACY — FOR TRAINING / COMPARISON ONLY UNTIL THE GRAPH PATH FULLY REPLACES IT (operator 2026-11-26).
# Kept because real data came from this path (~/ozone-data/voicebox/tables_dtw, phone_tables_*.json) and the graph replacement is
# EDITED but not yet built, run or gated. Rules: (1) NOTHING new is built on this file; (2) everything it does is being TRANSFERRED to the
# graph path (native graph aligner shared/align.rs via mas_align_run.py); (3) it is retired only after the replacement has run on the same data and passed its gate, with the comparison
# recorded. Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""Alignment of REAL recordings to the engine's exact phone boundaries by DTW (written 2026-11-24; replaces the proportional split that poisoned the first learned tables). For each paired utterance the
engine renders the SAME text THROUGH OZONE (ears-mcp `voice_render`, return_segments: label/start/end of every phone) — so its phone boundaries are exact; mel-cepstra of the engine render and of the real
recording are aligned by DTW (the classic synthesis-based aligner), the engine's boundaries are mapped onto the real time axis, and per-phone measurements (duration, F1–F3 for vowels, level, F0) are taken on the
REAL audio. Output rows have the same shape as align_phones.py (so fit_phone_tables.py consumes them) plus `align_cost`. The engine's voice is not natural, so DTW boundaries are approximate (±30–50 ms): rows from
utterances whose normalised DTW cost is above the 75th percentile are dropped (counted, not hidden).
Usage: dtw_align.py <paired_manifest.jsonl> <out_rows.jsonl> [--host http://127.0.0.1:50051] [--limit N]"""
import json, os, sys, urllib.request
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "ears-mcp")); sys.path.insert(0, "/tmp/claude-1000/narr")
import speech_study as S
from mcd import mcep, load as mload
def render(host, items, params):
    body = json.dumps({"tool": "voice_render", "input": {"items": items, "profile_params": params, "return_segments": True}, "agent": "claude-code"}).encode()
    r = json.load(urllib.request.urlopen(urllib.request.Request(host + "/mcp/call", data=body, headers={"content-type": "application/json"}), timeout=3600))
    o = r.get("output", {}); o = o.get("output", o) if isinstance(o, dict) else o
    return r, o
def dtw_path(a, b):
    n, m = len(a), len(b); C = np.sqrt(((a[:, None, :] - b[None, :, :]) ** 2).sum(-1)); D = np.full((n + 1, m + 1), np.inf); D[0, 0] = 0
    for i in range(1, n + 1):
        for j in range(1, m + 1): D[i, j] = C[i - 1, j - 1] + min(D[i - 1, j], D[i, j - 1], D[i - 1, j - 1])
    i, j, path = n, m, []
    while i > 0 and j > 0:
        path.append((i - 1, j - 1)); k = int(np.argmin([D[i - 1, j - 1], D[i - 1, j], D[i, j - 1]]))
        i, j = (i - 1, j - 1) if k == 0 else ((i - 1, j) if k == 1 else (i, j - 1))
    return path[::-1], D[n, m] / (n + m)
def frames_cep(path):
    x = mload(path); x = np.append(x[0], x[1:] - 0.97 * x[:-1]); n, h = 400, 160
    import mcd
    fr = np.array([x[i:i + n] * np.hanning(n) for i in range(0, len(x) - n, h)]); S2 = np.abs(np.fft.rfft(fr, 512)) ** 2; L = np.log(S2 @ mcd.FB.T + 1e-10)
    N = L.shape[1]; k = np.arange(N); Dm = np.cos(np.pi * np.outer(np.arange(1, 14), k + 0.5) / N); return L @ Dm.T, x
def main(a):
    man, outp = a[1], a[2]; host = a[a.index("--host") + 1] if "--host" in a else "http://127.0.0.1:50051"; lim = int(a[a.index("--limit") + 1]) if "--limit" in a else 10 ** 9
    items = [json.loads(l) for l in open(man)][:lim]; D = os.path.expanduser("~/ozone-data/voicebox/paired/dtw"); os.makedirs(D, exist_ok=True)
    P = {"breathiness": 0.08, "brightness": 0.5, "f0_hz": 130.0, "intensity": 0.8, "intonation": 1.0, "rate": 1.0, "roughness": 0.04, "tract": 1.0, "whisper": 0.0}
    r, o = render(host, [{"text": it["text"], "out": f"{D}/{it['id']}.wav"} for it in items], P)
    if not r.get("success", True) and not o: raise SystemExit(f"voice_render failed: {r.get('error')}")
    rows, costs = [], []
    for it in items:
        eng, seg = f"{D}/{it['id']}.wav", f"{D}/{it['id']}.segments.json"
        if not os.path.exists(seg): continue
        segs = json.load(open(seg)); ce, _ = frames_cep(eng); cr, xr = frames_cep(it["real_path"])
        path, cost = dtw_path(ce, cr); costs.append(cost)
        e2r = {}
        for i, j in path: e2r.setdefault(i, []).append(j)
        def to_real(ms): i = min(int(ms / 10), len(ce) - 1); js = e2r.get(i) or e2r.get(min(e2r), [0]); return float(np.mean(js)) * 0.010
        for k, sg in enumerate(segs):
            if sg["label"] == "SIL": continue
            a0, b0 = to_real(sg["start_ms"]), to_real(sg["end_ms"])
            row = {"voice": "real_dtw", "speaker": it["speaker"], "id": it["id"], "phone": sg["label"], "stress": None, "ms": round((b0 - a0) * 1000, 1), "align_cost": round(cost, 3)}
            seg_x = xr[int(a0 * 16000):int(b0 * 16000)]
            if len(seg_x) >= 640:
                f0 = S.f0_track(seg_x, 16000); v = f0[f0 > 0]; row["f0"] = round(float(np.median(v)), 1) if len(v) >= 3 else None
                row["rel_db"] = round(20 * np.log10(max(float(np.sqrt(np.mean(seg_x ** 2))), 1e-9)), 1)
                if sg["label"] in {"IY", "IH", "EH", "AE", "AA", "AO", "UH", "UW", "AH", "ER"} and len(seg_x) >= 1280:
                    mid = seg_x[len(seg_x) // 4: 3 * len(seg_x) // 4]; fm = S.formants(mid * np.hanning(len(mid)), 16000) if len(mid) >= 16 else []
                    if len(fm) >= 3: row["f1"], row["f2"], row["f3"] = [round(float(f), 0) for f in fm[:3]]
            rows.append(row)
    thr = float(np.percentile(costs, 75)) if costs else 0; kept = [r for r in rows if r["align_cost"] <= thr]
    with open(outp, "w") as f:
        for r in kept: f.write(json.dumps(r) + "\n")
    print({"utterances": len(costs), "rows": len(rows), "kept_after_cost_filter": len(kept), "cost_p75": round(thr, 3)})
if __name__ == "__main__":
    main(sys.argv) if len(sys.argv) >= 3 else print(__doc__)
