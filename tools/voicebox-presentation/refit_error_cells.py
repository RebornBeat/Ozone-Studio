#!/usr/bin/env python3
"""F4 (written 2026-11-25, EDITED — not run): the VOICE analysis-by-synthesis FEEDBACK LOOP. Input: the native recogniser's per-cell error attribution of our renders
(native_asr_eval.py --renders → <out>.cells.json). Steps: (1) take every cell with ≥ 1 attributed error (no cap; ordered by count); (2) re-fit ONLY those cells' trajectories
from the aligned graph (fit_trajectories.py with OZONE_FIT_ONLY_CELLS) into a CANDIDATE table — the installed table is not touched; (3) merge the candidate cells over a copy
of the installed table; (4) hand the merged table to the ladder (ladder.py rung with `--table`) — the candidate is ADOPTED only when the held-out WER interval improves
(gate); otherwise it is recorded as rejected. Every run is a graph Run record. Evidence is independent of the render: the cells are re-fit from HUMAN aligned speech.
Usage: refit_error_cells.py <cells.json> <phones_cache.json> <installed_table.json> <out_dir> <graph_container_id> [...] [--class female|male --sexmap s.json]"""
import json, os, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
def main(a):
    cells_p, cache, installed, out = a[0], a[1], a[2], os.path.expanduser(a[3]); rest = a[4:]; os.makedirs(out, exist_ok=True)
    cells = json.load(open(cells_p))["error_cells"]; keys = [k for k, n in sorted(cells.items(), key=lambda kv: -kv[1]) if n > 0]
    if not keys: print("no error cells — nothing to re-fit"); return
    only = os.path.join(out, "only_cells.json"); json.dump(keys, open(only, "w"))
    cand = os.path.join(out, "candidate_trajectories.json")
    r = subprocess.run([sys.executable, os.path.join(HERE, "fit_trajectories.py"), cache, cand, *rest], env={**os.environ, "OZONE_FIT_ONLY_CELLS": only}, capture_output=True, text=True)
    if r.returncode: raise SystemExit(f"targeted re-fit failed: {r.stderr[-400:]}")
    base = json.load(open(installed)); c = json.load(open(cand)); merged = json.loads(json.dumps(base)); changed = []
    tr = merged.setdefault("transitions", {})
    for sec in ("onset", "offset"):
        for k, v in (c.get("transitions", {}).get(sec) or {}).items():
            if tr.setdefault(sec, {}).get(k) != v: changed.append(f"{sec}:{k}"); tr[sec][k] = v
    mp = os.path.join(out, "merged_table.json"); json.dump(merged, open(mp, "w"), indent=1)
    rep = {"error_cells": len(keys), "cells_refit": len(changed), "changed": changed, "candidate_table": mp, "installed_table_untouched": installed,
           "next": f"ladder.py f4 --table {mp} (adopt only if the held-out WER interval improves)", "evidence": "human aligned speech on the graph (independent of the render)"}
    json.dump(rep, open(os.path.join(out, "f4_report.json"), "w"), indent=1); print(json.dumps({k: rep[k] for k in ("error_cells", "cells_refit", "next")}))
    subprocess.run([sys.executable, os.path.join(HERE, "record_run.py"), "campaign", os.path.join(out, "f4_report.json"), "--run-name", "f4-error-cell-refit", "--campaign", "voice-feedback"])
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 6 else print(__doc__)
