"""Protein graph from FASTA — CONVERGED onto the native proteomics engine (2026-11-26; EDITED, not run). Measurement is native: one
`SequenceProperties` call per file (every record; seqprops: length, unknown residues, MW, pI, GRAVY, aromaticity, GRAVY per 50-residue
window, tryptic digest with monoisotopic masses). The extractor maps it to the graph: Protein > Chunk windows (Follows chain, GRAVY per window)
and tryptic Peptides (PartOf the protein, Follows each other). Corrections vs the legacy Python (protein_legacy.py, comparison only):
non-standard residues are counted and left out of GRAVY (were 0); a peptide containing a letter with no residue mass has NO mass (was 0 Da);
every protein is an entry point (the legacy append was commented out by mistake)."""
import json, os, subprocess
from graph_extract import G
BIN = os.environ.get("OZONE_PROTEOMICS_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "proteomics"))

def extract(path):
    p = subprocess.run([BIN, "--input", json.dumps({"type": "SequenceProperties", "file_path": os.path.abspath(path)})], capture_output=True, text=True, timeout=86400)
    if p.returncode != 0: raise RuntimeError(f"native proteomics engine failed: {p.stderr[:500]}")
    o = json.loads(p.stdout)
    if not o.get("success"): raise RuntimeError(f"native proteomics engine: {o.get('error')}")
    sp = o.get("sequence_properties") or {}
    g = G(); prot_nodes = []
    for r in sp.get("proteins") or []:
        pn = g.node("Protein", r["id"], r["id"], length=r.get("length"), unknown_residues=r.get("unknown_residues"), gravy=r.get("gravy"),
                    molecular_weight=r.get("molecular_weight"), isoelectric_point=r.get("isoelectric_point"), sequence=r.get("sequence"))
        prot_nodes.append(pn); prev = None
        for w in r.get("gravy_windows_50") or []:
            seq = (r.get("sequence") or "")[w["start"] - 1:w["end"]]
            cn = g.node("Chunk", f"{w['start']}-{w['end']}", seq, start=w["start"], end=w["end"], gravy=w["gravy"], unknown_residues=w["unknown_residues"])
            g.edge(pn, cn, "Contains")
            if prev: g.edge(prev, cn, "Follows")
            prev = cn
        prev = None
        for t in r.get("tryptic_peptides") or []:
            qn = g.node("Peptide", f"{t['start']}-{t['end']}", t["peptide"], start=t["start"], end=t["end"], monoisotopic_mass=t["monoisotopic_mass"], length=t["end"] - t["start"] + 1)
            g.edge(qn, pn, "PartOf")
            if prev: g.edge(prev, qn, "Follows")
            prev = qn
    return g.out([f"Protein {os.path.basename(path)}: {len(prot_nodes)} record(s) (native engine)."], domain="proteomics", engine="native proteomics SequenceProperties",
                 trypsin_rule="cleave after K/R unless followed by P", hydropathy="Kyte-Doolittle", entry_points=prot_nodes)
