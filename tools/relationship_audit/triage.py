#!/usr/bin/env python3
"""K16 (written 2026-11-25, EDITED): TRIAGE every declared-but-never-emitted relationship type (emission_baseline.json minus reserved_edge_types.json) into the three classes the emission edits (K17) need. FIRST-PASS CLASSIFICATION BY NAME — a heuristic to order the work, NOT a verdict: each type is confirmed (or moved) when its call site is read in K17. Classes:
  DERIVE   — follows from data the builder already holds (order, time overlap, containment, adjacency, membership): emit it in the builder, like J2–J4.
  CROSS    — needs ANOTHER modality's graph or a conversion pass (fusion, export, description, caption, code link): written by the cross-modal / link pass, not the builder; listed in reserved_edge_types.json once confirmed.
  ANALYSIS — needs a computed product or property the analysis may not carry yet (a detection, a physical quantity, a classification): emit when the analysis step produces it; else a measurement gap (Measure/K14).
Writes docs/EMISSION_TRIAGE_K16_2026-11-25.md (every type listed, no omission) and prints counts. Usage: triage.py"""
import json, os, re
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.join(HERE, "..", "..")
base = json.load(open(os.path.join(HERE, "emission_baseline.json")))
res = json.load(open(os.path.join(ROOT, "assets", "pipelines", "modalities", "reserved_edge_types.json"))).get("reserved", {})
DERIVE = re.compile(r"(Precedes|Follows|Overlaps|During|Contains|PartOf|ContainedBy|Adjacent|NextTo|Before|After|ChildOf|ParentOf|Between|Within|SubsetOf|MemberOf|Encloses|Intersects|Touches|Neighbo|Sequence|Then|Order|Hierarch|Group|Belongs)", re.I)
CROSS = re.compile(r"(Described|Text|Caption|Image|Audio|Sound|Video|Code|Mesh|Cad|Pcb|Fused|ExportsTo|ImplementedIn|VisualizedAs|Modality|From\d{2,3}|\d{3}$|Georef|GeoRef|Linked|Cross|Bridge|Syncs|Synchron|Sonif|Render)", re.I)
def cls(t): return "CROSS" if CROSS.search(t) else ("DERIVE" if DERIVE.search(t) else "ANALYSIS")
lines = ["# Emission triage K16 — declared but never emitted (first-pass by NAME; confirm at each call site in K17)", "", f"Generated from tools/relationship_audit/emission_baseline.json minus reserved_edge_types.json. Classes: DERIVE (emit in the builder), CROSS (cross-modal/link pass), ANALYSIS (needs a computed product / measurement). **This is a heuristic ordering of work, not a verdict.**", ""]
tot = {"DERIVE": 0, "CROSS": 0, "ANALYSIS": 0}; summ = []
for m in sorted(base):
    types = [t for t in base[m] if t not in res.get(m, {})]
    if not types: continue
    by = {"DERIVE": [], "CROSS": [], "ANALYSIS": []}
    for t in types: by[cls(t)].append(t)
    for k in by: tot[k] += len(by[k])
    summ.append((m, len(types), {k: len(v) for k, v in by.items()}))
    lines += [f"## {m} — {len(types)} types", ""] + [f"- **{k}** ({len(v)}): " + ", ".join(v) for k, v in by.items() if v] + [""]
lines = lines[:4] + ["| modality | never emitted | DERIVE | CROSS | ANALYSIS |", "|---|---|---|---|---|"] + [f"| {m} | {n} | {c['DERIVE']} | {c['CROSS']} | {c['ANALYSIS']} |" for m, n, c in summ] + [f"| **total** | **{sum(n for _, n, _ in summ)}** | **{tot['DERIVE']}** | **{tot['CROSS']}** | **{tot['ANALYSIS']}** |", ""] + lines[4:]
open(os.path.join(ROOT, "docs", "EMISSION_TRIAGE_K16_2026-11-25.md"), "w").write("\n".join(lines) + "\n"); print(tot, sum(tot.values()))
