#!/usr/bin/env python3
"""J13 (written 2026-11-25, EDITED — not run): does the EEG carry information about the prompt/label at all? A PERMUTATION-NULL gate, not an accuracy claim. Per contrast: features (native band power per channel per window, from the eeg pipeline's Measure — J11; here read from an .npz `X` (n, d), `y` (n,), `group` (n,) trial/session id) → cross-validated linear readout (ridge on one-hot, grouped folds so windows of one trial never straddle train/test) → observed score vs 1000 label permutations (permute labels BETWEEN groups). PASS = observed above the 95th percentile of the null (one-sided), reported with the null mean and p; nothing is called decodable otherwise.
Contrasts: karaone: each prompt vs the others (word prompts), word-vs-phoneme, `thinking` vs `clearing` (rest) windows; sentdex: left vs right, {left,right} vs none. Held-out is the grouped folds; no caps, every window used. Usage: fit_eeg_trials.py <features.npz> <contrast: multi|binary:<a>,<b>> <out.json>"""
import json, sys
import numpy as np
def grouped_folds(group, k=5):
    ug = np.unique(group); rng = np.random.default_rng(0); rng.shuffle(ug); parts = np.array_split(ug, k)
    for p in parts:
        te = np.isin(group, p); yield ~te, te
def score(X, y, group):
    classes = np.unique(y); Y = (y[:, None] == classes[None]).astype(float); acc = []
    for tr, te in grouped_folds(group):
        Xt = X[tr]; mu, sd = Xt.mean(0), Xt.std(0) + 1e-9; A = (Xt - mu) / sd
        W = np.linalg.solve(A.T @ A + 1.0 * np.eye(A.shape[1]), A.T @ Y[tr]); pred = classes[np.argmax(((X[te] - mu) / sd) @ W, 1)]
        # balanced accuracy so class imbalance cannot fake a pass
        acc.append(np.mean([np.mean(pred[y[te] == c] == c) for c in classes if (y[te] == c).any()]))
    return float(np.mean(acc))
def main(a):
    d = np.load(a[0], allow_pickle=True); X, y, grp = d["X"].astype(float), d["y"].astype(str), d["group"]
    if a[1].startswith("binary:"):
        c1, c2 = a[1][7:].split(","); m = np.isin(y, [c1, c2]); X, y, grp = X[m], y[m], grp[m]
    obs = score(X, y, grp); rng = np.random.default_rng(1); ug = np.unique(grp); lab = {g: y[grp == g][0] for g in ug} if all(len(set(y[grp == g])) == 1 for g in ug) else None
    null = []
    for _ in range(1000):
        if lab is not None:
            perm = rng.permutation([lab[g] for g in ug]); mp = dict(zip(ug, perm)); yp = np.array([mp[g] for g in grp])
        else: yp = rng.permutation(y)
        null.append(score(X, yp, grp))
    null = np.array(null); p = float((1 + (null >= obs).sum()) / (1 + len(null))); thr = float(np.percentile(null, 95))
    rep = {"contrast": a[1], "n_windows": int(len(y)), "n_groups": int(len(np.unique(grp))), "classes": {c: int((y == c).sum()) for c in np.unique(y)}, "balanced_accuracy": obs, "null_mean": float(null.mean()), "null_p95": thr, "p_value": p, "pass": bool(obs > thr), "note": "pass = above the permutation null; this is evidence the EEG carries label information, not a decoding-accuracy claim"}
    json.dump(rep, open(a[2], "w"), indent=1); print(json.dumps(rep))
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
