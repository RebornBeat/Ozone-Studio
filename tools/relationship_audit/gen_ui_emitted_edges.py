#!/usr/bin/env python3
"""Writes ui/src/graphRenderers/emittedEdgeTypes.json from the relationship audit (2026-12-01): per modality, the edge types some code path of the pipeline CONSTRUCTS
(`emitted`) and the declared ones that are not (`never_emitted`). The UI's generic edge renderer reads it so a modality without a dedicated renderer still tells real
from schema-only edges. `--check` exits 1 when the file on disk differs from a fresh scan (run it with the audit; regenerate after a pipeline edit)."""
import glob, importlib.util, json, os, re, sys
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
spec = importlib.util.spec_from_file_location("audit", os.path.join(ROOT, "tools", "relationship_audit", "audit_relationship_emission.py"))
audit = importlib.util.module_from_spec(spec); spec.loader.exec_module(audit)
scan = audit.scan()
ledger = json.load(open(os.path.join(ROOT, "assets", "pipelines", "modalities", "reserved_edge_types.json")))
derived = ledger.get("derived_by_rule", {})  # edges the graph derivation engine (src/graph_derive.rs) adds to a persisted graph: real once derived

def node_types(m):
    """(constructed, never constructed) *NodeType variants of a modality crate (2026-12-03). A static scan: a use as a match pattern, a comparison or a string→enum row is not a construction."""
    files = glob.glob(os.path.join(ROOT, "assets", "pipelines", "modalities", m, "*.rs"))
    texts = [re.sub(r"//[^\n]*", "", open(f).read()) for f in files]
    emitted, declared = set(), []
    for text in texts:
        for em in re.finditer(r"pub enum (\w*NodeType)\s*\{", text):
            name, i, depth = em.group(1), em.end(), 1
            while depth:
                depth += {"{": 1, "}": -1}.get(text[i], 0); i += 1
            body = re.sub(r"#\[[^\]]*\]", "", text[em.end():i - 1])
            variants = [v for v in (re.match(r"\s*([A-Z]\w*)", part) for part in body.split(",")) if v]
            declared += [v.group(1) for v in variants]
            for other in texts:
                for use in re.finditer(rf"\b{name}::([A-Z]\w*)", other):
                    v, before, after = use.group(1), other[max(0, use.start() - 60):use.start()], other[use.end():use.end() + 20]
                    if re.match(r"\s*(=>|\||\{\s*\.\.)", after) or re.search(r"(==|!=|\|)\s*$", before) or re.search(r"matches!\([^()]*,\s*$", before):
                        continue
                    if re.search(rf'"{v}"\s*=>\s*$', before):
                        continue
                    emitted.add(v)
    return sorted(emitted & set(declared)), sorted(set(declared) - emitted)

out = {}
for m, v in sorted(scan.items()):
    d = set(derived.get(m, []))
    out[m] = {"emitted": sorted(set(v["emitted"]) | d), "derived_by_rule": sorted(d), "never_emitted": sorted(set(v["never_emitted"]) - d)}
    made, not_made = node_types(m)
    out[m]["nodes_emitted"] = made
    out[m]["nodes_never_emitted"] = not_made
    out[m]["reserved"] = ledger.get("reserved", {}).get(m, {})  # declared, deliberately not emitted: type → recorded reason
text = json.dumps(out, indent=1, ensure_ascii=False) + "\n"
path = os.path.join(ROOT, "ui", "src", "graphRenderers", "emittedEdgeTypes.json")
if "--check" in sys.argv:
    cur = open(path).read() if os.path.exists(path) else ""
    if cur != text:
        print("emittedEdgeTypes.json is stale — run tools/relationship_audit/gen_ui_emitted_edges.py"); sys.exit(1)
    print("emittedEdgeTypes.json is current"); sys.exit(0)
open(path, "w").write(text)
print(f"wrote {path} ({len(out)} modalities)")
