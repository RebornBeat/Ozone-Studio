"""DNA / sequence study — what bioinformatics primers teach a person to check, measured from a FASTA file (read-only; stdlib only).
Sources (web, 2026-11-18; course slides + tool docs, treated as rules of thumb): conductscience "Sequence Statistics", Asimov kernel "Sequence Analysis", Fitzkee bootcamp session-04 slides,
Aerts lab Python bioinformatics chapter 3, LibreTexts "Bioinformatics" (CUNY), bioSkills sequence-properties. They agree on: FASTA = '>' header line, several records per file; GC content =
share of G+C (3 vs 2 hydrogen bonds, so GC-rich is more stable); Tm = temperature where half the duplexes melt, annealing about 5 C below Tm, nearest-neighbour is the right method for
primers (the simple 2+4 rule only for very short oligos); PCR primer rules of thumb: Tm about 52-58 C, GC 40-60 %, about 30 bp or shorter, avoid secondary structure; k-mers = counts of
length-k subsequences; ORFs listed with start, stop and frame (+1..+3, -1..-3); the genetic code is degenerate (61 sense codons -> 20 amino acids). The searches returned NOTHING on sequence
complexity (the k-mer entropy below is this project's own measure, labelled as such).
Measured per record: length, GC %, N / ambiguous share, CpG observed/expected, 3-mer Shannon entropy (project measure), ORFs on all six frames (ATG..stop, min 30 codons): count, longest,
frame; for oligos <= 14 nt the Wallace-rule Tm (4*GC + 2*AT), with the guide caveat that it is inaccurate for primers.
NOT computed: nearest-neighbour Tm (no reference values to test against here), secondary structure / dimers, codon-usage bias vs a reference organism, alignment, protein translation quality."""
import math, re
from collections import Counter

COMP = str.maketrans("ACGTacgt", "TGCAtgca")
STOPS = {"TAA", "TAG", "TGA"}


def records(txt):
    name, seq = None, []
    for line in txt.splitlines():
        if line.startswith(">"):
            if name is not None: yield name, "".join(seq).upper()
            name, seq = line[1:].strip(), []
        elif line.strip(): seq.append(re.sub(r"\s", "", line))
    if name is not None: yield name, "".join(seq).upper()


def orfs(seq, min_codons=30):
    found = []
    for strand, s in (("+", seq), ("-", seq.translate(COMP)[::-1])):
        for frame in range(3):
            i = frame
            while i + 3 <= len(s):
                if s[i:i + 3] == "ATG":
                    j = i
                    while j + 3 <= len(s) and s[j:j + 3] not in STOPS: j += 3
                    if j + 3 <= len(s) and (j - i) // 3 >= min_codons:
                        found.append({"strand": strand, "frame": (frame + 1) * (1 if strand == "+" else -1), "start": i, "codons": (j - i) // 3})
                    i = j + 3
                else:
                    i += 3
    return found


def orfs_circular(seq, min_codons=30):
    """ORFs on a CIRCULAR molecule (REAL-DATA ADDITION: phiX174 is circular and 3 of its 11 annotated genes - A, A*, B - span the origin, so the linear scan could not find them). The molecule is
    scanned as seq+seq; an ORF is kept when its start lies in the first copy and it is not longer than the molecule; duplicates (same strand + start) are removed."""
    n = len(seq); out = {}
    for strand, base in (("+", seq), ("-", seq.translate(COMP)[::-1])):
        s2 = base + base
        for frame in range(3):
            i = frame
            while i < n:
                if s2[i:i + 3] == "ATG":
                    j = i
                    while j + 3 <= len(s2) and s2[j:j + 3] not in STOPS and (j - i) < n: j += 3
                    if j + 3 <= len(s2) and s2[j:j + 3] in STOPS and (j - i) // 3 >= min_codons:
                        out.setdefault((strand, i), {"strand": strand, "frame": (i % 3 + 1) * (1 if strand == "+" else -1), "start": i, "codons": (j - i) // 3, "wraps_origin": bool(j + 3 > n)})
                    i = j + 3 if s2[j:j + 3] in STOPS else i + 3
                else:
                    i += 3
    return sorted(out.values(), key=lambda x: (x["strand"], x["start"]))


def orf_table(found, n, top=12):
    """top ORFs by length with 1-based coordinates (end includes the stop codon; wrapping ORFs end past the origin and are reported modulo the length) - for annotation overlays."""
    rows = []
    for x in sorted(found, key=lambda x: -x["codons"])[:top]:
        end = x["start"] + 3 * x["codons"] + 3
        rows.append({"strand": x["strand"], "start_1based": x["start"] + 1, "end_1based": ((end - 1) % n) + 1 if n else end, "codons": x["codons"], "wraps_origin": bool(x.get("wraps_origin", end > n))})
    return rows


def study_seq(name, seq):
    n = len(seq)
    c = Counter(seq)
    gc = (c["G"] + c["C"]) / max(1, n - c["N"])
    cpg = seq.count("CG"); exp = (c["C"] * c["G"]) / n if n else 0
    k3 = Counter(seq[i:i + 3] for i in range(n - 2) if set(seq[i:i + 3]) <= set("ACGT"))
    tot = sum(k3.values()) or 1
    ent = -sum(v / tot * math.log2(v / tot) for v in k3.values())
    circular = bool(re.search(r"complete genome|circular|plasmid|phage", name, re.I)) and len(seq) > 100
    o = orfs_circular(seq) if circular else orfs(seq)
    rec = {"name": name[:80], "length": n, "gc_percent": round(100 * gc, 2), "n_share": round(c["N"] / n, 4) if n else 0.0,
           "non_acgtn_share": round(sum(v for k, v in c.items() if k not in "ACGTN") / n, 4) if n else 0.0,
           "cpg_obs_exp": round(cpg / exp, 3) if exp else None, "kmer3_entropy_bits_of_6": round(ent, 3),
           "orfs": {"count": len(o), "longest_codons": max((x["codons"] for x in o), default=0), "longest": max(o, key=lambda x: x["codons"]) if o else None,
                    "circular_scan": circular, "count_by_min_codons": {str(m): len(orfs_circular(seq, m) if circular else orfs(seq, m)) for m in (30, 60, 100)}, "table": orf_table(o, n),
                    "note": "ORF = ATG..stop; one ORF per stop (the longest); overlapping genes and alternative starts share stops; a fixed length cut-off trades away real short genes (phiX174: gene J 39 codons and K 57 are lost at 60)"}}
    if n <= 14 and set(seq) <= set("ACGT"):
        rec["tm_wallace_c"] = 4 * (c["G"] + c["C"]) + 2 * (c["A"] + c["T"]); rec["tm_note"] = "Wallace rule — inaccurate for primers (guides recommend nearest-neighbour)"
    return rec


def study(path):
    with open(path, encoding="utf8", errors="replace") as fh:
        recs = [study_seq(n, s) for n, s in records(fh.read())]
    return {"records": recs, "record_count": len(recs),
            "not_computed": ["nearest-neighbour Tm", "secondary structure / dimers", "codon-usage bias vs a reference organism", "alignment", "protein translation quality"]}
