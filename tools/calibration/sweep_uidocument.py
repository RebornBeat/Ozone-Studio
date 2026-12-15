#!/usr/bin/env python3
"""uidocument on real files already on this machine (system docs, icons, SDK and node_modules files) against independent parsers:
html5lib (HTML5 tree building), tinycss2 (CSS), ElementTree (SVG, Android layouts).
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_uidocument.py"""
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__)))
import isolate  # noqa: F401  (never write into the live data folder)
import collections, glob, json, os, re, subprocess, sys, warnings
import xml.etree.ElementTree as ET
import html5lib, tinycss2
warnings.filterwarnings("ignore")

def run(data):
    p = subprocess.run(["target/pipelines/release/uidocument"], input=json.dumps(data), capture_output=True, text=True, timeout=600)
    try: return json.loads(p.stdout)
    except ValueError: return {"success": False, "error": p.stderr[-200:]}

def files(patterns, n):
    got = []
    for pat in patterns: got += [f for f in glob.glob(os.path.expanduser(pat), recursive=True) if os.path.isfile(f) and os.path.getsize(f) > 300]
    got = sorted(set(got)); return got[:: max(1, len(got) // n)][:n]

def kinds(out):
    return collections.Counter(n.get("node_type") or n.get("kind") or n.get("type") for n in (out.get("graph") or {}).get("nodes", []))

SETS = {
    "html": (["/usr/share/doc/**/*.html", "~/Projects/Ozone-Studio/docs/**/*.html"], 40),
    "svg": (["/usr/share/icons/**/*.svg", "/usr/share/pixmaps/*.svg"], 40),
    "css": (["/usr/share/doc/**/*.css", "/usr/share/themes/**/*.css"], 25),
    "android-xml": (["~/Projects/Ozone-Studio/tools/**/res/layout*/*.xml", "~/.local/share/flatpak/runtime/**/res/layout*/*.xml", "~/Projects/Ozone-Studio/tools/**/res/**/*.xml"], 40),
}
for flavor, (pats, n) in SETS.items():
    tot = collections.Counter(); bad = []; used = 0
    for f in files(pats, n):
        try: src = open(f, encoding="utf-8").read()
        except UnicodeDecodeError: continue
        if flavor == "html":
            doc = html5lib.parse(src, namespaceHTMLElements=False)
            ref = sum(1 for e in doc.iter() if isinstance(e.tag, str))
            out = run({"flavor": "html", "html": src})
        elif flavor == "css":
            rules = tinycss2.parse_stylesheet(src, skip_comments=True, skip_whitespace=True)
            def count(rs):
                c = 0
                for r in rs:
                    if r.type == "qualified-rule": c += 1
                    elif r.type == "at-rule" and r.content is not None and r.lower_at_keyword in ("media", "supports", "layer", "container", "document", "-moz-document"):
                        c += count(tinycss2.parse_rule_list(r.content, skip_comments=True, skip_whitespace=True))
                return c
            ref = count(rules); out = run({"flavor": "css", "css": [src]})
        else:
            try: root = ET.fromstring(src.encode())
            except ET.ParseError: continue
            ref = sum(1 for _ in root.iter())
            out = run({"flavor": flavor, ("svg" if flavor == "svg" else "android"): src})
        used += 1
        if not out.get("success"):
            bad.append((os.path.basename(f), "failed: " + str(out.get("error"))[:90])); continue
        k = kinds(out); tot.update(k)
        if flavor == "css":
            mine = k.get("StyleRule", 0)
        else:   # every element is one node (n1, n2, …) whose kind says its role
            mine = sum(1 for x in out["graph"]["nodes"] if re.fullmatch(r"n\d+", str(x.get("id"))))
        if mine != ref: bad.append((os.path.basename(f), mine, ref))
    print(f"{flavor:12} files {used} | equal to the reference {used - len(bad)} | node kinds {dict(tot.most_common(8))}")
    for b in bad[:6]: print("      ", b)
