#!/usr/bin/env python3
"""Z1 (written 2026-11-25, EDITED — not run): REBUILD the speech baselines from EVERY window of EVERY training recording — no window cap (the old baseline used <= 3 windows of 12 s per recording: 39 speakers / 72 windows), per-speaker medians (every speaker counts once), partitions by sex, corpus and
language|sex, measured by the NATIVE engine (`Describe`, acoustics-4: validated 10 kHz formants). Held-out speakers (OZONE_EXCLUDE_SPEAKERS) are excluded from the baseline the voice is built from; run again WITHOUT the exclusion list into a separate file to describe the held-out set. Resumable (rows file), 4 workers.
Usage: remeasure_baselines.py <out_rows.jsonl> <out_baseline.json> <manifest.jsonl> [...] [--workers 4] [--win-s 12]"""
import json, os, sys, concurrent.futures as cf
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "ears-mcp"))
import baseline_native as CB   # 2026-11-26: the NATIVE helpers only (was corpus_baseline, which imports the legacy Python measurement)
BIN = os.environ.get("OZONE_AUDIO_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "pipelines", "release", "audio"))
def main(a):
    nonspeech = "--nonspeech" in a; a = [x for x in a if x != "--nonspeech"]   # H16: non-speech classes (species, environments, instruments) measured through the same all-windows path with the band-aware descriptors
    w = int(a[a.index("--workers") + 1]) if "--workers" in a else 4; win = float(a[a.index("--win-s") + 1]) if "--win-s" in a else 12.0
    a = [x for i, x in enumerate(a) if x not in ("--workers", "--win-s") and not (i and a[i - 1] in ("--workers", "--win-s"))]
    rows_p, base_p, mans = os.path.expanduser(a[0]), os.path.expanduser(a[1]), [os.path.expanduser(x) for x in a[2:]]
    ex = set(json.load(open(os.environ["OZONE_EXCLUDE_SPEAKERS"]))) if os.environ.get("OZONE_EXCLUDE_SPEAKERS") else set()
    done = set(); 
    if os.path.exists(rows_p):
        for l in open(rows_p):
            try: r = json.loads(l); done.add(r.get("path"))
            except Exception: pass
    todo = []
    for mp in mans:
        for l in open(mp):
            r = json.loads(l)
            if r["speaker"] in ex or r["audio_path"] in done: continue
            todo.append({"path": r["audio_path"], "speaker": r["speaker"], "language": r.get("language", "en"), "sex": r.get("sex"), "corpus": r.get("corpus"), "license": r.get("license"), **{k: r[k] for k in ("domain", "class", "profile") if r.get(k)}})
    print(len(todo), "recordings to measure (all windows; held-out excluded:", len(ex), "speakers)", flush=True)
    def one(m): return CB.engine_rows(BIN, m, win, 1000, nonspeech)   # 1000 windows >= any utterance: NO cap
    n = 0
    with open(rows_p, "a") as fo, cf.ThreadPoolExecutor(max_workers=w) as ex_:
        for rows in ex_.map(one, todo):
            for r in rows: fo.write(json.dumps(r) + "\n")
            n += 1
            if n % 500 == 0: fo.flush(); print(n, "recordings", flush=True)
    base = CB.aggregate(rows_p, base_p); print("baseline:", base["speakers"], "speakers,", base["windows"], "windows ->", base_p)
    print({k: v["speakers"] for k, v in (base.get("by_language_sex") or {}).items()})
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 4 else print(__doc__)
