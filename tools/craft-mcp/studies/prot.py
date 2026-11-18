"""Proteomics study — what mass-spec / protein primers teach a person to compute, measured from a protein FASTA (stdlib only).
Sources (web, 2026-11-18; patents, calculator guides, ionsource de-novo tutorial, OrgMassSpecR docs, PMC table): the neutral MONOISOTOPIC peptide mass = sum of residue masses + water; the protonated precursor = neutral + a proton
(a patent used 1.007825 = the hydrogen ATOM mass, slightly off from the proton 1.00728 — this study uses the proton, 1.007276); b ions = sum of N-terminal residue masses + proton, y ions = sum of C-terminal residue masses + water + proton
(CID/HCD); c = b + NH3, z = y - NH2 for ETD; b/y containing R, K, Q, N may show an apparent ammonia loss (-17); once one of b / y is known the other follows from the precursor; pI is the pH of zero net charge and depends on the pKa scale.
The searches gave NO usable source for GRAVY or the trypsin proline rule: GRAVY (mean Kyte-Doolittle hydropathy, 1982) and 'trypsin cuts after K/R except before P' are standard definitions used here and LABELLED as not source-confirmed.
Measured per record: length, monoisotopic neutral mass, GRAVY, tryptic peptides (0 missed cleavages) with masses and [M+H]+, b / y ion series (+1) of the first tryptic peptide of >= 6 residues, composition share of K+R.
NOT computed: isoelectric point, c / z / internal / neutral-loss ions, modifications, higher charge states, missed cleavages, retention time, database search."""
RES = {"G": 57.021464, "A": 71.037114, "S": 87.032028, "P": 97.052764, "V": 99.068414, "T": 101.047679, "C": 103.009185, "L": 113.084064, "I": 113.084064, "N": 114.042927, "D": 115.026943, "Q": 128.058578,
       "K": 128.094963, "E": 129.042593, "M": 131.040485, "H": 137.058912, "F": 147.068414, "R": 156.101111, "Y": 163.06332, "W": 186.079313}
KD = {"A": 1.8, "R": -4.5, "N": -3.5, "D": -3.5, "C": 2.5, "Q": -3.5, "E": -3.5, "G": -0.4, "H": -3.2, "I": 4.5, "L": 3.8, "K": -3.9, "M": 1.9, "F": 2.8, "P": -1.6, "S": -0.8, "T": -0.7, "W": -0.9, "Y": -1.3, "V": 4.2}
WATER = 18.010565; PROTON = 1.007276


def mass(seq): return sum(RES[a] for a in seq) + WATER
def gravy(seq): return sum(KD[a] for a in seq) / len(seq)


def tryptic(seq):
    out, start = [], 0
    for i, a in enumerate(seq):
        if a in "KR" and (i + 1 == len(seq) or seq[i + 1] != "P"):
            out.append(seq[start:i + 1]); start = i + 1
    if start < len(seq): out.append(seq[start:])
    return out


def by_ions(pep):
    b = [round(sum(RES[a] for a in pep[:i]) + PROTON, 4) for i in range(1, len(pep))]
    y = [round(sum(RES[a] for a in pep[-i:]) + WATER + PROTON, 4) for i in range(1, len(pep))]
    return b, y


def study_seq(name, seq):
    seq = "".join(c for c in seq.upper() if c in RES)
    if not seq: return {"name": name, "length": 0}
    peps = tryptic(seq)
    first = next((p for p in peps if len(p) >= 6), None)
    r = {"name": name[:80], "length": len(seq), "monoisotopic_mass_da": round(mass(seq), 4), "gravy": round(gravy(seq), 3), "k_plus_r_share": round((seq.count("K") + seq.count("R")) / len(seq), 3),
         "tryptic_peptides": len(peps), "tryptic_examples": [{"peptide": p, "mass": round(mass(p), 4), "mh_plus": round(mass(p) + PROTON, 4)} for p in peps[:5]]}
    if first: b, y = by_ions(first); r["first_peptide_ions"] = {"peptide": first, "b": b, "y": y}
    return r


def study(path):
    from studies.dna import records
    with open(path, encoding="utf8", errors="replace") as fh: recs = [study_seq(n, s) for n, s in records(fh.read())]
    return {"records": recs, "record_count": len(recs), "not_computed": ["isoelectric point", "c / z / internal / neutral-loss ions", "modifications", "higher charge states", "missed cleavages", "retention time", "database search"]}
