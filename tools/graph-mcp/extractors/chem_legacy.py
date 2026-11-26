# LEGACY — FOR COMPARISON ONLY UNTIL THE NATIVE CONVERGENCE IS BUILT, RUN AND COMPARED (operator 2026-11-26). The pre-convergence Python
# extractor, kept because chem.py (native chemistry AnalyzeMolecule) depends on a native binary not yet built. Nothing new is built here; retired after the converged extractor has
# run on the same files and its graphs were compared (recorded). Register: docs/SUPERSEDED_CODE_REGISTER_2026-11-26.md.
"""Molecule graph from XYZ: Molecule > Atom nodes, BondedTo edges, Ring nodes. A bond is drawn when the distance is below 1.2 x the sum of the covalent radii (a standard cheminformatics
heuristic — recorded in `analysis`, never a score); rings are the smallest cycles found by BFS (any size since 2026-11-26)."""
import math, os
from collections import deque
from graph_extract import G
RAD = {"H": 0.31, "C": 0.76, "N": 0.71, "O": 0.66, "F": 0.57, "P": 1.07, "S": 1.05, "Cl": 1.02, "Br": 1.20, "I": 1.39, "B": 0.84, "Si": 1.11, "Na": 1.66, "Li": 1.28, "K": 2.03, "Mg": 1.41, "Ca": 1.76, "Fe": 1.32, "Zn": 1.22}
FACTOR = 1.2

def extract(path):
    lines = open(path, encoding="utf8", errors="ignore").read().splitlines()
    n = int(lines[0].split()[0]); atoms = []
    for l in lines[2:2 + n]:
        t = l.split(); atoms.append((t[0].capitalize(), float(t[1]), float(t[2]), float(t[3])))
    if n > 400: raise ValueError("over the 400-atom cap")
    g = G(); mol = g.node("Molecule", os.path.basename(path), (lines[1].strip() if len(lines) > 1 else ""), atoms=n)
    ids = []
    for i, (el, x, y, z) in enumerate(atoms):
        a = g.node("Atom", f"{el}{i + 1}", f"{el} atom", element=el, x=x, y=y, z=z); ids.append(a); g.edge(mol, a, "Contains")
    adj = {i: [] for i in range(n)}
    for i in range(n):
        for j in range(i + 1, n):
            d = math.dist(atoms[i][1:], atoms[j][1:])
            if atoms[i][0] in RAD and atoms[j][0] in RAD and d < FACTOR * (RAD[atoms[i][0]] + RAD[atoms[j][0]]):   # 2026-11-26: no invented 0.8 Å radius — an element without a tabulated radius gets no inferred bond (counted below)
                adj[i].append(j); adj[j].append(i); g.edge(ids[i], ids[j], "BondedTo", length_angstrom=round(d, 3))
    no_radius = sorted({a[0] for a in atoms if a[0] not in RAD})   # 2026-11-26: reported, not guessed
    rings = set()
    for s in range(n):
        for nb in adj[s]:
            # shortest path from s back to s that starts through nb and does not reuse the edge s-nb
            prev = {nb: s}; dq = deque([nb]); found = None
            while dq and not found:
                u = dq.popleft()
                for w in adj[u]:
                    if w == s and prev[u] != s: found = u; break
                    if w not in prev and w != s: prev[w] = u; dq.append(w)
            if found:
                ring = tuple(sorted(_path(prev, found)))
                if len(ring) >= 3: rings.add(ring)   # 2026-11-26: rings of ANY size (the <= 8 limit removed)
    for k, r in enumerate(sorted(rings)):
        rn = g.node("Ring", f"ring {k + 1}", f"{len(r)}-membered ring", size=len(r), atoms=[atoms[i][0] + str(i + 1) for i in r])
        for i in r: g.edge(rn, ids[i], "Contains")
    formula = {}
    for a in atoms: formula[a[0]] = formula.get(a[0], 0) + 1
    return g.out([*([f"Elements without a tabulated covalent radius (no bonds inferred for them): {no_radius}."] if no_radius else []), f"Molecule {os.path.basename(path)}: {n} atoms, {len(g.edges) - n - sum(len(r) for r in rings)} bonds, {len(rings)} ring(s); composition {formula}."], bond_rule=f"distance < {FACTOR} x sum of covalent radii", entry_points=[mol])

def _path(prev, u):
    out = [u]
    while prev.get(u) is not None and prev[u] in prev:
        u = prev[u]; out.append(u)
    out.append(prev[out[-1]]) if out[-1] in prev else None
    return out
