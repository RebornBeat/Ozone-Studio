# LEGACY — FOR COMPARISON ONLY UNTIL THE NATIVE CONVERGENCE IS BUILT, RUN AND COMPARED (operator 2026-11-26). The pre-convergence Python
# extractor (raw FASTA parse, ORF scan, GC windows, soft-mask record); dna.py now calls the native dna engine. Nothing new is built here.
# Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""DNA graph from FASTA: Sequence > GC windows (Follows chain) and ORFs on both strands (>= 30 codons, ATG..stop) > Protein (TranslatesTo); overlapping ORFs (Overlaps).
Standard genetic code; the 30-codon minimum is a project choice (recorded). 2026-11-26: NO caps — every record and every length (the old 50-record cap and the
2 Mbp refusal are removed: the sequence is already traversed in 500 bp windows, and the ORF scan is linear); the circular-origin scan uses the whole record twice."""
import os, re
from graph_extract import G
BASES = "TCAG"
AA = "FFLLSSSSYY**CC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG"
CODON = {a + b + c: AA[16 * i + 4 * j + k] for i, a in enumerate(BASES) for j, b in enumerate(BASES) for k, c in enumerate(BASES)}
MIN_CODONS = 30
COMP = str.maketrans("ACGTacgt", "TGCAtgca")

def soft_masked(raw):
    """SOFT-MASKING (2026-11-26): in genomic FASTA, lowercase bases mark repeat / low-complexity regions (RepeatMasker, Ensembl
    "dna_sm"). The analysis upper-cases the sequence, which silently ERASED that information; the lowercase runs are now recorded first
    as 1-based closed intervals + the masked base count (an all-lowercase file is flagged: it may be a plain lowercase file, not masking)."""
    iv, start = [], None
    for i, c in enumerate(raw):
        if c.islower():
            if start is None: start = i
        elif start is not None: iv.append([start + 1, i]); start = None
    if start is not None: iv.append([start + 1, len(raw)])
    n = sum(b - a + 1 for a, b in iv)
    return {"soft_masked_bp": n, "soft_masked_intervals": iv, "all_lowercase": bool(raw) and n == len(raw)}

def records(path):
    """yields (name, UPPERCASE sequence, soft-mask record of the original case)"""
    name, seq = None, []
    for line in open(path, encoding="utf8", errors="ignore"):
        line = line.strip()
        if line.startswith(">"):
            if name is not None: raw = "".join(seq); yield name, raw.upper(), soft_masked(raw)
            name, seq = line[1:], []
        elif line: seq.append(re.sub(r"[^A-Za-z]", "", line))
    if name is not None: raw = "".join(seq); yield name, raw.upper(), soft_masked(raw)

def orfs(seq):
    out = []
    for strand, s in (("+", seq), ("-", seq.translate(COMP)[::-1])):
        L = len(s)
        for frame in range(3):
            i, start = frame, None
            while i + 3 <= L:
                aa = CODON.get(s[i:i + 3], "X")
                if start is None and s[i:i + 3] == "ATG": start = i
                if aa == "*" and start is not None:
                    n = (i - start) // 3
                    if n >= MIN_CODONS:
                        a, b = (start, i + 3) if strand == "+" else (L - (i + 3), L - start)
                        out.append({"strand": strand, "frame": frame + 1, "start": a + 1, "end": b, "codons": n, "protein": "".join(CODON.get(s[k:k + 3], "X") for k in range(start, i, 3))})
                    start = None
                elif aa == "*": start = None
                i += 3
    return sorted(out, key=lambda o: o["start"])

def extract(path):
    g = G(); total_orfs = 0; nrec = 0; seq_nodes = []
    for name, seq, mask in records(path):
        nrec += 1
        gc = (seq.count("G") + seq.count("C")) / max(1, len(seq))
        sn = g.node("Sequence", name.split()[0], name, length=len(seq), gc_fraction=round(gc, 4), **mask); seq_nodes.append(sn)
        prev = None
        for i in range(0, len(seq), 500):
            w = seq[i:i + 500]; wn = g.node("Window", f"{i + 1}-{i + len(w)}", f"GC {((w.count('G') + w.count('C')) / max(1, len(w))):.3f}", start=i + 1, end=i + len(w), gc_fraction=round((w.count("G") + w.count("C")) / max(1, len(w)), 4))
            g.edge(sn, wn, "Contains")
            if prev: g.edge(prev, wn, "Precedes")
            prev = wn
        found = orfs(seq); onodes = []
        # CIRCULAR genomes (header says complete genome / circular / plasmid / chromosome): genes can cross the origin (found on the real phiX174 file: A and B wrap, the linear scan missed them).
        # Scan the sequence extended by ITSELF (the whole record — an origin-crossing ORF can be as long as the record; the old 20 kb limit is removed), keep ORFs that start inside the record and end past its end; their end is reported modulo the length and `wraps` is true.
        if re.search(r"complete genome|circular|plasmid|chromosome", name, re.I):
            ext = seq + seq; L = len(seq)
            for o in orfs(ext):
                if o["start"] <= L < o["end"] and o["strand"] == "+": found.append({**o, "end": o["end"] - L, "wraps": True})
            found.sort(key=lambda o: o["start"])
        for k, o in enumerate(found):
            on = g.node("ORF", f"ORF{k + 1} {o['strand']}{o['start']}-{o['end']}", f"{o['codons']} codons, strand {o['strand']}, frame {o['frame']}", start=o["start"], end=o["end"], strand=o["strand"], frame=o["frame"], codons=o["codons"], wraps=bool(o.get("wraps")))
            pn = g.node("Protein", f"protein of ORF{k + 1}", o["protein"][:200], length=len(o["protein"]), sequence=o["protein"])
            g.edge(sn, on, "Contains"); g.edge(on, pn, "TranslatesTo"); onodes.append((on, o))
        for i in range(len(onodes)):
            for j in range(i + 1, len(onodes)):
                a, b = onodes[i][1], onodes[j][1]
                if not a.get("wraps") and not b.get("wraps") and b["start"] > a["end"]: break
                if a.get("wraps") or b.get("wraps") or (a["start"] <= b["end"] and b["start"] <= a["end"]):
                    if (a.get("wraps") or b.get("wraps")) and not _wrap_overlap(a, b): continue
                    ov = max(0, min(a["end"], b["end"]) - max(a["start"], b["start"]) + 1) if not (a.get("wraps") or b.get("wraps")) else _wrap_overlap(a, b)
                    g.edge(onodes[i][0], onodes[j][0], "Overlaps", overlap_bp=ov)
        total_orfs += len(found)
    return g.out([f"DNA {os.path.basename(path)}: {nrec} record(s), {total_orfs} ORFs of >= {MIN_CODONS} codons on both strands."], min_codons=MIN_CODONS, genetic_code="standard", entry_points=seq_nodes)

def _spans(o, L=10**12):
    """ORF as (start, end) intervals on the circular coordinate line: a wrapping ORF is two pieces (start..L) and (1..end)."""
    return [(o["start"], L), (1, o["end"])] if o.get("wraps") else [(o["start"], o["end"])]

def _wrap_overlap(a, b):
    tot = 0
    for x0, x1 in _spans(a):
        for y0, y1 in _spans(b): tot += max(0, min(x1, y1) - max(x0, y0) + 1)
    return tot
