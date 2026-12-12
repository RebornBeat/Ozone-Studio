#!/usr/bin/env python3
"""Record one reviewed batch in the three written records, by script.

usage: record_batch.py --recount "<when / what was recounted>" --real-list "<the REAL list>"
                     --hash <hash that fills the open placeholder> --row-file <file>
                     --tests-file <file> --checklist-file <file> [--new-hash "<text>"] [apply]

  register   docs/evidence/full-review/STATIC_VS_CALL_SITES_2026-12-05.md
               - the totals paragraph is rebuilt from the register table (rows parsed as
                 `register_close.py` parses them: between the header line and the totals line);
               - the ledger row that holds the open placeholder "(the commit after `…`)" gets it
                 replaced by --hash (the script refuses when there is not exactly one such row);
               - the ledger row in --row-file (ONE table line) is inserted after that row, the
                 literal @HASH@ in it replaced by --new-hash (default: the next placeholder,
                 "(the commit after `<hash>`)").
  TEST_ROWS   docs/evidence/full-review/TEST_ROWS_PER_EDIT.md — --tests-file appended at the end.
  CHECKLIST   CHECKLIST.md — --checklist-file appended at the end (additively; nothing rewritten).
Dry run unless the last argument is `apply`.
"""
import argparse
import re
import sys
from collections import Counter

ROOT = "docs/evidence/full-review/"
REGISTER = ROOT + "STATIC_VS_CALL_SITES_2026-12-05.md"
TEST_ROWS = ROOT + "TEST_ROWS_PER_EDIT.md"
CHECKLIST = "CHECKLIST.md"
PLACEHOLDER = re.compile(r"\(the commit after `[^`]*`\)")
TOTALS_START = "**Totals, counted from the tables above by script"
TAIL_START = " The two recurring families"


def cells(line):
    return [c.strip() for c in line.strip().strip("|").split("|")]


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--recount", required=True)
    ap.add_argument("--real-list", required=True)
    ap.add_argument("--hash", required=True)
    ap.add_argument("--row-file", required=True)
    ap.add_argument("--tests-file", required=True)
    ap.add_argument("--checklist-file", required=True)
    ap.add_argument("--new-hash", default=None)
    ap.add_argument("apply", nargs="?", default="")
    a = ap.parse_args()
    do = a.apply == "apply"

    text = read(REGISTER)
    lines = text.split("\n")
    first = next(i for i, l in enumerate(lines) if l.startswith("| pipeline | action | label | line |"))
    last = next(i for i, l in enumerate(lines) if l.startswith(TOTALS_START))
    rows = [cells(l) for l in lines[first:last]
            if l.startswith("|") and not l.startswith("|---") and not l.startswith("| pipeline | action | label")]
    # a compound label ("INVENTED + CANNED") counts by its first word, as every count in the register has
    first_label = lambda c: c[2].split(" (was")[0].split(" + ")[0]
    by_label = Counter(first_label(c) for c in rows)
    open_by_build = Counter(c[5] for c in rows if not c[2].startswith("REAL"))
    dropped = ", ".join(f"{c[0]} {c[1]} (DROPPED)" for c in rows if first_label(c) == "DROPPED")
    tail_at = lines[last].find(TAIL_START)
    if tail_at < 0:
        sys.exit("REFUSED: the totals line has no recurring-families tail to keep")
    tail = lines[last][tail_at:]
    step = lambda k: open_by_build[k] if open_by_build[k] else "none"
    new_totals = (
        f"**Totals, counted from the tables above by script (2026-12-05; recounted by script 2026-12-12 {a.recount}, "
        f"`scripts/register_close.py`):** {len(rows)} rows. By each row's first label: {by_label['INVENTED']} INVENTED, "
        f"{by_label['ECHO']} ECHO, {by_label['DROPPED']} DROPPED ({dropped}), {by_label['CANNED']} CANNED, {by_label['REAL']} REAL "
        f"(closed in the code and compiled and tested: none — {a.real_list}). By the build that closes those still open: "
        f"{step('1')} in step 1 (BUILD 2), {step('2')} in step 2 (BUILD 3), {step('3')} in step 3." + tail
    )

    open_rows = [i for i, l in enumerate(lines) if l.startswith("|") and PLACEHOLDER.search(l)]
    if len(open_rows) != 1:
        sys.exit(f"REFUSED: {len(open_rows)} ledger rows hold an open placeholder ({open_rows}); exactly one is needed")
    anchor = open_rows[0]
    new_hash = a.new_hash if a.new_hash is not None else f"(the commit after `{a.hash}`)"
    row = read(a.row_file).strip("\n")
    if row.count("\n") or not row.startswith("|") or row.count("|") != 4 or "@HASH@" not in row:
        sys.exit("REFUSED: --row-file must hold one table line of three cells with @HASH@ in the second")
    row = row.replace("@HASH@", new_hash)
    old_anchor = lines[anchor]
    lines[anchor] = PLACEHOLDER.sub(a.hash, lines[anchor], count=1)
    lines.insert(anchor + 1, row)
    lines[last + (1 if anchor < last else 0)] = new_totals

    tests = read(TEST_ROWS)
    checklist = read(CHECKLIST)
    new_tests = tests.rstrip("\n") + "\n\n" + read(a.tests_file).strip("\n") + "\n"
    new_checklist = checklist.rstrip("\n") + "\n\n" + read(a.checklist_file).strip("\n") + "\n"

    print(f"register rows: {len(rows)} | INVENTED {by_label['INVENTED']} | ECHO {by_label['ECHO']} | DROPPED {by_label['DROPPED']} "
          f"| CANNED {by_label['CANNED']} | REAL {by_label['REAL']} | open by step: {dict(open_by_build)}")
    print(f"ledger anchor (line {anchor + 1}): {old_anchor[:110]}")
    print(f"   becomes: {lines[anchor][:110]}")
    print(f"new ledger row (line {anchor + 2}): {row[:110]}")
    print(f"TEST_ROWS +{len(new_tests) - len(tests)} chars | CHECKLIST +{len(new_checklist) - len(checklist)} chars")
    if do:
        with open(REGISTER, "w", encoding="utf-8") as f:
            f.write("\n".join(lines))
        with open(TEST_ROWS, "w", encoding="utf-8") as f:
            f.write(new_tests)
        with open(CHECKLIST, "w", encoding="utf-8") as f:
            f.write(new_checklist)
        print("WRITTEN")
    else:
        print("DRY RUN (add `apply` to write)")


main()
