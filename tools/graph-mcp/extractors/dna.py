"""DNA graph from FASTA: Sequence > GC windows (Follows chain) and ORFs on both strands (>= 30 codons, ATG..stop) > Protein (TranslatesTo); overlapping ORFs (Overlaps).
Standard genetic code; the 30-codon minimum is a project choice (recorded). Caps: 2 Mbp per record, 50 records."""
import os, re
from graph_extract import G
BASES = "TCAG"
AA = "FFLLSSSSYY**CC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG"
CODON = {a + b + c: AA[16 * i + 4 * j + k] for i, a in enumerate(BASES) for j, b in enumerate(BASES) for k, c in enumerate(BASES)}
MIN_CODONS = 30
COMP = str.maketrans("ACGTacgt", "TGCAtgca")

def records(path):
    name, seq = None, []
    for line in open(path, encoding="utf8", errors="ignore"):
        line = line.strip()
        if line.startswith(">"):
            if name is not None: yield name, "".join(seq).upper()
            name, seq = line[1:], []
        elif line: seq.append(re.sub(r"[^A-Za-z]", "", line))
    if name is not None: yield name, "".join(seq).upper()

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
    for name, seq in records(path):
        nrec += 1
        if nrec > 50: break
        if len(seq) > 2_000_000: raise ValueError(f"record {name[:40]} is over the 2 Mbp cap")
        gc = (seq.count("G") + seq.count("C")) / max(1, len(seq))
        sn = g.node("Sequence", name.split()[0], name, length=len(seq), gc_fraction=round(gc, 4)); seq_nodes.append(sn)
        prev = None
        for i in range(0, len(seq), 500):
            w = seq[i:i + 500]; wn = g.node("Window", f"{i + 1}-{i + len(w)}", f"GC {((w.count('G') + w.count('C')) / max(1, len(w))):.3f}", start=i + 1, end=i + len(w), gc_fraction=round((w.count("G") + w.count("C")) / max(1, len(w)), 4))
            g.edge(sn, wn, "Contains")
            if prev: g.edge(prev, wn, "Precedes")
            prev = wn
        found = orfs(seq); onodes = []
        for k, o in enumerate(found):
            on = g.node("ORF", f"ORF{k + 1} {o['strand']}{o['start']}-{o['end']}", f"{o['codons']} codons, strand {o['strand']}, frame {o['frame']}", start=o["start"], end=o["end"], strand=o["strand"], frame=o["frame"], codons=o["codons"])
            pn = g.node("Protein", f"protein of ORF{k + 1}", o["protein"][:200], length=len(o["protein"]), sequence=o["protein"])
            g.edge(sn, on, "Contains"); g.edge(on, pn, "TranslatesTo"); onodes.append((on, o))
        for i in range(len(onodes)):
            for j in range(i + 1, len(onodes)):
                a, b = onodes[i][1], onodes[j][1]
                if b["start"] > a["end"]: break
                if a["start"] <= b["end"] and b["start"] <= a["end"]:
                    ov = min(a["end"], b["end"]) - max(a["start"], b["start"]) + 1
                    g.edge(onodes[i][0], onodes[j][0], "Overlaps", overlap_bp=ov)
        total_orfs += len(found)
    return g.out([f"DNA {os.path.basename(path)}: {nrec} record(s), {total_orfs} ORFs of >= {MIN_CODONS} codons on both strands."], min_codons=MIN_CODONS, genetic_code="standard", entry_points=seq_nodes)
