"""Phylogeny graph (Newick) — CONVERGED onto the native dna engine (2026-11-27; EDITED, not run). Reading is native: `ReadNewick`
(newick.rs — iterative; EVERY tree of the file; `[..]` annotations kept on their node; unparseable branch lengths kept raw; genus
monophyly with single-tip genera listed). Graph per tree: Tree root -> Clade (internal) and Tip nodes (Contains parent -> child), Genus
nodes (genus = first space / underscore token of a tip label — a naming CONVENTION) containing their tips, `monophyletic` from the one-cut
rule, RelatesTo{kind: mrca} genus -> its MRCA clade. Several trees: one Forest node Contains each Tree. Nothing is capped."""
import json, os, subprocess
from graph_extract import G
BIN = os.environ.get("OZONE_DNA_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "dna"))

def extract(path):
    p = subprocess.run([BIN], input=json.dumps({"action": {"type": "ReadNewick", "path": os.path.abspath(path)}}), capture_output=True, text=True, timeout=86400)
    if not p.stdout.strip(): raise RuntimeError(f"native dna engine failed: {p.stderr[:500]}")
    o = json.loads(p.stdout)
    if not o.get("success"): raise RuntimeError(f"native dna engine: {o.get('error')}")
    r = o["result"]; trees = r["trees"]; g = G()
    forest = g.node("Forest", os.path.basename(path), f"{len(trees)} trees") if len(trees) > 1 else None
    entry = [forest] if forest else []
    mono_n = non_n = tips_n = 0
    for ti, t in enumerate(trees):
        gid = {}
        for n in t["nodes"]:
            props = {"tips_below": n["tips_below"]}
            if n["length"] is not None: props["branch_length"] = n["length"]
            if n["length_raw"] is not None: props["branch_length_unparsed"] = n["length_raw"]
            if n["annotations"]: props["annotations"] = n["annotations"]
            if not n["children"]: gid[n["index"]] = g.node("Tip", n["name"] or "(unnamed tip)", f"tip {n['name'] or ''}".strip(), **props)
            elif n["parent"] is None: gid[n["index"]] = g.node("Tree", n["name"] or (f"tree {ti + 1}" if forest else "tree root"), f"root with {len(n['children'])} children, {n['tips_below']} tips", tree=ti, **props)
            else: gid[n["index"]] = g.node("Clade", n["name"] or f"clade of {n['tips_below']} tips", f"clade with {len(n['children'])} children, {n['tips_below']} tips", children=len(n["children"]), **props)
        for n in t["nodes"]:
            for c in n["children"]: g.edge(gid[n["index"]], gid[c], "Contains")
        root = gid[t["nodes"][0]["index"]]
        if forest: g.edge(forest, root, "Contains")
        else: entry.append(root)
        for gn in t["genera"]:
            node = g.node("Genus", gn["genus"], f"genus {gn['genus']}: {len(gn['tips'])} tips, {'monophyletic' if gn['monophyletic'] else 'NOT monophyletic'}",
                          tips=len(gn["tips"]), monophyletic=gn["monophyletic"], singleton=gn["singleton"], tips_under_mrca=gn["tips_under_mrca"])
            for k in gn["tips"]: g.edge(node, gid[k], "Contains")
            g.edge(node, gid[gn["mrca"]], "RelatesTo", kind="mrca")
            if not gn["singleton"]: mono_n += gn["monophyletic"]; non_n += not gn["monophyletic"]
        tips_n += t["tips"]
    return g.out([f"Phylogeny {os.path.basename(path)}: {len(trees)} tree(s), {tips_n} tips; {mono_n} monophyletic and {non_n} non-monophyletic multi-tip genera (native engine)."],
                 trees=len(trees), genus_rule=r.get("genus_rule"), engine="native dna ReadNewick", entry_points=entry)
