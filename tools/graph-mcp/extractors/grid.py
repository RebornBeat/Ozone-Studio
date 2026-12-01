"""Grid graph (thermal / depth / any 2-D numeric field) — CONVERGED onto the native engine (2026-11-27; EDITED, not run). Measurement is
native: the thermal crate's `ComputeTileZones` (real.rs — a faithful port of the previous numpy extractor, now grid_legacy.py): 32x32 tile
grid, tercile classes RELATIVE to this field, same-class 4-connected zones (EVERY zone, single-tile ones included — the legacy only counted
them), detail zones PartOf their most-shared neighbour, AdjacentTo + direction between touching zones, the raw tile class map in `analysis`.
This file only READS the array (.npy / .csv / .mat via the native MAT reader; HxWxC is averaged over C, as before) and maps the result."""
import json, os, subprocess
import numpy as np
from graph_extract import G
BIN = os.environ.get("OZONE_THERMAL_BIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "target", "pipelines", "release", "thermal"))

def read(path):
    if path.endswith(".mat"):
        import sys as _s; _s.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "shared")); from native_mat import loadmat
        d = loadmat(path); k = [k for k in d if not k.startswith("__")][0]; a = np.asarray(d[k], float)
    else:
        a = np.load(path) if path.endswith(".npy") else np.genfromtxt(path, delimiter=",")
    a = np.asarray(a, float)
    if a.ndim == 3: a = a.mean(axis=2)
    if a.ndim != 2: raise ValueError("expected a 2-D array (or HxWxC averaged over C)")
    return a

def extract(path):
    a = read(path)
    p = subprocess.run([BIN], input=json.dumps({"type": "ComputeTileZones", "grid": a.tolist(), "tiles": 32}), capture_output=True, text=True, timeout=86400)
    if p.returncode != 0 and not p.stdout.strip(): raise RuntimeError(f"native thermal engine failed: {p.stderr[:500]}")
    o = json.loads(p.stdout)
    if not o.get("success"): raise RuntimeError(f"native thermal engine: {o.get('error')}")
    h, w = o["height"], o["width"]; g = G()
    root = g.node("Field", os.path.basename(path), f"{h}x{w} field, min {o['min']:.4g}, max {o['max']:.4g}", height=h, width=w, min=o["min"], max=o["max"], mean=o["mean"])
    zn = []
    for z in o["zones"]:
        n = g.node("Zone", f"{z['value_class']} zone", f"{z['value_class']} zone ({z['scale']}) covering {z['area_share']:.1%} of the field, mean value {z['mean_value']:.4g}",
                   value_class=z["value_class"], scale=z["scale"], tiles=z["tiles"], area_share=z["area_share"], mean_value=z["mean_value"], bbox=z["bbox"])
        g.edge(root, n, "Contains"); zn.append(n)
    for e in o["adjacency"]:
        g.edge(zn[e["a"]], zn[e["b"]], "AdjacentTo", shared_tile_edges=e["shared_tile_edges"]); g.edge(zn[e["a"]], zn[e["b"]], e["direction"])
    # §A 63 (2026-12-01): PartOf comes from the detail-size RULE (a nomination). Judged NO → no edge (the row stays in the engine output for
    # review); judged YES → PartOf with its verdict; unjudged (no model on this route) → PartOf that says it is a nomination.
    for e in o["part_of"]:
        if e.get("rejected"): continue
        j = e.get("judgement")
        g.edge(zn[e["zone"]], zn[e["of"]], "PartOf", **({"judgement": j} if j else {"nominated": True, "basis": "zone under 0.5 % of tiles -> most-shared neighbour (rule)"}))
    return g.out([f"Field {os.path.basename(path)}: {len(zn)} value zones from a {o['tile_cols']}x{o['tile_rows']} tile traversal (native engine; every zone kept)."],
                 tile_classes=o["tile_classes"], tile_cols=o["tile_cols"], tile_rows=o["tile_rows"], tercile_cuts=o["tercile_cuts"], rules=o["rules"], engine="native thermal ComputeTileZones", entry_points=[root])
