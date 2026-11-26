# LEGACY — FOR COMPARISON ONLY UNTIL THE NATIVE CONVERGENCE IS BUILT, RUN AND COMPARED (operator 2026-11-26). The pre-convergence Python
# extractor; protein.py now calls the native proteomics engine. Known faults kept as-is for the comparison (not built on): unknown residues
# counted as 0 in GRAVY / 0 Da in masses; `prot_nodes.append` sits inside a comment (no entry points). Register: SUPERSEDED_CODE_REGISTER.
"""Protein graph from FASTA: Protein > 50-residue Chunk windows (Follows chain, hydropathy GRAVY per window, Kyte-Doolittle) and tryptic Peptides (cleave after K/R unless followed by P) with
monoisotopic masses (PartOf the protein, Follows each other). The trypsin rule and the Kyte-Doolittle scale are standard definitions."""
import os
from graph_extract import G
KD = dict(zip("ARNDCQEGHILKMFPSTWYV", [1.8, -4.5, -3.5, -3.5, 2.5, -3.5, -3.5, -0.4, -3.2, 4.5, 3.8, -3.9, 1.9, 2.8, -1.6, -0.8, -0.7, -0.9, -1.3, 4.2]))
MONO = {"G": 57.02146, "A": 71.03711, "S": 87.03203, "P": 97.05276, "V": 99.06841, "T": 101.04768, "C": 103.00919, "L": 113.08406, "I": 113.08406, "N": 114.04293, "D": 115.02694,
        "Q": 128.05858, "K": 128.09496, "E": 129.04259, "M": 131.04049, "H": 137.05891, "F": 147.06841, "R": 156.10111, "Y": 163.06333, "W": 186.07931}
WATER = 18.010565

def records(path):
    name, seq = None, []
    for line in open(path, encoding="utf8", errors="ignore"):
        line = line.strip()
        if line.startswith(">"):
            if name is not None: yield name, "".join(seq).upper()
            name, seq = line[1:], []
        elif line: seq.append("".join(c for c in line if c.isalpha()))
    if name is not None: yield name, "".join(seq).upper()

def tryptic(seq):
    cuts = [0] + [i + 1 for i in range(len(seq) - 1) if seq[i] in "KR" and seq[i + 1] != "P"] + [len(seq)]
    return [(a, b, seq[a:b]) for a, b in zip(cuts, cuts[1:]) if b > a]

def extract(path):
    g = G(); n = 0; prot_nodes = []
    for name, seq in records(path):
        n += 1   # 2026-11-26: the 200-record cap is removed (every record is graphed)
        gravy = sum(KD.get(c, 0) for c in seq) / max(1, len(seq))
        pn = g.node("Protein", name.split()[0], name, length=len(seq), gravy=round(gravy, 4), sequence=seq)   # 2026-11-26: the full sequence (the 2000-residue cut was a cap); prot_nodes.append(pn)
        prev = None
        for i in range(0, len(seq), 50):
            w = seq[i:i + 50]; cn = g.node("Chunk", f"{i + 1}-{i + len(w)}", w, start=i + 1, end=i + len(w), gravy=round(sum(KD.get(c, 0) for c in w) / len(w), 4))
            g.edge(pn, cn, "Contains")
            if prev: g.edge(prev, cn, "Follows")
            prev = cn
        prev = None
        for a, b, pep in tryptic(seq):
            m = sum(MONO.get(c, 0.0) for c in pep) + WATER
            qn = g.node("Peptide", f"{a + 1}-{b}", pep, start=a + 1, end=b, monoisotopic_mass=round(m, 4), length=b - a)
            g.edge(qn, pn, "PartOf")
            if prev: g.edge(prev, qn, "Follows")
            prev = qn
    return g.out([f"Protein {os.path.basename(path)}: {n} record(s) with 50-residue chunks and tryptic peptides."], enzyme="trypsin (cleave after K/R unless followed by P)", hydropathy="Kyte-Doolittle", entry_points=prot_nodes)
