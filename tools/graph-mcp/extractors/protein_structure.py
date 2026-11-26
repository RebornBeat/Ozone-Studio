"""Protein STRUCTURE TOPOLOGY graph (written 2026-11-26, EDITED, not run): modality `protein_structure`, input a .pdb / .ent / .cif / .mmcif file. The MEASUREMENT is
the native proteomics pipeline (`AnalyzeStructureFile`, structure.rs); this extractor only turns its result into nodes and relationships. Everything goes in, no caps:
  Structure > Chain (Contains; every model's conformers are chains `m<model>:<chain>`) > Residue (Contains; one-letter, number, insertion code, CA position, B, atom
  count) with Precedes along the chain (sequence order); SecondaryStructure segments (declared HELIX/SHEET) —Contains→ the residues in their range;
  ContactsWith between residues for EVERY CA–CA contact (< 8 Å, |i−j| >= 3; distance on the edge).
Chain properties: sequence, SEQRES, UniProt accession, radius of gyration, centroid, bounding box, helix/sheet fractions, mass, pI.
Not present (stated in the analysis, a gap — not a cap): INTER-chain contacts (the engine measures contacts within a chain) and side-chain atoms."""
import json, os, subprocess
from graph_extract import G
BIN = os.environ.get("OZONE_PROTEOMICS_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "proteomics"))
def extract(path):
    p = subprocess.run([BIN, "--input", json.dumps({"type": "AnalyzeStructureFile", "path": os.path.abspath(path)})], capture_output=True, text=True, timeout=86400)
    j = json.loads(p.stdout or "{}")
    if not j.get("success"): raise RuntimeError(f"AnalyzeStructureFile failed: {j.get('error') or p.stderr[-300:]}")
    st = j["structure_study"]; g = G()
    root = g.node("Structure", st.get("id") or os.path.basename(path), f"{st.get('format')} {st.get('method') or ''}".strip(), resolution_a=st.get("resolution_a"), hetero_atoms=st.get("hetero_atoms"), notes=st.get("notes"))
    n_res = n_con = 0
    for c in st["chains"]:
        geo = c.get("geometry") or {}
        cn = g.node("Chain", c["chain"], f"{len(c['residues'])} residues", sequence=c.get("sequence"), seqres=c.get("seqres"), uniprot=c.get("uniprot"), radius_of_gyration_a=geo.get("radius_of_gyration_a"),
                    centroid=geo.get("centroid"), bbox_min=geo.get("bbox_min"), bbox_max=geo.get("bbox_max"), helix_sheet_fractions=c.get("helix_sheet_fractions"), mass_da=c.get("mass_da"), isoelectric_point=c.get("isoelectric_point"),
                    contacts_total=geo.get("contacts_total"), contact_definition=geo.get("contact_definition"))
        g.edge(root, cn, "Contains")
        rid = {}; prev = None
        for r in c["residues"]:
            rn = g.node("Residue", f"{c['chain']}:{r['name']}{r['number']}{r['icode'].strip()}", r["one"], number=r["number"], icode=r["icode"], name=r["name"], one=r["one"], ca=r["ca"], b=r["b"], atoms=r["atoms"], index=r["index"])
            rid[r["index"]] = rn; g.edge(cn, rn, "Contains"); n_res += 1
            if prev is not None: g.edge(prev, rn, "Precedes")
            prev = rn
        by_num = {}
        for r in c["residues"]: by_num.setdefault(r["number"], []).append(rid[r["index"]])
        for k, s in enumerate(c.get("secondary_structure") or []):
            sn = g.node("SecondaryStructure", f"{c['chain']} {s['kind']} {s['start']}-{s['end']}", s["kind"], kind=s["kind"], start=s["start"], end=s["end"], source="declared in the file (HELIX/SHEET or _struct_conf)")
            g.edge(cn, sn, "Contains")
            for num in range(s["start"], s["end"] + 1):
                for x in by_num.get(num, []): g.edge(sn, x, "Contains")
        for a, b, d in geo.get("contacts") or []:
            g.edge(rid[a], rid[b], "ContactsWith", distance_a=d, measure="CA–CA"); n_con += 1
    return g.out([f"Protein structure {st.get('id')}: {len(st['chains'])} chain(s), {n_res} residues, {n_con} CA–CA contacts (every one)."], domain="protein structure", entry_points=[st.get("id")],
                 not_present=["inter-chain contacts (the engine measures within-chain contacts)", "side-chain atoms"])
