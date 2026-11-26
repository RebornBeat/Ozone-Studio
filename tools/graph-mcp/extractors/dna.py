"""DNA graph from FASTA — CONVERGED onto the native dna engine (2026-11-26; EDITED, not run). Measurement is native: each FASTA RECORD is sent
SEPARATELY (with its own header) to the dna pipeline's `AnalyzeSequence` (six-frame ORF scan >= 30 codons, GC per 500 bp window, origin-wrapping
ORFs on circular genomes, soft-masked regions, composition). The extractor only maps the output to the graph: Sequence > Window (Precedes),
Sequence > ORF > Protein (TranslatesTo), ORF —Overlaps→ ORF (overlap in bp — graph logic over the native coordinates, wrap-aware), and the
soft-mask record on the Sequence. Records are NEVER concatenated (the native engine refuses a multi-record call). The previous Python body is
dna_legacy.py (comparison only)."""
import json, os, re, subprocess
from graph_extract import G
BIN = os.environ.get("OZONE_DNA_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "dna"))
MIN_CODONS = 30

def fasta_records(path):
    """(header line, record text with that header) — one per record, original case kept (the engine reads soft-masking from it)."""
    head, lines = None, []
    for line in open(path, encoding="utf8", errors="ignore"):
        line = line.rstrip("\n")
        if line.startswith(">"):
            if head is not None: yield head, "\n".join([head] + lines)
            head, lines = line, []
        elif line.strip(): lines.append(line.strip())
    if head is not None: yield head, "\n".join([head] + lines)

def native(record_text):
    req = {"action": {"type": "AnalyzeSequence", "sequence": {"FASTA": record_text}, "sequence_type": "DNA", "compute_statistics": True, "find_orfs": True}}
    p = subprocess.run([BIN], input=json.dumps(req), capture_output=True, text=True, timeout=86400)
    if p.returncode != 0: raise RuntimeError(f"native dna engine failed: {p.stderr[:500]}")
    o = json.loads(p.stdout)
    if not o.get("success"): raise RuntimeError(f"native dna engine: {o.get('error')}")
    r = o.get("result") or {}
    return r.get("Analysis") or r.get("analysis") or r

def _spans(o, L):
    return [(o["start"], L), (1, o["end"])] if o.get("wraps_origin") else [(o["start"], o["end"])]

def _overlap(a, b, L):
    return sum(max(0, min(x1, y1) - max(x0, y0) + 1) for x0, x1 in _spans(a, L) for y0, y1 in _spans(b, L))

def extract(path):
    g = G(); total = 0; nrec = 0; seq_nodes = []
    for header, text in fasta_records(path):
        nrec += 1; a = native(text); md = a.get("metadata") or {}; L = a.get("length") or 0
        name = header[1:].strip()
        sn = g.node("Sequence", name.split()[0] if name else f"record {nrec}", name, length=L, gc_fraction=None if a.get("gc_content") is None else round(a["gc_content"] / 100, 4),
                    soft_masked_bp=md.get("soft_masked_bp"), soft_masked_intervals=[[f["start"], f["end"]] for f in a.get("features") or [] if (f.get("qualifiers") or {}).get("source") == "soft_masked"],
                    all_lowercase=md.get("all_lowercase"), circular_header=md.get("circular_header"), origin_wrap_scan=md.get("origin_wrap_scan"))
        seq_nodes.append(sn); prev = None
        for s0, e0, gc in md.get("gc_windows") or []:
            wn = g.node("Window", f"{s0}-{e0}", f"GC {gc:.3f}", start=s0, end=e0, gc_fraction=gc); g.edge(sn, wn, "Contains")
            if prev: g.edge(prev, wn, "Precedes")
            prev = wn
        orfs = sorted(a.get("orfs") or [], key=lambda o: o["start"]); onodes = []
        for k, o in enumerate(orfs):
            strand = "+" if o.get("strand") in ("Forward", "+") else "-"
            on = g.node("ORF", f"ORF{k + 1} {strand}{o['start']}-{o['end']}", f"{o['protein_length']} codons, strand {strand}, frame {o['frame'] + 1}", start=o["start"], end=o["end"], strand=strand,
                        frame=o["frame"] + 1, codons=o["protein_length"], wraps_origin=bool(o.get("wraps_origin")), stop_codon=o.get("stop_codon"))
            pn = g.node("Protein", f"protein of ORF{k + 1}", o["protein_sequence"][:200], length=o["protein_length"], sequence=o["protein_sequence"])
            g.edge(sn, on, "Contains"); g.edge(on, pn, "TranslatesTo"); onodes.append((on, o))
        for i in range(len(onodes)):
            for j in range(i + 1, len(onodes)):
                a_, b_ = onodes[i][1], onodes[j][1]
                if not a_.get("wraps_origin") and not b_.get("wraps_origin") and b_["start"] > a_["end"]: break
                ov = _overlap(a_, b_, L)
                if ov > 0: g.edge(onodes[i][0], onodes[j][0], "Overlaps", overlap_bp=ov)
        total += len(orfs)
    return g.out([f"DNA {os.path.basename(path)}: {nrec} record(s), {total} ORFs of >= {MIN_CODONS} codons on both strands (native engine)."],
                 min_codons=MIN_CODONS, genetic_code="standard", engine="native dna AnalyzeSequence", entry_points=seq_nodes)
