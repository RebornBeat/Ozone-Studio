#!/usr/bin/env python3
"""H5/H20 (written 2026-11-25, EDITED — not run): MAP–REDUCE FAN-OUT over graph containers on N processes with CHECKPOINTS. `run(job_name, container_ids, worker, workers=N, reduce=merge_dicts, out_dir=...)`: each container is one task; `worker(container_id) -> {key: Sk | dict | int}` (a partial result built by streaming that container);
each finished task is checkpointed to `<out_dir>/<job>/<container>.json` (Sk serialised) — a re-run SKIPS finished containers (resume after a crash or a failure pause); the reducer merges all partials (exactly, via Sk) and returns the merged dict. A task that raises is recorded in `<out_dir>/<job>/failed.json` and the run FAILS LOUDLY at the end
(pause, never continue silently); nothing is sampled. The worker must be importable in the child (module-level function)."""
import concurrent.futures as cf, json, os, sys, time, traceback
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sketch import Sk, merge_dicts
def _enc(v):
    if isinstance(v, Sk): return {"__sk__": v.to_json()}
    if isinstance(v, dict): return {k: _enc(x) for k, x in v.items()}
    return v
def _dec(v):
    if isinstance(v, dict):
        if "__sk__" in v: return Sk.from_json(v["__sk__"])
        return {k: _dec(x) for k, x in v.items()}
    return v
def _task(args):
    worker, cid, path = args
    try:
        part = worker(cid); json.dump(_enc(part), open(path + ".tmp", "w")); os.replace(path + ".tmp", path); return cid, None
    except Exception as e: return cid, traceback.format_exc()[-2000:]
def run(job, containers, worker, workers=4, out_dir="~/ozone-data/voicebox/fanout", reduce=merge_dicts):
    d = os.path.join(os.path.expanduser(out_dir), job); os.makedirs(d, exist_ok=True); todo = [c for c in containers if not os.path.exists(f"{d}/{c}.json")]
    print(f"[fanout {job}] {len(containers)} containers, {len(containers) - len(todo)} already done (resume), {len(todo)} to run on {workers} workers", flush=True); failed = {}
    if todo:
        with cf.ProcessPoolExecutor(max_workers=workers) as ex:
            for cid, err in ex.map(_task, [(worker, c, f"{d}/{c}.json") for c in todo]):
                print(f"[fanout {job}] container {cid}: {'FAILED' if err else 'done'}", flush=True)
                if err: failed[cid] = err
    if failed: json.dump(failed, open(f"{d}/failed.json", "w"), indent=1); raise SystemExit(f"[fanout {job}] {len(failed)} container(s) failed — see {d}/failed.json (run again to resume; nothing was merged)")
    merged = {}
    for c in containers: merged = reduce(merged, _dec(json.load(open(f"{d}/{c}.json"))))
    return merged
