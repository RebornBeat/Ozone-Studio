#!/usr/bin/env python3
"""Every Rust / JS / Python / TS function that was removed by some commit and is defined nowhere in the tree now.
usage: python3 -I tools/state_capture/dropped_functions.py <out.md>"""
import re, subprocess, sys, collections

PATHS = ["src", "shared", "assets/pipelines", "tools", "ui/src"]
DEF = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:export\s+)?(?:default\s+)?(?:async\s+)?(?:fn|function|def)\s+([A-Za-z_]\w+)")

def git(*a):
    return subprocess.run(["git", *a], capture_output=True, text=True, errors="replace").stdout

now = set()
for f in git("ls-files", "--", *PATHS).splitlines():
    try:
        with open(f, encoding="utf-8", errors="replace") as h:
            for line in h:
                m = DEF.match(line)
                if m:
                    now.add(m.group(1))
    except OSError:
        pass

removed, commit, path = collections.OrderedDict(), None, None
log = subprocess.Popen(["git", "log", "-p", "--no-renames", "--unified=0", "--format=@@C %h %ad %s", "--date=short", "--", *PATHS], stdout=subprocess.PIPE, text=True, errors="replace")
for line in log.stdout:
    if line.startswith("@@C "):
        commit = line[4:].rstrip()
    elif line.startswith("--- a/"):
        path = line[6:].rstrip()
    elif line.startswith("-") and not line.startswith("---"):
        m = DEF.match(line[1:])
        if m and m.group(1) not in now and (path, m.group(1)) not in removed:
            removed[(path, m.group(1))] = commit
by_file = collections.defaultdict(list)
for (p, n), c in removed.items():
    if "/target/" not in p and "node_modules" not in p:
        by_file[p].append((n, c))
with open(sys.argv[1], "w", encoding="utf-8") as out:
    out.write(f"# Functions removed and defined nowhere now — {sum(map(len, by_file.values()))} in {len(by_file)} files\n\n"
              "Generated from git by tools/state_capture/dropped_functions.py. A renamed function appears here too: that is a verdict to record, not a reason to skip it.\n"
              "Verdict per line: RESTORE (nominator / kept superseded), REPLACED BY <name>, or REMOVED BY OPERATOR ORDER (cite it). None is judged yet.\n"
              "Removed RULES inside functions that still exist are not detected by this list; they are the second half of the review.\n")
    for p in sorted(by_file):
        out.write(f"\n## {p} ({len(by_file[p])})\n")
        for n, c in by_file[p]:
            out.write(f"- [ ] `{n}` — removed by {c[:150]}\n")
print(sum(map(len, by_file.values())), "functions in", len(by_file), "files")
