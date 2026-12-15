#!/usr/bin/env python3
"""Pathway / gene-set / orthology / protein-annotation readers against pybiopax, Biopython and a plain XML walk.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_forka_bio.py"""
import collections, glob, json, os, sys, warnings
import xml.etree.ElementTree as ET
warnings.filterwarnings("ignore")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
F = f"{R}/formats/"
def graph(r): return r.get("graph") or r.get("result") or {}
def kinds(g, key="nodes"): return collections.Counter(str(x.get("node_type" if key == "nodes" else "edge_type")) for x in g.get(key, []))
def show(name, r, mine_ref):
    if not r.get("success"): print(f"{name:42} ours: {str(r.get('error'))[:170]}"); return
    bad = [(k, a, b) for k, a, b in mine_ref(r) if a != b]
    print(f"{name:42} {'MATCH ' + ', '.join(f'{k} {a}' for k, a, b in mine_ref(r)) if not bad else 'DIFFERS ' + str(bad)}"[:260])

# GMT: one set per line with at least one gene
for p in sorted(glob.glob(F + "biology/*.gmt")):
    rows = [l.rstrip("\n").split("\t") for l in open(p) if l.strip()]
    sets = [r for r in rows if len(r) >= 3 and any(g.strip() for g in r[2:])]
    genes = {g.strip() for r in sets for g in r[2:] if g.strip()}
    member = sum(len({g.strip() for g in r[2:] if g.strip()}) for r in sets)
    show(os.path.basename(p), run("biology", {"type": "ReadGmt", "path": p, "project_id": 0}), lambda r: [("sets", kinds(graph(r))["PathwayNode"], len(sets)), ("genes", kinds(graph(r))["GeneNode"], len(genes)), ("memberships", kinds(graph(r), "edges")["PartOf"], member)])

# KGML against Biopython
from Bio.KEGG.KGML import KGML_parser
for p in sorted(glob.glob(F + "biology/ko*.xml")):
    k = KGML_parser.read(open(p))
    def cmp(r, k=k):
        q = r.get("query_result") or {}
        return [("entries", q.get("entries"), len(k.entries)), ("relations", q.get("relations"), len(k.relations)), ("reactions", q.get("reactions"), len(k.reactions))]
    r = run("biology", {"type": "ReadKgml", "path": p, "project_id": 0})
    show(os.path.basename(p), r, cmp)

# BioPAX against pybiopax
import pybiopax
for p in sorted(glob.glob(F + "biology/*.owl")):
    r = run("biology", {"type": "ReadBioPax", "path": p, "project_id": 0})
    try:
        m = pybiopax.model_from_owl_file(p)
    except Exception as e:
        print(f"{os.path.basename(p):42} reference cannot read: {str(e)[:80]} | ours {r.get('success')}"); continue
    conv = [o for o in m.objects.values() if isinstance(o, pybiopax.biopax.Conversion)]
    left = sum(len(set(x.uid for x in (c.left or []))) for c in conv); right = sum(len(set(x.uid for x in (c.right or []))) for c in conv)
    # a TemplateReaction (not a Conversion to pybiopax) links its template and its product
    for t in (o for o in m.objects.values() if isinstance(o, pybiopax.biopax.TemplateReaction)):
        many = lambda v: len(v) if isinstance(v, (list, set)) else int(v is not None)
        left += many(getattr(t, "template", None)); right += many(getattr(t, "product", None))
    def cmp(r):
        e = kinds(graph(r), "edges"); got = e["SubstrateOf"] + e["ProductOf"]
        return [("substrate+product edges", got, left + right)]
    show(os.path.basename(p), r, cmp)

# OrthoXML: genes, ortholog groups, paralog groups
for p in sorted(glob.glob(F + "dna/*.orthoxml")):
    root = ET.parse(p).getroot(); tag = lambda e: e.tag.split("}")[-1]
    genes = sum(tag(e) == "gene" for e in root.iter()); og = sum(tag(e) == "orthologGroup" for e in root.iter()); pg = sum(tag(e) == "paralogGroup" for e in root.iter()); refs = sum(tag(e) == "geneRef" for e in root.iter())
    r = run("dna", {"type": "ReadOrthoXml", "path": p, "project_id": 0})
    if not r.get("success"): print(os.path.basename(p), r.get("error")); continue
    g = graph(r)
    print(f"{os.path.basename(p):42} ref genes {genes} orthologGroups {og} paralogGroups {pg} geneRefs {refs} | ours nodes {dict(kinds(g))} edges {dict(kinds(g, 'edges'))}")

# UniProt flat files against Biopython
from Bio import SwissProt
for p in sorted(glob.glob(F + "proteomics/*.txt")):
    if not open(p, errors="replace").read(3) == "ID ": continue   # only UniProt flat files
    rec = list(SwissProt.parse(open(p)))
    r = run("proteomics", {"type": "ReadUniProt", "path": p, "project_id": 0})
    if not r.get("success"): print(f"{os.path.basename(p):42} ours: {str(r.get('error'))[:170]} | ref records {len(rec)}"); continue
    g = graph(r); n = g.get("nodes", [])
    print(f"{os.path.basename(p):42} ref records {len(rec)} acc {[x.accessions[0] for x in rec]} len {[x.sequence_length for x in rec]} features {[len(x.features) for x in rec]} go {[sum(d[0] == 'GO' for d in x.cross_references) for x in rec]} kw {[len(x.keywords) for x in rec]}")
    print("   ours nodes", dict(kinds(g)), "| protein fields", {k: (v if k != "sequence" else len(v)) for k, v in next((x for x in n if "Protein" in str(x.get("node_type"))), {}).items() if v not in (None, [], {}, "") and k in ("biological_id", "sequence", "length", "content")})
    q = r.get("query_result")
    if q: print("   query", json.dumps(q)[:300])
