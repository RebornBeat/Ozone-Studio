#!/usr/bin/env python3
"""Readers on public sample files against independent libraries. usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_formats.py"""
import collections, glob, os, re, sys, warnings
warnings.filterwarnings("ignore")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
F = f"{R}/formats/"
def row(name, k, mine, ref): print(f"{name:26} {k:28} {'MATCH ' if mine == ref else 'DIFFERS'} ours={str(mine)[:60]} ref={str(ref)[:60]}")
def graph(r): return r.get("result") or r.get("graph") or {}
def kind(g, key, t): return [x for x in g.get(key, []) if x.get("node_type" if key == "nodes" else "edge_type") == t]

# VCF: one variant per (record, alternate); a variant covers its REF letters
for p in sorted(glob.glob(F + "*.vcf")):
    recs = [l.rstrip("\n").split("\t") for l in open(p) if l.strip() and not l.startswith("#")]
    exp = sorted((int(f[1]), int(f[1]) + max(len(f[3]), 1) - 1) for f in recs for a in f[4].split(",") if a not in (".",))
    r = run("dna", {"type": "ReadVcf", "path": p, "project_id": 0})
    if not r.get("success"): print(os.path.basename(p), r.get("error")); continue
    got = sorted((n["position"]["start"], n["position"]["end"]) for n in kind(graph(r), "nodes", "Variant"))
    row(os.path.basename(p), "variants", len(got), len(exp))
    row(os.path.basename(p), "reference intervals", got == exp, True)
    inside = sum(1 for i in range(len(exp)) for j in range(len(exp)) if i != j and exp[i] != exp[j] and exp[j][0] >= exp[i][0] and exp[j][1] <= exp[i][1])
    row(os.path.basename(p), "containment edges", len(kind(graph(r), "edges", "ContainedBy")) - len(got), inside) if False else print(f"{os.path.basename(p):26} ContainedBy edges {len(kind(graph(r), 'edges', 'ContainedBy'))} (pairs where one REF span holds another, same chromosome or not: {inside})")

# GFF3
lines = [l.rstrip("\n").split("\t") for l in open(F + "phix174.gff3") if l.strip() and not l.startswith("#")]
g = graph(run("dna", {"type": "ReadGff", "path": F + "phix174.gff3", "project_id": 0}))
ref = collections.Counter(f[2] for f in lines)
got = collections.Counter(n["properties"].get("feature_type") for n in g.get("nodes", []) if n["node_type"] != "Sequence")
row("phix174.gff3", "features by type", dict(sorted(got.items())), dict(sorted(ref.items())))

# SBML
import libsbml
m = libsbml.readSBML(F + "BIOMD0000000010.xml").getModel()
r = run("biology", {"type": "ReadSbml", "path": F + "BIOMD0000000010.xml", "project_id": 0}); g = graph(r)
row("BIOMD0000000010.xml", "species", len(kind(g, "nodes", "MetaboliteNode")), m.getNumSpecies())
row("BIOMD0000000010.xml", "reactions", len(kind(g, "nodes", "MetabolicReactionNode")), m.getNumReactions())
row("BIOMD0000000010.xml", "reactant edges", len(kind(g, "edges", "SubstrateOf")), sum(x.getNumReactants() for x in m.getListOfReactions()))
row("BIOMD0000000010.xml", "product edges", len(kind(g, "edges", "ProductOf")), sum(x.getNumProducts() for x in m.getListOfReactions()))

# packet captures
from scapy.all import rdpcap, IP, IPv6
for p in sorted(glob.glob(F + "*.pcap")):
    pk = rdpcap(p)
    ips = set(); n = 0; flows = set()
    for x in pk:
        l = x.getlayer(IP) or x.getlayer(IPv6)
        if l is None: continue
        n += 1; ips |= {l.src, l.dst}
    r = run("network", {"type": "AnalyzeCapture", "pcap_path": p, "flow_timeout_sec": 60, "layer_depth": 7})
    if not r.get("success"): print(os.path.basename(p), r.get("error")); continue
    a = r["analysis"]
    note = " ".join(a.get("processing_notes", []))
    mine_n = int(m_.group(1)) if (m_ := re.search(r"(\d+) IP packets", note)) else None
    row(os.path.basename(p), "IP packets", mine_n, n)
    row(os.path.basename(p), "addresses", len({ip for h in a["hosts"] for ip in h["ip_addresses"]}), len(ips))

# shapefile
import shapefile
from shapely.geometry import shape
sf = shapefile.Reader(F + "ne_110m_admin_0_countries.shp")
a = run("geospatial", {"type": "Analyze", "data": {"Shapefile": {"file_path": F + "ne_110m_admin_0_countries.shp", "crs": None}}, "extract_features": True, "build_topology": True, "compute_terrain": False, "extract_routes": False})["analysis"]
G = [shape(s.__geo_interface__) for s in sf.shapes()]
row("countries.shp", "features", a["feature_count"], len(G))
row("countries.shp", "polygons", len(a["regions"]), sum(len(getattr(g, "geoms", [g])) for g in G))
verts = [{(x, y) for poly in getattr(g, "geoms", [g]) for ring in [poly.exterior, *poly.interiors] for x, y in ring.coords} for g in G]
row("countries.shp", "neighbouring pairs", (a.get("topology") or {}).get("edge_count"), sum(1 for i in range(len(G)) for j in range(i + 1, len(G)) if verts[i] & verts[j]))

# FASTQ
from Bio import SeqIO
for p in sorted(glob.glob(F + "*.fastq")):
    R_ = list(SeqIO.parse(p, "fastq"))
    r = run("dna", {"type": "ReadFastq", "path": p})
    if not r.get("success"): print(os.path.basename(p), r.get("error")); continue
    q = r.get("result"); q = q.get("Json", q)
    row(os.path.basename(p), "reads / ids / lengths", [(x["id"], x["length"]) for x in q["reads"]], [(x.description, len(x)) for x in R_])
    row(os.path.basename(p), "G+C", [x["gc"] for x in q["reads"]], [sum(c in "GCS" for c in str(x.seq).upper()) for x in R_])
    if q["quality_offset"]:
        worst = max(abs(x["mean_quality"] - sum(y.letter_annotations["phred_quality"]) / len(y)) for x, y in zip(q["reads"], R_))
        row(os.path.basename(p), "mean quality per read", worst < 1e-9, True)
    else: print(os.path.basename(p), "quality offset not determinable")
