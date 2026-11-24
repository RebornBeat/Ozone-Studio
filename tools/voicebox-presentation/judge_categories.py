#!/usr/bin/env python3
"""Judge Commons categories as 'real recordings of class X' (call site corpus_category_relevance; written 2026-11-24, NOT yet run). Input: a category-graph JSON from category_graph.py and a CLASS LIST
{ "Category:Audio files of animal sounds": {"domain":"mammal","class":"equid","profile":"horse"}, ...} — the CANDIDATES to judge (taken from graph positions, never from keyword matches). For each candidate the script builds the
context (path from the walk's root + up to 8 sample member titles) and asks the host's strength-N vote through the graph-mcp tool `judge_yes_no` (via /mcp/call — the tool server holds the internal token, not this script).
Output: the judgments file harvest_class.py reads: {category: {domain,class,profile,relevant,tokens,n}}.
Usage: judge_categories.py <category_graph.json> <candidates.json> <out_judgments.json> [--host http://127.0.0.1:50051]"""
import json, os, sys, time, urllib.request
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import commons
from category_graph import call
def path_to(g, t):
    par = {c: p for p, c in g["edges"]}; out = [t]
    while out[-1] in par and len(out) < 12: out.append(par[out[-1]])
    return " > ".join(reversed(out))
def ask(host, site, question, context, n=3):
    body = json.dumps({"tool": "judge_yes_no", "input": {"site": site, "question": question, "context": context, "n": n}, "agent": "claude-code"}).encode()
    r = urllib.request.urlopen(urllib.request.Request(host + "/mcp/call", data=body, headers={"content-type": "application/json"}), timeout=900)
    j = json.load(r); o = j.get("output", {}); o = o.get("output", o) if isinstance(o, dict) else o
    return o
def main(a):
    g = json.load(open(a[1])); cand = json.load(open(a[2])); outp = a[3]; host = a[a.index("--host") + 1] if "--host" in a else "http://127.0.0.1:50051"
    res = {}
    for cat, meta in cand.items():
        time.sleep(3)
        r = call(action="query", list="categorymembers", cmtitle=cat, cmtype="file", cmlimit=8)
        samples = [m["title"] for m in (r or {}).get("query", {}).get("categorymembers", [])]
        ctx = f"Category path: {path_to(g, cat)}\\nSample files: " + "; ".join(samples)
        q = f"Is this category a collection of real recordings of '{meta['class']}' ({meta['domain']}, {meta.get('profile','')}) sounds?"
        o = ask(host, "corpus_category_relevance", q, ctx)
        res[cat] = dict(meta, relevant=(o or {}).get("answer") == "YES", tokens=(o or {}).get("tokens"), n=(o or {}).get("n"), samples=samples)
        print(cat, res[cat]["relevant"], flush=True)
        json.dump(res, open(outp, "w"), indent=1, ensure_ascii=False)
if __name__ == "__main__":
    main(sys.argv) if len(sys.argv) >= 4 else print(__doc__)
