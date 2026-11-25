#!/usr/bin/env python3
"""H20 (written 2026-11-25, EDITED — not run): CAMPAIGN STATE for long runs (pause/resume, doctrine: a failure pauses and resumes from exactly there, never continues silently). A campaign file `~/ozone-data/voicebox/campaigns/<name>.json`
holds {name, created, steps:[{id, status: pending|running|done|failed, started, finished, outputs:{}, error}]}; `step(c, id)` is a context manager that marks the step running, records outputs, marks done — or failed with the error and RE-RAISES (the run stops at that step; the next invocation skips done steps and resumes at the failed/pending one).
Used by run_fit_all.sh (through `campaign.py run <name> <step> -- <command…>`) and by Python drivers. Also writes a graph-recordable summary (`campaign.py summary <name>` → JSON for the run_record extractor, H11)."""
import contextlib, json, os, subprocess, sys, time
D = os.path.expanduser("~/ozone-data/voicebox/campaigns")
def path(name): os.makedirs(D, exist_ok=True); return f"{D}/{name}.json"
def load(name):
    p = path(name)
    return json.load(open(p)) if os.path.exists(p) else {"name": name, "created": time.strftime("%Y-%m-%d %H:%M:%S"), "steps": []}
def save(c): json.dump(c, open(path(c["name"]), "w"), indent=1)
def get(c, sid):
    for s in c["steps"]:
        if s["id"] == sid: return s
    s = {"id": sid, "status": "pending", "outputs": {}}; c["steps"].append(s); return s
@contextlib.contextmanager
def step(c, sid, outputs=None):
    s = get(c, sid)
    if s["status"] == "done": yield None; return          # resume: finished steps are skipped by the caller checking `is None`
    s.update(status="running", started=time.strftime("%H:%M:%S"), error=None); save(c)
    try: yield s
    except BaseException as e: s.update(status="failed", error=repr(e)[:500], finished=time.strftime("%H:%M:%S")); save(c); raise
    s.update(status="done", finished=time.strftime("%H:%M:%S"), outputs=outputs or s.get("outputs", {})); save(c)
def main(a):
    if a[0] == "run":   # campaign.py run <name> <step> -- cmd…
        name, sid, cmd = a[1], a[2], a[a.index("--") + 1:]; c = load(name)
        with step(c, sid) as s:
            if s is None: print(f"[campaign {name}] step {sid}: already done — skipped"); return 0
            r = subprocess.run(cmd)
            if r.returncode != 0: raise SystemExit(r.returncode)
        return 0
    if a[0] == "summary": print(json.dumps(load(a[1]), indent=1)); return 0
    print(__doc__); return 1
if __name__ == "__main__": sys.exit(main(sys.argv[1:]) if len(sys.argv) >= 3 else (print(__doc__) or 1))
