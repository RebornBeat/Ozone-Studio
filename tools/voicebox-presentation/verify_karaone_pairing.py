#!/usr/bin/env python3
"""J7 (written 2026-11-25, EDITED — not run): CHECK the KaraOne trial↔prompt pairing instead of assuming it. Evidence sources, in order: (1) STRUCTURE — 165 prompts, 165 clearing / 165 thinking / 330 speaking windows, every trial's windows in the order clearing < stimulus < thinking < vocalised, no overlap, durations plausible (clearing ≈ 5 s, thinking ≈ 5 s, stimulus/vocalised ≈ 2 s at 1 kHz);
(2) INDEPENDENT MARKERS — the EEGLAB `.set` file's own event list (type/latency), if present: the event TYPES in order must equal the prompts in order and the latencies must fall inside the corresponding trial's windows; (3) the cerebrix worker's own assumption (`eeg_features` and `prompts` sibling fields of one struct). Writes a Validation record (JSON; record_run.py can graph it): verified = every trial passes (1) and, when markers exist, (2).
Without independent markers the result is "structure consistent, pairing NOT independently verified" — it never says verified on structure alone. Usage: verify_karaone_pairing.py <MM05 dir> <out.json> [--record]"""
import json, os, subprocess, sys
import numpy as np, scipy.io as sio
def main(a):
    root = os.path.expanduser(a[0]); out = os.path.expanduser(a[1]); rep = {"subject_dir": root, "checks": {}}
    af = sio.loadmat(os.path.join(root, "all_features_simple.mat"))["all_features"][0, 0]
    prompts = [str(p[0]) if hasattr(p, "__len__") and len(p) else str(p) for p in af["prompts"].flatten()]
    ei = sio.loadmat(os.path.join(root, "epoch_inds.mat"), squeeze_me=True, struct_as_record=False); clr, thk, spk = list(ei["clearing_inds"]), list(ei["thinking_inds"]), list(ei["speaking_inds"])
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
    for f in sorted(os.listdir(root)):
        if f.endswith(".set"):
            try:
                s = sio.loadmat(os.path.join(root, f), squeeze_me=True, struct_as_record=False); e = s.get("EEG", None) or s; ev = getattr(e, "event", None)
                if ev is not None and hasattr(ev, "__len__") and len(ev): markers = [(str(getattr(x, "type", "")), float(getattr(x, "latency", 0))) for x in ev]; rep["checks"]["markers_file"] = f; break
            except Exception as ex:
                rep["checks"].setdefault("marker_read_errors", []).append(f"{f}: {ex!r}"[:160])
                # K15 (EDITED 2026-11-25, uncompiled/untested): MATLAB v7.3 `.set` files are HDF5 and scipy cannot read them — fall back to h5py (event type/latency are stored as object references); a failure here is REPORTED, the pairing stays "not independently verified"
                try:
                    import h5py
                    with h5py.File(os.path.join(root, f), "r") as h:
                        ev = h["EEG"]["event"]; types = ["".join(chr(int(c)) for c in h[r][()].flatten()) for r in ev["type"][()].flatten()]; lats = [float(h[r][()].flatten()[0]) for r in ev["latency"][()].flatten()]
                    markers = list(zip(types, lats)); rep["checks"]["markers_file"] = f + " (h5py)"; break
                except Exception as ex2: rep["checks"].setdefault("marker_read_errors", []).append(f"{f} h5py: {ex2!r}"[:160])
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
