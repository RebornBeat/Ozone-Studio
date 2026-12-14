#!/usr/bin/env python3
"""Modality sweep 6c: Java, Go and Kotlin definitions against tree-sitter, on third-party sources found on this machine (SDKs,
node_modules, /usr/share). usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_code_jvm.py"""
import os, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import run
from tree_sitter import Language, Parser
import tree_sitter_java, tree_sitter_go, tree_sitter_kotlin

def walk(n):
    stack = [n]
    while stack:
        x = stack.pop(); yield x; stack.extend(x.children)
def named(n):
    x = n.child_by_field_name("name")
    return (x.text.decode().strip("`"), x.start_point[0] + 1) if x is not None else None
KINDS = {"java": (tree_sitter_java, ("method_declaration", "constructor_declaration")), "go": (tree_sitter_go, ("function_declaration", "method_declaration")), "kotlin": (tree_sitter_kotlin, ("function_declaration",))}

TYPES = {"java": ("class_declaration", "interface_declaration", "enum_declaration", "record_declaration", "annotation_type_declaration"), "go": ("type_spec", "type_alias"), "kotlin": ("class_declaration", "object_declaration")}

def ref_types(tree, lang):
    return {named(n) for n in walk(tree) if n.type in TYPES[lang]} - {None}

def ref_imports(tree, lang):
    out = set()
    for n in walk(tree):
        if lang == "java" and n.type == "import_declaration":
            out.add(n.text.decode()[6:].strip(" ;\n").removeprefix("static ").replace(" ", ""))
        elif lang == "go" and n.type == "import_spec":
            out.add(n.child_by_field_name("path").text.decode().strip('"`'))
        elif lang == "kotlin" and n.type == "import":
            out.add(n.text.decode()[6:].split(" as ")[0].strip(" ;\n"))
    return out - {""}   # the grammar also calls the bare `import` keyword an `import` node

def sources(ext):
    found = []
    for root in (os.path.expanduser("~/Projects/Ozone-Studio/tools"), "/usr/share", os.path.expanduser("~/.local/share/flatpak/runtime")):
        out = subprocess.run(["find", root, "-xdev", "-type", "f", "-name", f"*.{ext}", "-size", "+2k"], capture_output=True, text=True).stdout.split("\n")
        found += [p for p in out if p and ("node_modules" in p or p.startswith("/usr/share") or "flatpak" in p)]
    seen, keep = set(), []
    for p in sorted(found):
        key = (os.path.basename(p), os.path.getsize(p))
        if key not in seen: seen.add(key); keep.append(p)
    return keep

for lang, ext in (("java", "java"), ("go", "go"), ("kotlin", "kt")):
    module, kinds = KINDS[lang]; parser = Parser(Language(module.language()))
    files = sources(ext)[:150]; hit = miss = extra = errors = 0; shown = []; other = {"types": [0, 0, 0], "imports": [0, 0, 0]}; diffs = {}
    for p in files:
        src = open(p, "rb").read(); tree = parser.parse(src).root_node
        if tree.has_error: errors += 1; continue      # the reference itself could not read it
        ref = {named(n) for n in walk(tree) if n.type in kinds} - {None}
        r = run("code", {"type": "Analyze", "code": src.decode(errors="replace"), "language": lang, "file_path": p})
        q = r.get("analysis") or r.get("result") or r; q = q.get("analysis", q)
        if "functions" not in q: errors += 1; continue
        mine = {(f["name"], f["start_line"]) for f in q["functions"]}
        hit += len(ref & mine); miss += len(ref - mine); extra += len(mine - ref)
        for k, a, b in (("types", ref_types(tree, lang), {(c["name"], c["start_line"]) for c in q.get("classes", [])}), ("imports", ref_imports(tree, lang), {i["module"] for i in q.get("imports", [])})):
            other[k][0] += len(a & b); other[k][1] += len(a - b); other[k][2] += len(b - a)
            if a ^ b: diffs.setdefault(k, []).append((os.path.basename(p), sorted(a - b)[:2], sorted(b - a)[:2]))
        if ref ^ mine: shown.append((p, sorted(ref - mine)[:2], sorted(mine - ref)[:2]))
    print(f"{lang:7} {len(files)} files ({errors} the reference could not read) | functions found {hit} missed {miss} extra {extra}")
    for s in shown[:4]: print("   ", s)
    for k, (h, m, e) in other.items(): print(f"        {k:8} found {h} missed {m} extra {e}", diffs.get(k, [])[:3])
