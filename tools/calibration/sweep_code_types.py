#!/usr/bin/env python3
"""Rust / JavaScript / Python types and imports through `Analyze`, against tree-sitter, over this repository.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_code_types.py"""
import os, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import run
from tree_sitter import Language, Parser
import tree_sitter_rust, tree_sitter_javascript

def walk(n):
    stack = [n]
    while stack:
        x = stack.pop(); yield x; stack.extend(x.children)
L = {"rust": Parser(Language(tree_sitter_rust.language())), "javascript": Parser(Language(tree_sitter_javascript.language()))}
def reference(lang, src):
    types, imports = set(), set()
    for n in walk(L[lang].parse(src).root_node):
        line = n.start_point[0] + 1
        if lang == "rust":
            if n.type in ("struct_item", "enum_item", "trait_item", "union_item"): types.add((n.child_by_field_name("name").text.decode(), n.child_by_field_name("name").start_point[0] + 1))
            if n.type == "use_declaration": imports.add(line)
        else:
            if n.type == "class_declaration": types.add((n.child_by_field_name("name").text.decode(), n.child_by_field_name("name").start_point[0] + 1))
            if n.type == "import_statement": imports.add(line)
    return types, imports

for lang, globs in (("rust", ["*.rs"]), ("javascript", ["*.js", "*.mjs"])):
    files = subprocess.run(["git", "ls-files", *globs], capture_output=True, text=True).stdout.split()
    tot = {"types": [0, 0, 0], "import lines": [0, 0, 0]}; ex = {}
    for f in files:
        src = open(f, "rb").read(); rt, ri = reference(lang, src)
        r = run("code", {"type": "Analyze", "code": src.decode(errors="replace"), "language": lang, "file_path": os.path.abspath(f)})
        q = r.get("analysis") or r.get("result") or r; q = q.get("analysis", q)
        mt = {(c["name"], c["start_line"]) for c in q.get("classes", [])}; mi = {i["line"] for i in q.get("imports", [])}
        for k, a, b in (("types", rt, mt), ("import lines", ri, mi)):
            tot[k][0] += len(a & b); tot[k][1] += len(a - b); tot[k][2] += len(b - a)
            if a ^ b: ex.setdefault(k, (f, sorted(a - b)[:3], sorted(b - a)[:3]))
    print(lang, len(files), "files |", " | ".join(f"{k}: found {h} missed {m} extra {e}" for k, (h, m, e) in tot.items()))
    for k, v in ex.items(): print("     e.g.", k, v)
