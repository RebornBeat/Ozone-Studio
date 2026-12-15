"""Run a RELEASE pipeline on one action and return its JSON reply (usage from tools/calibration/*.py, repo root)."""
import json, os, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import isolate  # noqa: F401  (test data folder, every variable)

R = os.path.expanduser("~/ozone-data/real")

def run(crate, action, timeout=None, wrap=True):   # no time limit: a slow run is finished and seen, never killed (2026-12-14)
    env = dict(os.environ)
    p = subprocess.run([f"target/pipelines/release/{crate}"], input=json.dumps({"action": action} if wrap else action), capture_output=True, text=True, timeout=timeout, env=env)
    out, start = p.stdout, p.stdout.find("{")
    while start >= 0:
        try:
            v, _ = json.JSONDecoder().raw_decode(out[start:])
            if "success" in v: return v
        except ValueError:
            pass
        start = out.find("{", start + 1)
    return {"success": False, "error": "no JSON reply: " + p.stderr[-300:]}

def find(v, key):
    if isinstance(v, dict):
        if key in v and v[key] is not None: return v[key]
        for x in v.values():
            r = find(x, key)
            if r is not None: return r
    elif isinstance(v, list):
        for x in v:
            r = find(x, key)
            if r is not None: return r
    return None
