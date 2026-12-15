#!/usr/bin/env python3
"""Which declared graph node types of each modality crate have no construction site. usage (repo root): python3 -I tools/calibration/node_type_catalogue.py [--write docs/FILE.md]"""
import glob, re, sys
M = "assets/pipelines/modalities/"
rows = []; D = T = 0
for f in sorted(glob.glob(M + "*/main.rs")):
    m = f.split("/")[-2]; s = open(f).read()
    r = re.search(r'pub enum (\w*Node\w*Type|\w*NodeKind)\s*\{(.*?)\n\}', s, re.S)
    if not r: continue
    et = r.group(1)
    vs = [x for x in re.findall(r'^\s*(?:#\[[^\]]*\]\s*)?([A-Z]\w*)', r.group(2), re.M) if x != "SuppliedRecord"]
    src = s + "".join(open(p).read() for p in glob.glob(M + m + "/*.rs") if not p.endswith("main.rs"))
    # built = used as `Type::Variant`, OR declared as the type of an analysis list in supplied_records::typed(&[("field", "Variant")]) (the shared drawing step builds it)
    typed = lambda v: re.search(rf'typed\(&\[[^\]]*\"{v}\"', src)
    # also built: under a short alias (`use ... NodeType as T` then `T::Fraction`) or named by a string a builder turns into the node (draw_regions(.., "RegionNode"))
    alias = set(re.findall(r'\b' + re.escape(et) + r' as (\w+)', src))
    named = lambda v: re.search(rf'"{v}"', src) or any(re.search(rf'\b{a}::{v}\b', src) for a in alias)
    un = [v for v in vs if not re.search(rf'\b{et}::{v}\b', src) and not re.search(rf'\bNodeType::{v}\b', src) and not typed(v) and not named(v)]
    D += len(vs); T += len(un); rows.append((m, len(vs), un))
out = ["| modality | declared | never built | the types |", "|---|---|---|---|"] + [f"| {m} | {n} | {len(u)} | {' '.join(u)} |" for m, n, u in rows] + ["", f"Total: {D} declared, {T} never built."]
print("\n".join(out))
