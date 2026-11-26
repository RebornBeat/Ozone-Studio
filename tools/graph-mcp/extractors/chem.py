"""Molecule graph from XYZ — CONVERGED onto the native chemistry engine (2026-11-26; EDITED, not run). Measurement is native: the extractor
calls the chemistry pipeline's `AnalyzeMolecule` on the XYZ text (molparse: parse_xyz, capless cell-grid bond inference, SSSR rings, bond
lengths from the geometry) and only maps its output to the graph: Molecule > Atom nodes (element, x, y, z), BondedTo edges (length in A),
Ring nodes (Contains the ring atoms). Changes from the previous Python parse, STATED: (1) the 400-atom refusal is gone (the native bond
search is an exact cell grid, every atom processed); (2) the bond rule is the native one, 0.4 A < d < r_i + r_j + 0.45 A (the Python rule
was 1.2 x (r_i + r_j)); (3) elements without a radius are reported by the engine's notes, never guessed. The previous body is in git
(`git show 840bb4b:tools/graph-mcp/extractors/chem.py`)."""
import json, os, subprocess
from graph_extract import G
BIN = os.environ.get("OZONE_CHEMISTRY_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "chemistry"))

def extract(path):
    text = open(path, encoding="utf8", errors="ignore").read()
    req = {"action": {"type": "AnalyzeMolecule", "molecule": {"XYZ": text}, "compute_properties": False, "find_functional_groups": False, "generate_3d": False}}
    p = subprocess.run([BIN], input=json.dumps(req), capture_output=True, text=True, timeout=86400)
    if p.returncode != 0: raise RuntimeError(f"native chemistry engine failed: {p.stderr[:500]}")
    out = json.loads(p.stdout)
    if not out.get("success"): raise RuntimeError(f"native chemistry engine: {out.get('error')}")
    res = out.get("result") or {}; mol = res.get("Molecule") or res
    atoms, bonds, rings = mol.get("atoms") or [], mol.get("bonds") or [], mol.get("rings") or []
    g = G(); first = text.splitlines()[1].strip() if len(text.splitlines()) > 1 else ""
    m = g.node("Molecule", os.path.basename(path), first, atoms=len(atoms), formula=mol.get("formula"))
    ids = {}
    for a in atoms:
        pos = a.get("position") or {}
        ids[a["atom_id"]] = g.node("Atom", f"{a['element']}{a['atom_id'] + 1}", f"{a['element']} atom", element=a["element"], x=pos.get("x"), y=pos.get("y"), z=pos.get("z"), in_ring=a.get("is_in_ring"))
        g.edge(m, ids[a["atom_id"]], "Contains")
    for b in bonds:
        if b["atom1_id"] in ids and b["atom2_id"] in ids:
            g.edge(ids[b["atom1_id"]], ids[b["atom2_id"]], "BondedTo", length_angstrom=None if b.get("bond_length") is None else round(b["bond_length"], 3), order=b.get("bond_order"))
    for k, r in enumerate(rings):
        rn = g.node("Ring", f"ring {k + 1}", f"{r['size']}-membered ring", size=r["size"], aromatic=r.get("is_aromatic"), atoms=[f"{atoms[i]['element']}{i + 1}" for i in r.get("atoms", []) if i < len(atoms)])
        for i in r.get("atoms", []):
            if i in ids: g.edge(rn, ids[i], "Contains")
    notes = list(mol.get("notes") or [])
    return g.out([*notes, f"Molecule {os.path.basename(path)}: {len(atoms)} atoms, {len(bonds)} bonds, {len(rings)} rings (native engine)."],
                 domain="chemistry", engine="native chemistry AnalyzeMolecule", bond_rule="0.4 A < d < r_i + r_j + 0.45 A (native)", entry_points=[m])
