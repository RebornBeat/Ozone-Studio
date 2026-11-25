#!/usr/bin/env python3
"""K17 worklist (written 2026-11-25, EDITED): for every ANALYSIS-class never-emitted relationship type, look in the modality's own source for FIELDS (`pub <field>:`) whose names share a word with the type name. A hit means the analysis may already CARRY the product and the edge can be emitted at the node/edge call site (verify by reading it); no hit means the product is absent (a measurement gap — K14-style Measure first). Heuristic by words, never a verdict. Writes docs/EMISSION_CANDIDATES_K17_2026-11-25.md. Usage: product_candidates.py"""
import json, os, re
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.join(HERE, "..", ".."); MOD = os.path.join(ROOT, "assets", "pipelines", "modalities")
base = json.load(open(os.path.join(HERE, "emission_baseline.json"))); res = json.load(open(os.path.join(MOD, "reserved_edge_types.json")))["reserved"]
STOP = {"of", "by", "to", "in", "at", "with", "from", "the", "is", "as", "for", "on", "and"}
words = lambda t: [w.lower() for w in re.findall(r"[A-Z][a-z]+|[A-Z]+(?![a-z])|\d+", t) if w.lower() not in STOP and len(w) > 2]
out = ["# K17 worklist — ANALYSIS-class types and the fields that may already carry their product (heuristic by words; verify at the call site)", ""]; tot = hit = 0
for m in sorted(base):
    src = os.path.join(MOD, m, "main.rs")
    if not os.path.exists(src): continue
    text = open(src).read(); fields = sorted(set(re.findall(r"pub ([a-z_][a-z0-9_]*):", text)))
    rows = []
    for t in base[m]:
        if t in res.get(m, {}): continue
        ws = words(t)
        if not ws: continue
        c = [f for f in fields if any(w in f for w in ws)]
        tot += 1; hit += bool(c); rows.append((t, c))
    if rows: out += [f"## {m}", ""] + [f"- `{t}` → " + (", ".join(f"`{x}`" for x in c[:8]) if c else "**no field shares a word — product absent (measurement gap)**") for t, c in rows] + [""]
out.insert(2, f"{hit} of {tot} types have at least one same-word field in their modality source (candidates); {tot - hit} have none.\n")
open(os.path.join(ROOT, "docs", "EMISSION_CANDIDATES_K17_2026-11-25.md"), "w").write("\n".join(out) + "\n"); print(hit, "of", tot)
