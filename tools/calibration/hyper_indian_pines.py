#!/usr/bin/env python3
"""Real-data check of hyperspectral MapChemistry on AVIRIS Indian Pines: reference = mean spectrum of a labelled class; the RELEASE
pipeline's angle map is compared with numpy's, and scored by how well a small angle picks out that class (ROC area).
usage (repo root): tools/cerebrix-mcp/.venv/bin/python -I tools/calibration/hyper_indian_pines.py"""
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__)))
import isolate  # noqa: F401  (never write into the live data folder)
import json, os, subprocess, tempfile
import numpy as np
from scipy.io import loadmat
from scipy.stats import rankdata

REAL = os.path.expanduser("~/ozone-data/real/hyper")
pick = lambda f, n: next(v for k, v in loadmat(f"{REAL}/{f}").items() if not k.startswith("__") and np.ndim(v) == n)
cube = pick("Indian_pines_corrected.mat", 3).astype(np.float32)      # line, sample, band
truth = pick("Indian_pines_gt.mat", 2)
bsq = np.moveaxis(cube, 2, 0).tolist()                               # band, line, sample
classes = sorted((c for c in np.unique(truth) if c), key=lambda c: -(truth == c).sum())[:3]
for c in classes:
    reference = cube[truth == c].mean(axis=0).astype(np.float64)
    action = {"type": "MapChemistry", "graph_id": 0, "target_chemicals": [f"class {c}"], "mapping_method": {"Custom": "spectral angle"},
              "cube": bsq, "references": [reference.tolist()]}
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
        json.dump(action, f)
    out = subprocess.run(["target/pipelines/release/hyperspectral", "--input", "@" + f.name], capture_output=True, text=True, timeout=600)
    os.unlink(f.name)
    reply = json.loads(out.stdout.strip().splitlines()[-1])
    if not reply.get("success"):
        raise SystemExit(f"pipeline failed: {reply.get('error')} {out.stderr[-300:]}")
    ours = np.array(reply["chemical_map"]["concentration_grid"], dtype=np.float64)
    x = cube.astype(np.float64)
    want = np.degrees(np.arccos(np.clip(x @ reference / (np.linalg.norm(x, axis=2) * np.linalg.norm(reference)), -1, 1)))
    labelled, mine = truth > 0, truth == c
    ranks = rankdata(-ours[labelled])
    n1, n0 = mine[labelled].sum(), (~mine[labelled]).sum()
    auc = (ranks[mine[labelled]].sum() - n1 * (n1 + 1) / 2) / (n1 * n0)
    print(f"class {c}: {int(mine.sum())} pixels | max difference from numpy {np.abs(ours - want).max():.4f} deg | ROC area {auc:.3f}")
