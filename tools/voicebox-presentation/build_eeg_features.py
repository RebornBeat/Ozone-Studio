#!/usr/bin/env python3
"""K12 (written 2026-11-25, EDITED — not run): build the FEATURE FILES that fit_eeg_trials.py reads (X, y, group [, phase]) and the per-window band-power rows that the `eeg_trials` graph's Window nodes take (K13).
KARAONE (native): the raw EEGLAB recording (`Acquisition 232 Data.set` + `.fdt`, float32, 62 ch, column-major ⇒ numpy shape (pnts, nbchan)) is memory-mapped (size checked against nbchan×pnts×4, a mismatch is an error), every trial's four phases (epoch_inds.mat, same convention as the eeg_trials extractor) are cut into 1 s windows (0.5 s hop; `--window-s/--hop-s`) and sent to the EEG PIPELINE's native `Measure` action (own FFT, Welch, absolute µV² and relative % band power per channel) — one call per phase segment, spans relative to the segment. Nothing is sampled; every window of every trial is measured. Features = relative band power per channel × band (62×5 = 310 dims).
SENTDEX: the 16-channel sessions are (250 frames × 16 ch × 60 spectral bins), NOT raw time samples, so the native Welch does not apply; the recovered `eeg_band_features.npz` (ts, lab, feat (n,16,5)) is used and the output says `features_source: cerebrix eeg_band_features.npz (not computed by the native engine)`.
Outputs (prefix P): P_karaone_prompt_thinking.npz (y = prompt, thinking windows), P_karaone_phase.npz (y = thinking|clearing), P_karaone_kind.npz (y = word|phoneme, thinking), P_karaone_windows.jsonl (per-window rows incl. band power per channel/band, for K13), P_sentdex_lr.npz (left vs right), P_sentdex_state.npz (intent|none). `group` = trial id / session id so windows of one trial never straddle folds.
Usage: build_eeg_features.py karaone <MM05 dir> <out_prefix> [--bin <eeg binary>] [--window-s 1.0 --hop-s 0.5] | build_eeg_features.py sentdex <model_data dir> <out_prefix>"""
import json, os, subprocess, sys
import numpy as np, scipy.io as sio
PHASES = ("clearing", "stimulus", "thinking", "speaking")
def eeg_measure(binp, chans, names, fs, spans):
    act = {"type": "Measure", "eeg_data": {"Raw": {"channels": [{"name": n, "data": c.tolist(), "unit": "uV"} for n, c in zip(names, chans)], "sample_rate": fs}}, "items": spans}
    p = subprocess.run([binp], input=json.dumps({"action": act}), capture_output=True, text=True, timeout=3600)
    o = json.loads(p.stdout)
    if not o.get("success", False): raise SystemExit(f"eeg Measure failed: {o.get('error') or p.stderr[-300:]}")
    return o["result"]["spans"]
def karaone(a):
    root, pre = os.path.expanduser(a[0]), os.path.expanduser(a[1]); opt = {a[i]: a[i + 1] for i in range(2, len(a) - 1) if a[i].startswith("--")}
    binp = os.path.expanduser(opt.get("--bin", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "eeg"))); ws = float(opt.get("--window-s", 1.0)); hs = float(opt.get("--hop-s", 0.5))
    setf = next(f for f in sorted(os.listdir(root)) if f.endswith(".set")); S = sio.loadmat(os.path.join(root, setf), squeeze_me=True, struct_as_record=False); E = S.get("EEG", S)
    nb, pnts, fs = int(E.nbchan), int(E.pnts), float(E.srate); fdt = os.path.join(root, E.data if isinstance(E.data, str) else setf[:-4] + ".fdt")
    if os.path.getsize(fdt) != nb * pnts * 4: raise SystemExit(f"{fdt}: size {os.path.getsize(fdt)} != nbchan×pnts×4 = {nb * pnts * 4} — not float32 (pnts, nbchan); refusing to guess")
    X = np.memmap(fdt, dtype="float32", mode="r", shape=(pnts, nb)); names = [str(c.labels) for c in E.chanlocs] if hasattr(E, "chanlocs") else [f"ch{i}" for i in range(nb)]
    af = sio.loadmat(os.path.join(root, "all_features_simple.mat"))["all_features"][0, 0]; prompts = [str(p[0]) if hasattr(p, "__len__") and len(p) else str(p) for p in af["prompts"].flatten()]
    ei = sio.loadmat(os.path.join(root, "epoch_inds.mat"), squeeze_me=True, struct_as_record=False); clr, thk, spk = list(ei["clearing_inds"]), list(ei["thinking_inds"]), list(ei["speaking_inds"])
    rows = []; feats = {t: [] for t in ("prompt_thinking", "phase", "kind")}; w = int(ws * fs); h = max(1, int(hs * fs))
    for i, pr in enumerate(prompts):
        ph = {"clearing": clr[i], "stimulus": spk[2 * i] if len(spk) > 2 * i else None, "thinking": thk[i], "speaking": spk[2 * i + 1] if len(spk) > 2 * i + 1 else None}
        for name, iv in ph.items():
            if iv is None: continue
            s0, s1 = int(iv[0]), int(iv[1]); starts = list(range(s0, s1 - w + 1, h))
            if not starts: continue
            seg = np.asarray(X[s0:s1], dtype="float64").T; spans = [{"id": f"{i}.{name}.{a_}", "start_s": (a_ - s0) / fs, "end_s": (a_ - s0 + w) / fs} for a_ in starts]
            res = eeg_measure(binp, seg, names, fs, spans)
            for st_, r in zip(starts, res):
                if r["status"] != "ok": rows.append({"trial": i, "phase": name, "start_sample": st_, "status": r["status"]}); continue
                bp = {}; vec = []
                for b in r["band_powers"]: bp.setdefault(b["channel"], {})[b["band"]["name"]] = round(b["relative_power"], 4)
                for ch in names: vec += [bp[ch][k] for k in ("Delta", "Theta", "Alpha", "Beta", "Gamma") if k in bp.get(ch, {})]
                rows.append({"trial": i, "phase": name, "prompt": pr, "start_sample": st_, "end_sample": st_ + w, "status": "ok", "band_relative_power": bp})
                if name == "thinking": feats["prompt_thinking"].append((vec, pr, i)); feats["kind"].append((vec, "phoneme" if pr.startswith("/") else "word", i))
                if name in ("thinking", "clearing"): feats["phase"].append((vec, name, i))
    with open(pre + "_karaone_windows.jsonl", "w") as fo:
        for r in rows: fo.write(json.dumps(r) + "\n")
    for t, L in feats.items():
        if L: np.savez(f"{pre}_karaone_{t}.npz", X=np.array([x[0] for x in L], dtype="float32"), y=np.array([x[1] for x in L]), group=np.array([x[2] for x in L]), features_source="native eeg Measure (Welch, relative band power per channel)", trials=len(prompts))
    print(len(rows), "windows;", {t: len(L) for t, L in feats.items()}, "skipped/too_short:", sum(1 for r in rows if r["status"] != "ok"))
def sentdex(a):
    root, pre = os.path.expanduser(a[0]), os.path.expanduser(a[1]); d = np.load(os.path.join(root, "eeg_band_features.npz"), allow_pickle=True); ts, lab, F = d["ts"], d["lab"].astype(str), d["feat"].reshape(len(d["ts"]), -1)
    src = "cerebrix eeg_band_features.npz (not computed by the native engine)"
    m = np.isin(lab, ["left", "right"]); np.savez(pre + "_sentdex_lr.npz", X=F[m].astype("float32"), y=lab[m], group=ts[m], features_source=src)
    np.savez(pre + "_sentdex_state.npz", X=F.astype("float32"), y=np.where(lab == "none", "none", "intent"), group=ts, features_source=src)
    print({"left_right": int(m.sum()), "all": len(lab), "labels": {k: int((lab == k).sum()) for k in np.unique(lab)}})
if __name__ == "__main__":
    if len(sys.argv) >= 4 and sys.argv[1] in ("karaone", "sentdex"): {"karaone": karaone, "sentdex": sentdex}[sys.argv[1]](sys.argv[2:])
    else: print(__doc__)
