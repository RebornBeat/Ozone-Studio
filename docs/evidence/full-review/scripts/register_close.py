#!/usr/bin/env python3
"""Relabel the register rows one batch closes, then recount the register by script.

usage: register_close.py <batch label> <expected label> <line>:<who>[:<extra note>] ... [apply]
  (dry run by default; `apply` writes the document)

A target row must still carry the expected label and a build column, or the script refuses — so a
batch cannot be recorded twice. The description of what the arm DID stays; the batch is appended.
The recount prints the register by first label and by build step, and the rows still open.
"""
import sys
from collections import Counter

PATH = "docs/evidence/full-review/STATIC_VS_CALL_SITES_2026-12-05.md"


def cells(line):
    return [c.strip() for c in line.strip().strip("|").split("|")]


def join(cs):
    return "| " + " | ".join(cs) + " |"


def main(argv):
    if len(argv) < 3:
        sys.exit(__doc__)
    batch, expected = argv[1], argv[2]
    apply = argv[-1] == "apply"
    targets = argv[3:-1] if apply else argv[3:]
    lines = open(PATH, encoding="utf-8").read().split("\n")
    changed = 0
    for spec in targets:
        parts = spec.split(":", 2)
        ln, who = int(parts[0]), parts[1]
        extra = parts[2] if len(parts) > 2 else ""
        row = lines[ln - 1]
        cs = cells(row)
        if cs[2] != expected or cs[5] in ("—", ""):
            sys.exit(f"REFUSED line {ln}: label {cs[2]!r}, build {cs[5]!r} — expected {expected!r} and a build step ({who})")
        if who.split("`")[1] not in cs[1]:
            sys.exit(f"REFUSED line {ln}: the row names {cs[1]!r}, not {who}")
        cs[2] = f"REAL (was {expected})"
        cs[4] = cs[4] + (f" — and more than the row said: {extra}" if extra else "") + f" — closed in {batch} (§7.3; edited, not compiled, not tested)"
        cs[5] = "—"
        new = join(cs)
        print(f"L{ln}: {cs[0]} {cs[1][:52]}")
        changed += new != row
        lines[ln - 1] = new
    first = next(i for i, l in enumerate(lines) if l.startswith("| pipeline | action | label | line |"))
    last = next(i for i, l in enumerate(lines) if l.startswith("**Totals, counted from the tables above by script"))
    rows = [cells(l) for l in lines[first:last]
            if l.startswith("|") and not l.startswith("|---") and not l.startswith("| pipeline | action | label")]
    by_label = Counter(c[2].split(" (was")[0] for c in rows)
    closed = sum(1 for c in rows if c[2].startswith("REAL"))
    open_by_build = Counter(c[5] for c in rows if not c[2].startswith("REAL"))
    print(f"\nregister rows: {len(rows)}")
    print("by first label:", dict(by_label))
    print("closed rows:", closed, "| still open by build column:", dict(open_by_build))
    print("first-label totals: INVENTED", by_label["INVENTED"], "| ECHO", by_label["ECHO"], "| DROPPED", by_label["DROPPED"],
          "| CANNED", by_label["CANNED"], "| REAL", by_label["REAL"])
    if apply:
        open(PATH, "w", encoding="utf-8").write("\n".join(lines))
        print(f"\nWRITTEN: {changed} register rows relabelled")
    else:
        print(f"\nDRY RUN: {changed} register rows would change (add `apply` to write)")


main(sys.argv)
