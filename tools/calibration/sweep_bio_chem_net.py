#!/usr/bin/env python3
"""Modality sweep 1: network, dna, proteomics, chemistry against independent libraries (networkx, Biopython, RDKit) on real files.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_bio_chem_net.py"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run, find
import networkx as nx
from Bio import SeqIO
from Bio.SeqUtils import gc_fraction
from Bio.SeqUtils.ProtParam import ProteinAnalysis
from rdkit import Chem
from rdkit.Chem import Descriptors, rdMolDescriptors

def row(modality, field, mine, ref, tol=0.0):
    same = mine == ref if not isinstance(ref, float) else (mine is not None and abs(mine - ref) <= tol * max(abs(ref), 1e-12))
    print(f"{modality:11} {field:34} {'MATCH ' if same else 'DIFFERS'} ours={mine!r:.60} ref={ref!r:.60}" if not isinstance(mine, float) else f"{modality:11} {field:34} {'MATCH ' if same else 'DIFFERS'} ours={mine:.6g} ref={ref:.6g}")

g = nx.parse_gml(open(f"{R}/network/karate.gml").read().split("graph", 1)[0].join(["", ""]) or "", label="id") if False else None
raw = open(f"{R}/network/karate.gml").read(); G = nx.parse_gml(raw[raw.index("graph"):], label="id")
q = run("network", {"type": "ReadEdgeList", "path": f"{R}/network/karate.gml"})["query_result"]
row("network", "edges", q.get("edge_records"), G.number_of_edges())
row("network", "components", q.get("components"), sorted((len(c) for c in nx.connected_components(G)), reverse=True))
m = q.get("metrics") or {}
row("network", "diameter", m.get("diameter"), nx.diameter(G))
row("network", "average path length", m.get("avg_path_length"), nx.average_shortest_path_length(G), 1e-9)
row("network", "mean clustering", m.get("clustering_coefficient"), nx.average_clustering(G), 1e-9)
row("network", "cut vertices", len(m.get("single_points_of_failure", [])), len(list(nx.articulation_points(G))))
bc = nx.betweenness_centrality(G, normalized=False)
worst = max((abs(v - bc[int(q["nodes"][int(i)]["id"])]) for i, v in m.get("betweenness_centrality_top", [])), default=None)
row("network", "betweenness, worst difference", round(worst, 6) if worst is not None else None, 0.0, 0.0)

rec = SeqIO.read(f"{R}/bio/phix174_NC_001422.fasta", "fasta")
a = run("dna", {"type": "AnalyzeSequence", "sequence": {"FASTA": open(f"{R}/bio/phix174_NC_001422.fasta").read()}, "sequence_type": "DNA", "compute_statistics": True, "find_orfs": True, "find_motifs": False})
a = a.get("analysis") or a.get("result")
row("dna", "length", a["length"], len(rec))
row("dna", "gc %", float(a["gc_content"]), gc_fraction(rec.seq) * 100, 1e-9)
gb = SeqIO.read(f"{R}/bio/phix174_NC_001422.gb", "genbank")
annotated = {str(f.qualifiers["translation"][0]) for f in gb.features if f.type == "CDS" and "translation" in f.qualifiers}
found = {o["protein_sequence"].rstrip("*") for o in a["orfs"]}
hit = sum(1 for p in annotated if p in found)
row("dna", "annotated proteins found as ORFs", hit, len(annotated))
# an annotated gene may start at a later ATG of a longer frame: it counts when that start is listed
starts = {(o["strand"], s) for o in a["orfs"] for s in [o["start"], *o.get("alternative_starts", [])]}
row("dna", "annotated gene starts listed", sum(("Forward", int(f.location.parts[0].start) + 1) in starts for f in gb.features if f.type == "CDS"), sum(f.type == "CDS" for f in gb.features))
g = run("dna", {"type": "AnalyzeSequence", "sequence": {"GenBank": open(f"{R}/bio/phix174_NC_001422.gb").read()}, "sequence_type": "DNA", "compute_statistics": False, "find_orfs": True, "find_motifs": False})
g = g.get("analysis") or g.get("result") or {}
row("dna", "GenBank input read: length", g.get("length"), len(rec))

pr = SeqIO.read(f"{R}/bio/hba_human_P69905.fasta", "fasta")
p = find(run("proteomics", {"type": "Analyze", "data": {"FASTA": {"file_path": f"{R}/bio/hba_human_P69905.fasta", "organism": None}}, "extract_structure": False, "extract_interactions": False, "extract_modifications": False, "extract_expression": False, "extract_function": False}), "proteins")[0]
pa = ProteinAnalysis(str(pr.seq))
row("proteomics", "length", p["sequence_length"], len(pr))
row("proteomics", "molecular weight Da", float(p["molecular_weight_da"]), pa.molecular_weight(), 1e-4)
row("proteomics", "isoelectric point", float(p["isoelectric_point"]), pa.isoelectric_point(), 5e-3)

sdf = open(f"{R}/chem/caffeine_cid2519.sdf").read()
m = Chem.MolFromMolBlock(sdf)
x = find(run("chemistry", {"type": "AnalyzeMolecule", "molecule": {"MolFile": sdf}, "compute_properties": True, "find_functional_groups": True, "generate_3d": False}), "molecules")[0]
row("chemistry", "formula", x["formula"], rdMolDescriptors.CalcMolFormula(m))
row("chemistry", "molecular weight", float(x["molecular_weight"]), Descriptors.MolWt(m), 1e-4)
row("chemistry", "exact mass", float(x["exact_mass"]), Descriptors.ExactMolWt(m), 1e-6)
row("chemistry", "rings", x["ring_count"], rdMolDescriptors.CalcNumRings(m))
row("chemistry", "aromatic rings", sum(1 for r in x["rings"] if r["is_aromatic"]), rdMolDescriptors.CalcNumAromaticRings(m))
row("chemistry", "rotatable bonds", x["properties"]["rotatable_bonds"], rdMolDescriptors.CalcNumRotatableBonds(m))
row("chemistry", "h-bond donors", x["properties"]["h_bond_donors"], rdMolDescriptors.CalcNumHBD(m))
row("chemistry", "h-bond acceptors (N+O count)", x["properties"]["h_bond_acceptors"], rdMolDescriptors.CalcNumLipinskiHBA(m))
print("chemistry   functional groups ours:", [(g["name"], g["count"]) for g in x.get("functional_groups", [])])
