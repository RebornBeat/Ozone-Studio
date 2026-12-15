#!/usr/bin/env python3
"""What existed at a base commit and is gone now: functions, types, enum variants, struct fields, tests, JSON keys, whole files.
usage (repo root): python3 -I tools/calibration/review_removed.py <base commit>"""
import collections, re, subprocess, sys
base = sys.argv[1]
def git(*a): return subprocess.run(["git", *a], capture_output=True, text=True, errors="replace").stdout
def show(rev, p): return git("show", f"{rev}:{p}")
def names(t):
    code = re.sub(r"//[^\n]*", "", t)
    out = collections.Counter()
    for kind, rx in (("fn", r"\bfn\s+([A-Za-z_]\w*)"), ("type", r"\b(?:struct|enum|trait)\s+([A-Z]\w*)"), ("field", r"^\s*pub\s+([a-z_]\w*)\s*:"),
                     ("variant", r"^\s{4}([A-Z]\w*)\s*(?:\{|\(|,\s*$)"), ("test", r"#\[(?:tokio::)?test\]\s*(?:async\s+)?fn\s+(\w+)"), ("json-key", r'"([a-z_][a-z0-9_]{2,})"\s*:'), ("mod", r"^mod\s+(\w+)")):
        for m in re.finditer(rx, code, re.M): out[(kind, m.group(1))] += 1
    return out
files = [l.split("\t") for l in git("diff", "--name-status", base, "HEAD").splitlines()]
total = collections.Counter(); found = []
for row in files:
    st, p = row[0], row[-1]
    if st == "D": found.append((p, "FILE DELETED")); continue
    if st == "A" or not p.endswith((".rs", ".py", ".mjs", ".ts")): continue
    a, b = names(show(base, row[1] if st.startswith("R") else p)), names(show("HEAD", p))
    gone = sorted(k for k in a if k not in b); fewer = sorted(k for k in a if k in b and b[k] < a[k] and k[0] in ("fn", "test", "variant"))
    if gone or fewer: found.append((p, "gone: " + ", ".join(f"{k}:{n}" for k, n in gone) + ("  | fewer: " + ", ".join(f"{k}:{n}" for k, n in fewer) if fewer else "")))
print(f"{len(files)} files changed since {base}; with something no longer there: {len(found)}")
for p, w in found: print(p, "|", w)
