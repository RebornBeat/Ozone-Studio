#!/usr/bin/env python3
"""FLAT -> GRAPH, sample-independent (2026-12-15). tools/calibration/graph_coverage.py reports "nothing missing" from the fields a SAMPLE RUN happens to produce, and it said so for sound while the
tonal contours never reached the graph. This reads the SOURCE instead: for each modality crate, every `pub` field of its analysis-result structure(s), cross-referenced with what the graph builder
(`create_graph` and everything it is given) actually mentions: `.field`, `"field"` (the supplied / typed lists), or `field:` in the builder's body. A field never mentioned there is a declared part of
the analysis that cannot reach the graph. It lists them; it decides nothing (a field may reach the graph through a helper this heuristic cannot follow: read the line before acting).
usage: python3 -I tools/calibration/analysis_fields_vs_graph.py [modality ...]"""
import os, re, sys
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "assets", "pipelines", "modalities")
want = set(sys.argv[1:])
total = 0
for m in sorted(os.listdir(root)):
    f = os.path.join(root, m, "main.rs")
    if not os.path.isfile(f) or (want and m not in want): continue
    s = open(f, encoding="utf-8", errors="replace").read()
    structs = {}
    for sm in re.finditer(r"pub struct (\w*(?:Analysis|AnalysisResult|Result))\s*\{(.*?)\n\}", s, re.S):
        if not re.search(r"Analysis", sm.group(1)): continue
        fields = re.findall(r"^\s*pub (\w+):", sm.group(2), re.M)
        if len(fields) >= 3: structs[sm.group(1)] = fields
    cg = re.search(r"\n(?:pub )?(?:async )?fn create_graph\b.*?(?=\n(?:pub )?(?:async )?fn |\n#\[cfg\(test\)\]|\Z)", s, re.S)
    if not structs or not cg: print(f"{m:16} (no analysis struct or no create_graph found by the heuristic)"); continue
    body = cg.group(0)
    # the supplied / typed lists name fields as strings: they count as reaching the graph (as records)
    for name, fields in structs.items():
        miss = [x for x in fields if not re.search(rf"\.{x}\b|\"{x}\"|\b{x}\s*:", body)]
        # a field also counts when a helper called from create_graph reads it: look for `.field` anywhere outside the struct and the action handlers is too noisy; list and let the reader decide
        if miss: total += len(miss); print(f"{m:16} {name}: {len(miss)} of {len(fields)} fields not mentioned by create_graph: {', '.join(miss[:14])}{' ...' if len(miss) > 14 else ''}")
print("TOTAL fields not mentioned:", total)
