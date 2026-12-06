#!/usr/bin/env python3
"""BUILD 2a: relabel the register rows this batch closes, then recount the register by script.

usage: register_close_2a.py            (dry run: prints what would change and the recounted totals)
       register_close_2a.py apply      (writes the file)
Guards: a target row must still carry the label DROPPED and the build column 2, or the script refuses.
"""
import re
import sys
from collections import Counter

PATH = "docs/evidence/full-review/STATIC_VS_CALL_SITES_2026-12-05.md"
# register line -> what closes it (the description of what the arm DID stays; this is appended)
TARGETS = {
    200: "CAD `AnalyzeToleranceChain`",
    221: "radar `WeatherCellsAbove` / `SARFeaturesInRegion`",
    224: "electromagnetic `AnalyzeAntennaPattern`",
    228: "haptic `ComputeContactGeometry`",
    252: "biology `AnalyzeCommunity`",
    253: "biology `PathwayEnrichment`",
    254: "biology `CellTypesByTissue` / `SpeciesByHabitat`",
    258: "depth `ClassifyClusters`",
    259: "depth `DetectChanges`",
    266: "BCI `ExtractP300`",
    286: "code `CheckConflicts`",
    289: "math `BuildScopeTree`",
}
EXTRA = {
    224: " — and more than the row said: the synthesis claimed the declared beamwidth and used the gain alone (every synthesised pattern was a 90° plain cosine), and the 3 dB measure spanned the whole circle for a main lobe at 0°",
}
apply = len(sys.argv) > 1 and sys.argv[1] == "apply"
lines = open(PATH, encoding="utf-8").read().split("\n")


def cells(line):
    return [c.strip() for c in line.strip().strip("|").split("|")]


def join(cs):
    return "| " + " | ".join(cs) + " |"


changed = 0
for ln, who in TARGETS.items():
    row = lines[ln - 1]
    cs = cells(row)
    if cs[2] != "DROPPED" or cs[5] != "2":
        sys.exit(f"REFUSED line {ln}: label {cs[2]!r}, build {cs[5]!r} — expected DROPPED / 2 ({who})")
    if who.split("`")[1] not in cs[1]:
        sys.exit(f"REFUSED line {ln}: the row names {cs[1]!r}, not {who}")
    cs[2] = "REAL (was DROPPED)"
    cs[4] = cs[4] + EXTRA.get(ln, "") + " — closed in BUILD 2a (§7.3; edited, not compiled, not tested)"
    cs[5] = "—"
    new = join(cs)
    print(f"L{ln}: {cs[0]} {cs[1][:50]}")
    if new != row:
        changed += 1
    lines[ln - 1] = new

# recount: every register table row (four tables) between the first header and the totals paragraph
first = next(i for i, l in enumerate(lines) if l.startswith("| pipeline | action | label | line |"))
last = next(i for i, l in enumerate(lines) if l.startswith("**Totals, counted from the tables above by script"))
rows = []
for l in lines[first:last]:
    if l.startswith("|") and not l.startswith("|---") and not l.startswith("| pipeline | action | label"):
        rows.append(cells(l))
first_label = Counter(c[2].split(" (was")[0] for c in rows)
build = Counter(c[5] for c in rows)
closed = sum(1 for c in rows if c[2].startswith("REAL"))
open_by_build = Counter(c[5] for c in rows if not c[2].startswith("REAL"))
print(f"\nregister rows: {len(rows)}")
print("by first label:", dict(first_label))
print("closed rows:", closed, "| still open by build column:", dict(open_by_build))
left_dropped = [(i, c[0], c[1]) for i, c in enumerate(rows) if c[2].startswith("DROPPED")]
print("DROPPED rows still open:", [(first + 2 + i + k, a, b[:40]) for k, (i, a, b) in enumerate(left_dropped)] or "none")
if apply:
    open(PATH, "w", encoding="utf-8").write("\n".join(lines))
    print(f"\nWRITTEN: {changed} register rows relabelled")
else:
    print(f"\nDRY RUN: {changed} register rows would change (run with `apply` to write)")
