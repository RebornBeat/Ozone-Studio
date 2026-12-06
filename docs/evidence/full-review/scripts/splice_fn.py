#!/usr/bin/env python3
"""Replace one whole function in a file by its line range, guarded on the first and last line.

usage: splice_fn.py <file> <first_line> <last_line> <replacement_file> <first_line_prefix> <last_line_exact>
The guard keeps the splice from landing on the wrong function after an earlier edit moved lines.
"""
import sys

path, first, last, repl, prefix, closer = sys.argv[1:7]
first, last = int(first), int(last)
lines = open(path, encoding="utf-8").read().split("\n")
if not lines[first - 1].startswith(prefix):
    sys.exit(f"REFUSED: line {first} is {lines[first - 1]!r}, expected a line starting {prefix!r}")
if lines[last - 1].rstrip() != closer:
    sys.exit(f"REFUSED: line {last} is {lines[last - 1]!r}, expected {closer!r}")
new = open(repl, encoding="utf-8").read().rstrip("\n").split("\n")
out = lines[: first - 1] + new + lines[last:]
open(path, "w", encoding="utf-8").write("\n".join(out))
print(f"spliced {path}: lines {first}-{last} ({last - first + 1} lines) -> {len(new)} lines")
