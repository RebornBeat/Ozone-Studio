#!/usr/bin/env python3
"""K12 (written 2026-11-25, EDITED — not run): build the FEATURE FILES that fit_eeg_trials.py reads (X, y, group [, phase]) and the per-window band-power rows that the `eeg_trials` graph's Window nodes take (K13).
KARAONE (native): the raw EEGLAB recording (`Acquisition 232 Data.set` + `.fdt`, float32, 62 ch, column-major ⇒ numpy shape (pnts, nbchan)) is memory-mapped (size checked against nbchan×pnts×4, a mismatch is an error), every trial's four phases (epoch_inds.mat, same convention as the eeg_trials extractor) are cut into 1 s windows (0.5 s hop; `--window-s/--hop-s`) and sent to the EEG PIPELINE's native `Measure` action (own FFT, Welch, absolute µV² and relative % band power per channel) — one call per phase segment, spans relative to the segment. Nothing is sampled; every window of every trial is measured. Features = relative band power per channel × band (62×5 = 310 dims).
SENTDEX: the 16-channel sessions are (250 frames × 16 ch × 60 spectral bins), NOT raw time samples, so the native Welch does not apply; the recovered `eeg_band_features.npz` (ts, lab, feat (n,16,5)) is used and the output says `features_source: cerebrix eeg_band_features.npz (not computed by the native engine)`.
Outputs (prefix P): P_karaone_prompt_thinking.npz (y = prompt, thinking windows), P_karaone_phase.npz (y = thinking|clearing), P_karaone_kind.npz (y = word|phoneme, thinking), P_karaone_windows.jsonl (per-window rows incl. band power per channel/band, for K13), P_sentdex_lr.npz (left vs right), P_sentdex_state.npz (intent|none). `group` = trial id / session id so windows of one trial never straddle folds.
Usage: build_eeg_features.py karaone <MM05 dir> <out_prefix> [--bin <eeg binary>] [--window-s 1.0 --hop-s 0.5] | build_eeg_features.py sentdex <model_data dir> <out_prefix>"""
import json, os, subprocess, sys
import numpy as np
PHASES = ("clearing", "stimulus", "thinking", "speaking")
def _unused_eeg_measure(binp, chans, names, fs, spans):   # superseded 2026-11-25 by the file-path Measure (kept for the Raw-data route)
    act = {"type": "Measure", "eeg_data": {"Raw": {"channels": [{"name": n, "data": c.tolist(), "unit": "uV"} for n, c in zip(names, chans)], "sample_rate": fs}}, "items": spans}
    p = subprocess.run([binp], input=json.dumps({"action": act}), capture_output=True, text=True, timeout=3600)
    o = json.loads(p.stdout)
    if not o.get("success", False): raise SystemExit(f"eeg Measure failed: {o.get('error') or p.stderr[-300:]}")
    return o["result"]["spans"]
def karaone(a):
    """NATIVE end to end (2026-11-25): prompts/epochs via the native .mat reader; every window of every trial phase measured by the EEG pipeline's `Measure` on the EEGLAB
    .set FILE PATH (the pipeline reads .set/.fdt natively, span by span). No scipy, no memmap, no cap."""
    root, pre = os.path.expanduser(a[0]), os.path.expanduser(a[1]); opt = {a[i]: a[i + 1] for i in range(2, len(a) - 1) if a[i].startswith("--")}
    binp = os.path.expanduser(opt.get("--bin", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "eeg"))); ws = float(opt.get("--window-s", 1.0)); hs = float(opt.get("--hop-s", 0.5)); fs = float(opt.get("--fs", 1000))
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "shared")); from native_mat import loadmat
    af = loadmat(os.path.join(root, "all_features_simple.mat"))["all_features"]; prompts = [p if isinstance(p, str) else str(np.ravel(p)[0]) for p in af["prompts"]]
    ei = loadmat(os.path.join(root, "epoch_inds.mat")); rows = lambda x: [np.ravel(v) for v in x] if isinstance(x, list) else [np.ravel(r) for r in np.asarray(x)]
    clr, thk, spk = rows(ei["clearing_inds"]), rows(ei["thinking_inds"]), rows(ei["speaking_inds"])
    setf = os.path.join(root, next(f for f in sorted(os.listdir(root)) if f.endswith(".set")))
    items, meta = [], {}
    for i, pr in enumerate(prompts):
        ph = {"clearing": clr[i], "stimulus": spk[2 * i] if len(spk) > 2 * i else None, "thinking": thk[i], "speaking": spk[2 * i + 1] if len(spk) > 2 * i + 1 else None}
        for name, iv in ph.items():
            if iv is None: continue
            s0, s1 = int(iv[0]), int(iv[1]); w, h = int(ws * fs), max(1, int(hs * fs)); a_ = s0
            while a_ + w <= s1:
                wid = f"{i}.{name}.{a_}"; items.append({"id": wid, "start_s": a_ / fs, "end_s": (a_ + w) / fs}); meta[wid] = (i, name, pr, a_, a_ + w); a_ += h
    p = subprocess.run([binp], input=json.dumps({"action": {"type": "Measure", "eeg_data": {"FilePath": setf}, "items": items}}), capture_output=True, text=True, timeout=86400)
    o = json.loads(p.stdout)
    if not o.get("success", False): raise SystemExit(f"eeg Measure failed: {o.get('error') or p.stderr[-300:]}")
    rowsout = []; feats = {t: [] for t in ("prompt_thinking", "phase", "kind")}; names_seen = None
    for r in o["result"]["spans"]:
        i, name, pr, st_, en_ = meta[r["id"]]
        if r["status"] != "ok": rowsout.append({"trial": i, "phase": name, "start_sample": st_, "status": r["status"]}); continue
        bp = {}
        for b in r["band_powers"]: bp.setdefault(b["channel"], {})[b["band"]["name"]] = round(b["relative_power"], 4)
        names_seen = names_seen or sorted(bp)
        vec = [bp[ch][k] for ch in names_seen for k in ("Delta", "Theta", "Alpha", "Beta", "Gamma") if k in bp.get(ch, {})]
        rowsout.append({"trial": i, "phase": name, "prompt": pr, "start_sample": st_, "end_sample": en_, "status": "ok", "band_relative_power": bp})
        if name == "thinking": feats["prompt_thinking"].append((vec, pr, i)); feats["kind"].append((vec, "phoneme" if pr.startswith("/") else "word", i))
        if name in ("thinking", "clearing"): feats["phase"].append((vec, name, i))
    with open(pre + "_karaone_windows.jsonl", "w") as fo:
        for r in rowsout: fo.write(json.dumps(r) + "\n")
    for t, L in feats.items():
        if L: np.savez(f"{pre}_karaone_{t}.npz", X=np.array([x[0] for x in L], dtype="float32"), y=np.array([x[1] for x in L]), group=np.array([x[2] for x in L]), features_source="native eeg Measure on the EEGLAB file (Welch, relative band power per channel)", trials=len(prompts))
    print(len(rowsout), "windows;", {t: len(L) for t, L in feats.items()}, "not ok:", sum(1 for r in rowsout if r["status"] != "ok"))
def sentdex(a):
    root, pre = os.path.expanduser(a[0]), os.path.expanduser(a[1]); d = np.load(os.path.join(root, "eeg_band_features.npz"), allow_pickle=True); ts, lab, F = d["ts"], d["lab"].astype(str), d["feat"].reshape(len(d["ts"]), -1)
    src = "cerebrix eeg_band_features.npz (not computed by the native engine)"
    m = np.isin(lab, ["left", "right"]); np.savez(pre + "_sentdex_lr.npz", X=F[m].astype("float32"), y=lab[m], group=ts[m], features_source=src)
    np.savez(pre + "_sentdex_state.npz", X=F.astype("float32"), y=np.where(lab == "none", "none", "intent"), group=ts, features_source=src)
    print({"left_right": int(m.sum()), "all": len(lab), "labels": {k: int((lab == k).sum()) for k in np.unique(lab)}})
if __name__ == "__main__":
    if len(sys.argv) >= 4 and sys.argv[1] in ("karaone", "sentdex"): {"karaone": karaone, "sentdex": sentdex}[sys.argv[1]](sys.argv[2:])
    else: print(__doc__)
