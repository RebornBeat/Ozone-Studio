#!/usr/bin/env python3
"""Modality sweep 6b: Rust and JavaScript definitions against tree-sitter, over this repository's files.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_code_ts.py"""
import os, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import run
from tree_sitter import Language, Parser
import tree_sitter_rust, tree_sitter_javascript

def walk(n):
    stack = [n]
    while stack:
        x = stack.pop(); yield x; stack.extend(x.children)
name = lambda n: n.child_by_field_name("name").text.decode() if n.child_by_field_name("name") else None

def ref_rust(src):
    t = Parser(Language(tree_sitter_rust.language())).parse(src).root_node
    return {(name(n), n.child_by_field_name("name").start_point[0] + 1) for n in walk(t) if n.type == "function_item"}

def ref_js(src):
    t = Parser(Language(tree_sitter_javascript.language())).parse(src).root_node
    out = set()
    for n in walk(t):
        if n.type in ("function_declaration", "generator_function_declaration"): out.add((name(n), n.start_point[0] + 1))
        elif n.type == "method_definition" and n.parent.type == "class_body": out.add((name(n), n.child_by_field_name("name").start_point[0] + 1))
        elif n.type == "variable_declarator" and (v := n.child_by_field_name("value")) is not None and v.type in ("arrow_function", "function_expression", "function"):
            if n.child_by_field_name("name").type == "identifier": out.add((name(n), n.start_point[0] + 1))
    return out

def mine_rust(path, src):
    r = run("code", {"type": "ParseRust", "path": path}); q = r.get("rust_parse")
    return None if not q else {(f["name"], f["name_line"]) for f in q["functions"]}

def mine_js(path, src):
    r = run("code", {"type": "Analyze", "code": src.decode(errors="replace"), "language": "javascript", "file_path": path})
    q = r.get("analysis") or r.get("result") or r
    q = q.get("analysis", q) if isinstance(q, dict) else q
    return None if "functions" not in q else {(f["name"], f["start_line"]) for f in q["functions"]}

files = subprocess.run(["git", "ls-files", "*.rs", "*.js", "*.mjs"], capture_output=True, text=True).stdout.split()
tot = {}; samples = {}
for f in files:
    src = open(f, "rb").read(); lang = "rust" if f.endswith(".rs") else "js"
    ref = (ref_rust if lang == "rust" else ref_js)(src)
    mine = (mine_rust if lang == "rust" else mine_js)(os.path.abspath(f), src)
    if mine is None:
        samples.setdefault(lang + " unreadable", []).append(f); continue
    a = tot.setdefault(lang, [0, 0, 0, 0]); a[0] += 1; a[1] += len(ref & mine); a[2] += len(ref - mine); a[3] += len(mine - ref)
    for k, v in (("missed", ref - mine), ("extra", mine - ref)):
        if v: samples.setdefault(f"{lang} {k}", []).append((f, sorted(v)[:2]))
for k, (n, hit, miss, extra) in tot.items(): print(f"{k:5} {n} files | functions found {hit} missed {miss} extra {extra}")
for k, v in samples.items(): print(k, len(v), v[:4])
