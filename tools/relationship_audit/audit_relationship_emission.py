#!/usr/bin/env python3
"""J1 (written 2026-11-25, EDITED — standing audit; the scan was run once by hand): for every modality pipeline (`assets/pipelines/modalities/*/main.rs`) list each `*EdgeType` variant and whether any CALL SITE emits it (`Enum::Variant` outside the enum definition and outside its Display/as_str mapping). Also reports, from `zsei_data/graphs`, the edge/node types actually RECORDED per modality
and zero-edge graphs, and, from `~/ozone-data/real/<modality dir>`, which modalities have real fixture data but no recorded graph. Output: a JSON report + a table; `--baseline <file>` compares against a ratchet baseline (types newly declared-but-unemitted FAIL, types newly emitted are reported as progress). Method caveat: static scan — a type emitted through a string or another file is a CANDIDATE gap to verify at the call site.
Usage: audit_relationship_emission.py [--out report.json] [--baseline emission_baseline.json] [--write-baseline emission_baseline.json]"""
import collections, glob, json, os, re, sys
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
def scan():
    out = {}
    for d in sorted(glob.glob(f"{ROOT}/assets/pipelines/modalities/*/main.rs")):
        m = d.split("/")[-2]; s = open(d).read()
        for em in re.finditer(r"pub enum (\w*EdgeType)\s*\{(.*?)\n\}", s, re.S):
            en = em.group(1); variants = re.findall(r"^\s{4}([A-Z]\w*)\s*(?:,|\{|\()?\s*(?://.*)?$", em.group(2), re.M); body = s.replace(em.group(0), ""); emitted = []; never = []
            for v in variants:
                uses = [l for l in body.splitlines() if re.search(rf"\b{en}::{v}\b", l) and not re.search(rf'=>\s*"{v}"', l) and not re.search(rf'"{v}"\s*=>', l)]
                (emitted if uses else never).append(v)
            out[m] = {"enum": en, "declared": len(variants), "emitted": emitted, "never_emitted": never}
    return out
def recorded():
    per = collections.defaultdict(lambda: {"files": 0, "zero_edge": 0, "edge_types": collections.Counter(), "node_types": collections.Counter()})
    for f in glob.glob(f"{ROOT}/zsei_data/graphs/*.json"):
        try: g = json.load(open(f))
        except Exception: continue
        if "nodes" not in g: continue
        mod = g.get("kind") if g.get("modality") == "structured" else os.path.basename(f).rsplit("_", 1)[0]; p = per[mod]; p["files"] += 1; p["zero_edge"] += (len(g.get("edges", [])) == 0)
        for e in g.get("edges", []): p["edge_types"][e.get("edge_type", "")] += 1
        for n in g["nodes"]: p["node_types"][n.get("node_type", "")] += 1
    return {m: {"files": p["files"], "zero_edge": p["zero_edge"], "edge_types": dict(p["edge_types"]), "node_types": dict(p["node_types"])} for m, p in per.items()}
def fixtures():
    base = os.path.expanduser("~/ozone-data/real"); out = {}
    if os.path.isdir(base):
        for d in sorted(os.listdir(base)):
            p = os.path.join(base, d)
            if os.path.isdir(p): out[d] = sum(len(f) for _, _, f in os.walk(p))
    return out
def main(a):
    rep = {"emission": scan(), "recorded": recorded(), "fixtures_files_by_dir": fixtures()}
    # modalities with fixture data but no recorded graph (directory name ↔ modality name loosely: lower-case equality or prefix)
    rec = {m.lower() for m in rep["recorded"]}; rep["fixture_without_recorded_graph"] = sorted(d for d, n in rep["fixtures_files_by_dir"].items() if n and not any(d.lower() == r or d.lower().startswith(r) or r.startswith(d.lower()) for r in rec))
    if "--out" in a: json.dump(rep, open(os.path.expanduser(a[a.index("--out") + 1]), "w"), indent=1)
    if "--write-baseline" in a: json.dump({m: v["never_emitted"] for m, v in rep["emission"].items()}, open(os.path.expanduser(a[a.index("--write-baseline") + 1]), "w"), indent=1)
    print(f"{'modality':16s} declared emitted never"); [print(f"{m:16s} {v['declared']:8d} {len(v['emitted']):7d} {len(v['never_emitted']):5d}") for m, v in rep["emission"].items()]
    print("recorded graphs with ZERO edges:", {m: v["zero_edge"] for m, v in rep["recorded"].items() if v["zero_edge"]}); print("fixture data without a recorded graph:", rep["fixture_without_recorded_graph"])
    if "--check-buckets" in a:
        # 2026-12-01: EVERY declared-but-not-emitted type is in EXACTLY ONE bucket of reserved_edge_types.json: `reserved` (WITH a reason), `derived_by_rule`
        # (src/graph_derive.rs rules), or `to_emit_next` (the data it needs). Fails on: a silent type (no bucket), a type in two buckets, an entry with an
        # empty reason. Types listed but now EMITTED are reported as progress (remove them), not failures.
        led = json.load(open(os.path.join(ROOT, "assets/pipelines/modalities/reserved_edge_types.json")))
        R = led.get("reserved", {}); N = led.get("to_emit_next", {}); D = led.get("derived_by_rule", {}); silent = []; dup = []; noreason = []; stale = []
        for m, v in rep["emission"].items():
            never = set(v["never_emitted"]); emitted = set(v["emitted"])
            for t in sorted(never):
                bs = [b for b, s2 in (("reserved", set(R.get(m, {}))), ("to_emit_next", set(N.get(m, []))), ("derived_by_rule", set(D.get(m, [])))) if t in s2]
                if not bs: silent.append((m, t))
                if len(bs) > 1: dup.append((m, t, bs))
            noreason += [(m, t) for t, r in R.get(m, {}).items() if not str(r).strip()]
            stale += [(m, t) for t in sorted(emitted) if t in R.get(m, {}) or t in N.get(m, []) or t in D.get(m, [])]
        print("SILENT (declared, not emitted, in no bucket):", silent); print("IN TWO BUCKETS:", dup); print("RESERVED WITHOUT A REASON:", noreason); print("listed but now emitted (progress; remove):", stale)
        if silent or dup or noreason: sys.exit(1)
    if "--baseline" in a:
        base = json.load(open(os.path.expanduser(a[a.index("--baseline") + 1]))); worse = []; better = []
        for m, v in rep["emission"].items():
            old = set(base.get(m, [])); new = set(v["never_emitted"])
            worse += [(m, t) for t in sorted(new - old)]; better += [(m, t) for t in sorted(old - new)]
        print("progress (now emitted):", better); print("REGRESSION (declared but newly unemitted):", worse); sys.exit(1 if worse else 0)
if __name__ == "__main__": main(sys.argv[1:])
