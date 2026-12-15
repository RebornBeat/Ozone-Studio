#!/usr/bin/env python3
"""MEASURE THE JUDGE SITES (2026-12-15; EDITED, not run: it needs a running host and the graph tool server): a judge is a model answering yes or no, so its accuracy is measured, never assumed
(master prompt 2b). Runs every case of tools/calibration/known_answers/judge_sites.json through the host's strength-N vote chain (POST /judge/yes_no) by calling the graph tool server's
`judge_yes_no` tool (graph-mcp, 127.0.0.1:3289, /call): the tool server holds the internal token, THIS SCRIPT NEVER SEES IT (no script uses the token).
For each site it reports: cases, answered, "no judgment obtained" (counted apart: never read as NO or as YES), agreement with the definition-derived answer, the yes-rate on the YES
class and on the NO class, and EVERY miss with the question and context the judge saw. A site that fails (agreement below 100 % on its known answers) is NOT trusted to remove
anything: it stays a nominator, its items stay marked unjudged, and the site is refined and re-measured.
usage:  python3 -I tools/calibration/measure_judge_sites.py [--n 3] [--site isomer_review] [--url http://127.0.0.1:3289] [--out report.json]
        --n   the vote strength N the host uses (default: the host's own); repeat with different N to measure the strength-N result, not only single votes.
Which model answered is in the host's own model ledger (model_calls); run the sweep once per chain order (BitNet first, then the others) to measure the weakest model too."""
import argparse, collections, json, os, sys, time, urllib.request

ap = argparse.ArgumentParser()
ap.add_argument("--n", type=int, default=None); ap.add_argument("--site", default=None)
ap.add_argument("--url", default=os.environ.get("OZONE_GRAPH_URL", "http://127.0.0.1:3289")); ap.add_argument("--out", default=None)
a = ap.parse_args()
cases = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "known_answers", "judge_sites.json")))["cases"]
if a.site: cases = [c for c in cases if c["site"] == a.site]

def ask(c):
    body = {"tool": "judge_yes_no", "input": {"site": c["site"], "question": c["question"], "context": c["context"], **({"n": a.n} if a.n else {})}}
    req = urllib.request.Request(a.url + "/call", data=json.dumps(body).encode(), headers={"content-type": "application/json"})
    try:
        r = json.load(urllib.request.urlopen(req, timeout=3600))   # never killed for time: a slow local model is waited for
    except Exception as e:
        return None, f"tool server not reachable: {e}"
    if not r.get("success"): return None, str(r.get("error"))
    return (r.get("output") or {}).get("answer"), None

per = collections.defaultdict(lambda: collections.Counter()); misses = []; none_reasons = collections.Counter()
t0 = time.time()
for c in cases:
    ans, err = ask(c); s = per[c["site"]]; s["cases"] += 1; s[f"expected_{c['expected']}"] += 1
    if ans not in ("YES", "NO"):
        s["no_judgment"] += 1; none_reasons[err or "no answer"] += 1; continue
    s["answered"] += 1; s[f"answered_{c['expected']}"] += 1
    if ans == "YES": s[f"said_yes_on_{c['expected']}"] += 1
    if ans == c["expected"]: s["agree"] += 1
    else: s["miss"] += 1; misses.append({"site": c["site"], "expected": c["expected"], "got": ans, "context": c["context"], "why_expected": c["why"]})
rows = []
for site, s in per.items():
    ans = s["answered"]; ey, en = s["answered_YES"], s["answered_NO"]
    rows.append({"site": site, "cases": s["cases"], "answered": ans, "no_judgment_obtained": s["no_judgment"], "agreement": f"{s['agree']}/{ans}" if ans else "none answered",
        "yes_rate_on_YES_cases": f"{s['said_yes_on_YES']}/{ey}", "yes_rate_on_NO_cases": f"{s['said_yes_on_NO']}/{en}", "misses": s["miss"],
        "passes_known_answers": bool(ans) and s["miss"] == 0 and s["no_judgment"] == 0})
print(f"{'site':26} {'cases':>5} {'answered':>8} {'no-judgment':>11} {'agreement':>10} {'yes|YES':>8} {'yes|NO':>7} {'misses':>6}  trusted-to-remove")
for r in rows: print(f"{r['site']:26} {r['cases']:>5} {r['answered']:>8} {r['no_judgment_obtained']:>11} {r['agreement']:>10} {r['yes_rate_on_YES_cases']:>8} {r['yes_rate_on_NO_cases']:>7} {r['misses']:>6}  {'yes' if r['passes_known_answers'] else 'NO: stays a nominator'}")
for m in misses: print("MISS", json.dumps(m, ensure_ascii=False)[:420])
if none_reasons: print("no judgment obtained, because:", dict(none_reasons))
print(f"elapsed {time.time() - t0:.0f} s")
if a.out: json.dump({"n": a.n, "rows": rows, "misses": misses, "no_judgment_reasons": none_reasons}, open(a.out, "w"), indent=1)
