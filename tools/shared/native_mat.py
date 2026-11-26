"""NATIVE .mat reading for the Python tools (written 2026-11-25, EDITED — not run): calls the EEG pipeline's `ReadMat` (shared/matfile.rs, MATLAB Level-5,
compressed elements included) instead of scipy.io.loadmat. Conversion: numeric → numpy array reshaped to `dims` in COLUMN-MAJOR order (same values and shape as
scipy); char → str; struct 1×1 → dict of fields; struct array → list of dicts (column-major order); cell → list (column-major order); unsupported classes raise with
the native reader's reason (never silently None). v7.3 (HDF5) files are refused by the native reader with that reason (recorded gap)."""
import json, os, subprocess
import numpy as np
BIN = os.environ.get("OZONE_EEG_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "eeg"))
def _conv(v):
    c = v.get("class")
    if c == "char": return v["text"]
    if c == "struct":
        els = [{k: _conv(x) for k, x in e.items()} for e in v["elements"]]
        return els[0] if len(els) == 1 else els
    if c == "cell": return [_conv(x) for x in v["items"]]
    if c == "unsupported": raise ValueError(f"native .mat reader: {v.get('reason')}")
    dims = [int(d) for d in v["dims"]] or [0]
    a = np.asarray(v["data"], dtype=float).reshape(dims, order="F") if np.prod(dims) == len(v["data"]) else np.asarray(v["data"], dtype=float)
    return a
def loadmat(path):
    p = subprocess.run([BIN], input=json.dumps({"action": {"type": "ReadMat", "path": os.path.abspath(os.path.expanduser(path))}}), capture_output=True, text=True, timeout=3600)
    try: j = json.loads(p.stdout)
    except Exception: raise RuntimeError(f"native ReadMat returned no JSON for {path}: {(p.stderr or p.stdout)[:300]}")
    if not j.get("success"): raise RuntimeError(f"native ReadMat failed for {path}: {j.get('error')}")
    return {k: _conv(v) for k, v in (j.get("result") or {}).items()}
