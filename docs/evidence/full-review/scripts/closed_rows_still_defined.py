#!/usr/bin/env python3
"""READ-ONLY. "Nothing dropped" — for every CLOSED register row, is the row's action still defined in its pipeline's NON-TEST code?

usage: closed_rows_still_defined.py <repo root>

A closed row is one whose label starts with REAL (it was INVENTED, ECHO, DROPPED or CANNED and was closed by making
it real). The row's action is the backticked name in its action cell; a hook row names the hook. "Still defined" = the
bare name occurs in `assets/pipelines/modalities/<pipeline>/main.rs` on at least one line outside `#[cfg(test)]` items.
A name that is missing is a DROPPED action and is printed for the eye; a name that is only mentioned is not proof the
arm is real — this answers one question, whether closing the row removed it. Text scan: it cannot see a name computed at
run time."""
import os, re, sys

ROOT = sys.argv[1]
os.chdir(ROOT)
REG = "docs/evidence/full-review/STATIC_VS_CALL_SITES_2026-12-05.md"


def strip_strings(l): return re.sub(r'"(?:\\.|[^"\\])*"', '""', l)


def test_mask(src):
    """True for lines that belong to a test item / module"""
    mask = [False] * len(src); i = 0
    while i < len(src):
        if src[i].strip() == "#[cfg(test)]":
            j = i + 1
            while j < len(src) and src[j].strip().startswith("#["): j += 1
            if j < len(src):
                mask[i] = mask[j] = True
                if src[j].rstrip().endswith("{"):
                    depth = 1
                    for k in range(j + 1, len(src)):
                        mask[k] = True
                        depth += strip_strings(src[k]).count("{") - strip_strings(src[k]).count("}")
                        if depth <= 0: break
                    i = j + 1; continue
                i = j + 1; continue
        i += 1
    return mask


lines = open(REG, encoding="utf-8").read().split("\n")
first = next(i for i, l in enumerate(lines) if l.startswith("| pipeline | action | label | line |"))
last = next(i for i, l in enumerate(lines) if l.startswith("**Totals, counted from the tables above by script"))
rows = [[c.strip() for c in l.strip().strip("|").split("|")] for l in lines[first:last]
        if l.startswith("|") and not l.startswith("|---") and not l.startswith("| pipeline | action")]

cache = {}
def production(pipeline):
    if pipeline not in cache:
        path = "assets/pipelines/modalities/%s/main.rs" % pipeline
        try:
            src = open(path, errors="replace").read().split("\n")
        except OSError:
            src = []
        m = test_mask(src)
        cache[pipeline] = [(i, l) for i, l in enumerate(src) if not m[i]]
    return cache[pipeline]

closed = dropped = 0
missing = []
for r in rows:
    if not r[2].startswith("REAL"): continue
    closed += 1
    names = re.findall(r"`([^`]+)`", r[1]) or [r[1]]
    for name in names:
        word = re.compile(r"(?<![A-Za-z0-9_])" + re.escape(name) + r"(?![A-Za-z0-9_])")
        hits = [i + 1 for i, l in production(r[0]) if word.search(l)]
        if not hits:
            dropped += 1
            missing.append((r[0], name, r[2]))

print("closed register rows: %d | action names checked: %d | missing from the pipeline's non-test code: %d" % (closed, sum(len(re.findall(r"`([^`]+)`", r[1])) or 1 for r in rows if r[2].startswith("REAL")), dropped))
for p, n, lab in missing:
    print("  MISSING %-12s %-34s (%s)" % (p, n, lab))
