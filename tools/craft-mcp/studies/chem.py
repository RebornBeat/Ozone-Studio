"""Chemistry study — what molecule-file primers teach a person to check, measured from an XYZ file (atom count, comment line, 'El x y z' per atom, angstroms; stdlib only).
Sources (web, 2026-11-18): Wikipedia "XYZ file format", ChemAxon XYZ format docs, MolScope "Coordinate formats compared: XYZ, PDB, mmCIF, SDF", RDKit DetermineBonds README, xyzgraph. They agree on: XYZ has NO formal standard and stores NO
bonds (elements + positions only, usually angstroms); bonds are INFERRED by distance < sum of covalent radii, often with a tolerance (one tool: an 8 % larger radius catches almost all expected bonds); inferred bond orders can be wrong
(radicals, missing hydrogens, complexes) and are checked against VALENCE rules; SDF V2000 connection tables carry real bonds / orders / charges; bond-length tables (C-C, C-H, C-O, O-H) are a geometry sanity check. The searches returned
NOTHING on molecular formula / weight, ring counting or aromatic-geometry checks: those are standard definitions used here and labelled so (Hill-order formula, average atomic weights, cyclomatic number rings = bonds - atoms + components).
Measured: atom count, formula (Hill order), molecular weight, inferred bonds (covalent radii: Cordero 2008, 1.08 tolerance), connected components, ring count (cyclomatic), per-element-pair mean bond length (angstrom), valence violations
(atoms with more bonds than the usual maximum), isolated atoms.
NOT computed: bond orders, aromaticity, formal charges, stereochemistry, energies / conformer quality, SDF / PDB / mmCIF reading."""
import math

RAD = {"H": .31, "B": .84, "C": .76, "N": .71, "O": .66, "F": .57, "Si": 1.11, "P": 1.07, "S": 1.05, "Cl": 1.02, "Br": 1.20, "I": 1.39}
MASS = {"H": 1.008, "B": 10.81, "C": 12.011, "N": 14.007, "O": 15.999, "F": 18.998, "Si": 28.085, "P": 30.974, "S": 32.06, "Cl": 35.45, "Br": 79.904, "I": 126.904}
MAXV = {"H": 1, "B": 4, "C": 4, "N": 4, "O": 2, "F": 1, "Cl": 1, "Br": 1, "I": 1, "Si": 4, "P": 5, "S": 6}


def parse(txt):
    lines = txt.strip().splitlines(); n = int(lines[0].split()[0])
    atoms = []
    for l in lines[2:2 + n]:
        p = l.split(); atoms.append((p[0].capitalize(), float(p[1]), float(p[2]), float(p[3])))
    return atoms


def study_atoms(atoms, tol=1.08):
    n = len(atoms); bonds = []
    for i in range(n):
        for j in range(i + 1, n):
            a, b = atoms[i], atoms[j]
            if a[0] not in RAD or b[0] not in RAD: continue
            d = math.dist(a[1:], b[1:])
            if 0.1 < d < tol * (RAD[a[0]] + RAD[b[0]]): bonds.append((i, j, d))
    deg = [0] * n
    for i, j, _ in bonds: deg[i] += 1; deg[j] += 1
    par = list(range(n))
    def f(x):
        while par[x] != x: par[x] = par[par[x]]; x = par[x]
        return x
    for i, j, _ in bonds: par[f(i)] = f(j)
    comps = len({f(i) for i in range(n)})
    counts = {}
    for a in atoms: counts[a[0]] = counts.get(a[0], 0) + 1
    order = (["C", "H"] if "C" in counts else []) + sorted(k for k in counts if k not in ("C", "H")) if "C" in counts else sorted(counts)
    formula = "".join(f"{k}{counts[k] if counts[k] > 1 else ''}" for k in order)
    pair = {}
    for i, j, d in bonds:
        k = "-".join(sorted((atoms[i][0], atoms[j][0]))); pair.setdefault(k, []).append(d)
    viol = [{"atom": i, "element": atoms[i][0], "bonds": deg[i], "max": MAXV[atoms[i][0]]} for i in range(n) if atoms[i][0] in MAXV and deg[i] > MAXV[atoms[i][0]]]
    return {"atoms": n, "formula_hill": formula, "molecular_weight": round(sum(MASS.get(a[0], 0.0) for a in atoms), 3), "unknown_elements": sorted({a[0] for a in atoms if a[0] not in RAD}),
            "inferred_bonds": len(bonds), "components": comps, "rings_cyclomatic": len(bonds) - n + comps, "mean_bond_length_angstrom": {k: round(sum(v) / len(v), 3) for k, v in sorted(pair.items())},
            "valence_violations": viol, "isolated_atoms": sum(1 for d in deg if d == 0)}


def study(path):
    with open(path, encoding="utf8") as fh: r = study_atoms(parse(fh.read()))
    r["not_computed"] = ["bond orders", "aromaticity", "formal charges", "stereochemistry", "energies / conformer quality", "SDF / PDB / mmCIF reading"]
    return r
