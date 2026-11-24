#!/usr/bin/env python3
"""Native detector trainer (written 2026-11-24): ONE small, dependency-light classifier (numpy softmax regression on log-mel statistics) for any labelled audio — language identification, sound classes (horse, rain, piano ...),
speaker-profile classes. It exists so the system can learn to recognise sounds NATIVELY from the captured corpora, with the HELD-OUT GATE of the keyword ML: a newly trained model replaces the working one only if it beats it on
held-out clips (split by source/speaker so the same speaker never sits on both sides). Features: 40-band log-mel mean, std and mean absolute delta over 4 s windows (120 numbers). NOT a deep model — a baseline that makes the
training/gating loop real; a CNN replaces `fit`/`predict` later behind the same files.
  train_detector.py train <manifest.jsonl> <label_key> <out_model.json> [--holdout 0.25] [--prev <model.json>]
      manifest rows: {"path","<label_key>", "speaker"|"source"}; label_key e.g. language | class.  Writes the model + metrics; with --prev it compares on the SAME held-out clips and REPORTS accept/reject.
  train_detector.py predict <model.json> <audio>   prints the label scores (probabilities are model outputs, not confidences about truth)
Model file: {"labels","mean","std","W","b","feature_spec","trained_on":n,"heldout":{"n","accuracy","per_label"},"data_hash"}."""
import hashlib, json, os, subprocess, sys
import numpy as np
SR = 16000
def load(path, seconds=12.0):
    out = "/tmp/_td_%d.raw" % os.getpid()
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", path, "-t", str(seconds), "-f", "f32le", "-ac", "1", "-ar", str(SR), out], check=True, timeout=120)
    return np.fromfile(out, dtype="<f4").astype(np.float64)
def mel_fb(n=40, nfft=512):
    f = lambda m: 700 * (10 ** (m / 2595) - 1); m = lambda h: 2595 * np.log10(1 + h / 700)
    pts = f(np.linspace(m(50), m(7800), n + 2)); b = np.floor((nfft + 1) * pts / SR).astype(int); fb = np.zeros((n, nfft // 2 + 1))
    for i in range(n):
        for k in range(b[i], b[i + 1]): fb[i, k] = (k - b[i]) / max(1, b[i + 1] - b[i])
        for k in range(b[i + 1], b[i + 2]): fb[i, k] = (b[i + 2] - k) / max(1, b[i + 2] - b[i + 1])
    return fb
FB = mel_fb()
def features(x):
    """log-mel mean/std/|delta| over the clip (windows of 4 s averaged)."""
    n, h = 400, 160
    if len(x) < n * 4: return None
    fr = np.array([x[i:i + n] * np.hanning(n) for i in range(0, len(x) - n, h)]); L = np.log(np.abs(np.fft.rfft(fr, 512)) ** 2 @ FB.T + 1e-8)
    keep = L.mean(axis=1) > np.percentile(L.mean(axis=1), 20); L = L[keep] if keep.sum() > 10 else L
    d = np.abs(np.diff(L, axis=0)).mean(axis=0) if len(L) > 1 else np.zeros(L.shape[1])
    return np.concatenate([L.mean(axis=0), L.std(axis=0), d])
def softmax(z): z = z - z.max(axis=1, keepdims=True); e = np.exp(z); return e / e.sum(axis=1, keepdims=True)
def fit(X, y, k, l2=1e-3, iters=400, lr=0.2):
    mean, std = X.mean(axis=0), X.std(axis=0) + 1e-6; Z = (X - mean) / std; W = np.zeros((Z.shape[1], k)); b = np.zeros(k); Y = np.eye(k)[y]
    for _ in range(iters):
        P = softmax(Z @ W + b); G = Z.T @ (P - Y) / len(Z) + l2 * W; W -= lr * G; b -= lr * (P - Y).mean(axis=0)
    return mean, std, W, b
def predict_rows(model, X):
    Z = (X - np.array(model["mean"])) / np.array(model["std"]); return softmax(Z @ np.array(model["W"]) + np.array(model["b"]))
def train(manifest, key, out, holdout=0.25, prev=None):
    rows = [json.loads(l) for l in open(manifest)]; feats, labels, groups = [], [], []
    for r in rows:
        try: f = features(load(r["path"]))
        except Exception: continue
        if f is None: continue
        feats.append(f); labels.append(r[key]); groups.append(r.get("speaker") or r.get("source") or r["path"])
    labs = sorted(set(labels)); y = np.array([labs.index(l) for l in labels]); X = np.array(feats)
    gs = sorted(set(groups)); rng = np.random.RandomState(0); rng.shuffle(gs); held = set(gs[:max(1, int(len(gs) * holdout))])
    te = np.array([g in held for g in groups]); tr = ~te
    if tr.sum() < 5 or te.sum() < 3 or len(set(y[tr])) < 2: raise SystemExit("not enough data for a train/held-out split by speaker/source")
    mean, std, W, b = fit(X[tr], y[tr], len(labs))
    model = {"labels": labs, "mean": mean.tolist(), "std": std.tolist(), "W": W.tolist(), "b": b.tolist(), "feature_spec": "log-mel40 mean/std/|delta|, 4 s windows averaged, 16 kHz", "trained_on": int(tr.sum())}
    P = predict_rows(model, X[te]); pred = P.argmax(axis=1); acc = float((pred == y[te]).mean())
    per = {l: {"n": int((y[te] == i).sum()), "accuracy": round(float((pred[y[te] == i] == i).mean()), 3)} for i, l in enumerate(labs) if (y[te] == i).sum()}
    model["heldout"] = {"n": int(te.sum()), "accuracy": round(acc, 4), "per_label": per, "chance": round(1 / len(labs), 4)}
    model["data_hash"] = hashlib.sha256(open(manifest, "rb").read()).hexdigest()[:16]
    verdict = {"accept": True, "reason": "no previous model"}
    if prev and os.path.exists(prev):
        pm = json.load(open(prev))
        if pm["labels"] == labs:
            pa = float((predict_rows(pm, X[te]).argmax(axis=1) == y[te]).mean()); verdict = {"accept": acc > pa, "reason": f"held-out accuracy {acc:.3f} vs previous {pa:.3f} on the same clips"}
        else: verdict = {"accept": False, "reason": "previous model has different labels; compare manually"}
    model["gate"] = verdict
    if verdict["accept"]: json.dump(model, open(out, "w"))
    print(json.dumps({"labels": labs, "heldout": model["heldout"], "gate": verdict}))
if __name__ == "__main__":
    a = sys.argv
    if len(a) >= 5 and a[1] == "train": train(a[2], a[3], a[4], float(a[a.index("--holdout") + 1]) if "--holdout" in a else 0.25, a[a.index("--prev") + 1] if "--prev" in a else None)
    elif len(a) >= 4 and a[1] == "predict":
        m = json.load(open(a[2])); f = features(load(a[3])); p = predict_rows(m, f[None, :])[0]; print(json.dumps({l: round(float(v), 4) for l, v in zip(m["labels"], p)}))
    else: print(__doc__)
