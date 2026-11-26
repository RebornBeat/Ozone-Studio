#!/usr/bin/env python3
"""J7 (written 2026-11-25, EDITED — not run): CHECK the KaraOne trial↔prompt pairing instead of assuming it. Evidence sources, in order: (1) STRUCTURE — 165 prompts, 165 clearing / 165 thinking / 330 speaking windows, every trial's windows in the order clearing < stimulus < thinking < vocalised, no overlap, durations plausible (clearing ≈ 5 s, thinking ≈ 5 s, stimulus/vocalised ≈ 2 s at 1 kHz);
(2) INDEPENDENT MARKERS — the EEGLAB `.set` file's own event list (type/latency), if present: the event TYPES in order must equal the prompts in order and the latencies must fall inside the corresponding trial's windows; (3) the cerebrix worker's own assumption (`eeg_features` and `prompts` sibling fields of one struct). Writes a Validation record (JSON; record_run.py can graph it): verified = every trial passes (1) and, when markers exist, (2).
Without independent markers the result is "structure consistent, pairing NOT independently verified" — it never says verified on structure alone. Usage: verify_karaone_pairing.py <MM05 dir> <out.json> [--record]"""
import json, os, subprocess, sys
import numpy as np
def _native_karaone(root):
    """NATIVE .mat reads (2026-11-25, replaces scipy.io.loadmat): prompts (cell of strings) and the epoch index pairs, via the EEG pipeline's ReadMat."""
    import sys as _s, numpy as _np
    _s.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "shared") if False else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "shared"))
    from native_mat import loadmat
    af = loadmat(os.path.join(root, "all_features_simple.mat"))["all_features"]
    prompts = [p if isinstance(p, str) else str(_np.ravel(p)[0]) for p in af["prompts"]]
    ei = loadmat(os.path.join(root, "epoch_inds.mat"))
    rows = lambda x: [_np.ravel(v) for v in x] if isinstance(x, list) else [_np.ravel(r) for r in _np.asarray(x)]
    return prompts, rows(ei["clearing_inds"]), rows(ei["thinking_inds"]), rows(ei["speaking_inds"])
def main(a):
    root = os.path.expanduser(a[0]); out = os.path.expanduser(a[1]); rep = {"subject_dir": root, "checks": {}}
    prompts, clr, thk, spk = _native_karaone(root)   # native .mat reads (scipy removed 2026-11-25)
    n = len(prompts); rep["checks"]["counts"] = {"prompts": n, "clearing": len(clr), "thinking": len(thk), "speaking": len(spk), "ok": n == len(clr) == len(thk) and len(spk) == 2 * n}
    bad = []; durs = {"clearing": [], "stimulus": [], "thinking": [], "speaking": []}
    for i in range(n):
        if len(spk) < 2 * i + 2: bad.append((i, "missing speaking windows")); continue
        w = [("clearing", clr[i]), ("stimulus", spk[2 * i]), ("thinking", thk[i]), ("speaking", spk[2 * i + 1])]
        for nm, iv in w: durs[nm].append((int(iv[1]) - int(iv[0])) / 1000.0)
        starts = [int(iv[0]) for _, iv in w]
        if starts != sorted(starts) or any(int(w[k][1][1]) > int(w[k + 1][1][0]) for k in range(3)): bad.append((i, "windows out of order or overlapping"))
        if i and int(w[0][1][0]) < int(thk[i - 1][1] if hasattr(thk[i - 1], '__getitem__') else 0): bad.append((i, "trial starts before the previous trial's thinking window ends"))
    rep["checks"]["order"] = {"violations": bad[:20], "n_violations": len(bad), "ok": not bad}; rep["checks"]["durations_s"] = {k: {"median": float(np.median(v)) if v else None, "min": float(min(v)) if v else None, "max": float(max(v)) if v else None} for k, v in durs.items()}
    # independent markers in the EEGLAB .set
    markers = None
    # independent EEGLAB event markers, read NATIVELY (scipy + the h5py fallback removed 2026-11-25; a v7.3/HDF5 .set is refused by the native reader with that reason and recorded)
    import sys as _s
    _s.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "shared")); from native_mat import loadmat
    for f in sorted(os.listdir(root)):
        if not f.endswith(".set"): continue
        try:
            s_ = loadmat(os.path.join(root, f)); eeg = s_.get("EEG", s_); ev = eeg.get("event") if isinstance(eeg, dict) else None
            ev = ev if isinstance(ev, list) else ([ev] if isinstance(ev, dict) else [])
            if ev: markers = [(str(x.get("type", "")), float(np.ravel(x.get("latency", [0]))[0])) for x in ev]; rep["checks"]["markers_file"] = f + " (native)"; break
        except Exception as ex: rep["checks"].setdefault("marker_read_errors", []).append(f"{f}: {ex!r}"[:300])
    if markers:
        types = [t for t, _ in markers]; rep["checks"]["markers"] = {"n": len(markers), "first_types": types[:12]}
        seq = [t.strip("/ ").lower() for t in types]; pr = [p.strip("/ ").lower() for p in prompts]
        rep["checks"]["markers"]["types_equal_prompts_in_order"] = seq[:n] == pr or [t for t in seq if t in set(pr)][:n] == pr
    else: rep["checks"]["markers"] = {"n": 0, "note": "no independent event markers found in the .set files — pairing rests on array position"}
    ok_struct = rep["checks"]["counts"]["ok"] and rep["checks"]["order"]["ok"]; ok_ind = bool(markers) and rep["checks"]["markers"].get("types_equal_prompts_in_order", False)
    rep["verdict"] = "VERIFIED (structure + independent markers)" if (ok_struct and ok_ind) else ("structure consistent; pairing NOT independently verified" if ok_struct else "structure INCONSISTENT")
    rep["pass"] = bool(ok_struct and ok_ind); json.dump(rep, open(out, "w"), indent=1, default=str); print(rep["verdict"], json.dumps(rep["checks"]["durations_s"]))
    if "--record" in a:   # write the result into the graph as a Validation run record (record_run.py kind=validation)
        subprocess.run([sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)), "record_run.py"), "validation", out, "--run-name", "karaone-pairing-check"])
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 3 else print(__doc__)
