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
    # CONSTRUCTION-AWARE (2026-12-15): a mention only counts as a construction site when it is not a PATTERN: not before a `=>` on its line (a match arm), not after `==` / `!=`, not inside `matches!(`.
    # The first version counted any `Type::Variant` mention, so a type that was only MATCHED ON (math's Axiom / Theorem / Definition) was reported built. `mentioned_only` lists those.
    def constructs(v):
        names = [et] + list(alias) + ["NodeType"]
        for line in src.split("\n"):
            for nm in names:
                for mm in re.finditer(rf"\b{re.escape(nm)}::{v}\b", line):
                    pre, post = line[:mm.start()], line[mm.end():]
                    if "matches!(" in pre or re.search(r"(==|!=)\s*$", pre.rstrip() + " ") or re.search(r"(==|!=)\s*\S*$", pre): continue
                    if "=>" in post and "=>" not in pre: continue          # an arm pattern (before the arrow)
                    if re.match(r"\s*\|", post) and "=>" in line: continue  # an or-pattern of an arm
                    return True
        return False
    mentioned_only = [v for v in vs if re.search(rf'\b{et}::{v}\b', src) and not constructs(v) and not typed(v) and not named(v)]
    un = [v for v in vs if not constructs(v) and not typed(v) and not named(v)]
    D += len(vs); T += len(un); rows.append((m, len(vs), un, mentioned_only))
out = ["| modality | declared | never built | the types | only matched on, never constructed (was counted built) |", "|---|---|---|---|---|"] + [f"| {m} | {n} | {len(u)} | {' '.join(u)} | {' '.join(mo)} |" for m, n, u, mo in rows] + ["", f"Total: {D} declared, {T} never built."]
print("\n".join(out))
