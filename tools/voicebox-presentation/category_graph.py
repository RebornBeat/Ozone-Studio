#!/usr/bin/env python3
"""Commons category GRAPH walk (written 2026-11-23): instead of keyword-searching category names (which returned Seattle for 'seal' and alarm clocks for 'bat'), traverse the category
tree from known roots along real SubcategoryOf relationships, record the nodes/edges + file counts, and leave the JUDGMENT 'is this category a collection of real recordings of class X?'
to a model call site (yes/no, strength-N) fed with the category path and sample member titles. Output: JSON {nodes:[{title,files,subcats}], edges:[[parent,child]]}.
Usage: category_graph.py <root> [<depth>] [<out.json>]   (paced; HTTP 429 -> back off)"""
import json, os, sys, time, urllib.error
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import commons
def call(**kw):
    for k in range(5):
        try: return commons.api(**kw)
        except urllib.error.HTTPError as e:
            if e.code == 429: time.sleep(25 * (k + 1)); continue
            return None
        except Exception: time.sleep(4)
def walk(root, depth=2, pace=2.5):
    nodes = {}; edges = []; frontier = [(root, 0)]
    while frontier:
        t, d = frontier.pop(0)
        if t in nodes: continue
        time.sleep(pace)
        info = call(action="query", titles=t, prop="categoryinfo")
        ci = {}
        if info:
            for p in info["query"]["pages"].values(): ci = p.get("categoryinfo", {})
        sub = []
        time.sleep(pace)
        r = call(action="query", list="categorymembers", cmtitle=t, cmtype="subcat", cmlimit=200)
        if r: sub = [m["title"] for m in r["query"]["categorymembers"]]
        nodes[t] = {"title": t, "files": ci.get("files", 0), "subcats": ci.get("subcats", len(sub)), "depth": d}
        for s in sub:
            edges.append([t, s])
            if d + 1 <= depth: frontier.append((s, d + 1))
        print(("  " * d) + t, nodes[t]["files"], "files", len(sub), "subcats", flush=True)
    return {"root": root, "nodes": list(nodes.values()), "edges": edges}
if __name__ == "__main__":
    g = walk(sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 2)
    if len(sys.argv) > 3: json.dump(g, open(sys.argv[3], "w"), indent=1)
