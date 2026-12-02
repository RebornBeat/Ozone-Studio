#!/usr/bin/env python3
"""Writes ui/src/graphRenderers/emittedEdgeTypes.json from the relationship audit (2026-12-01): per modality, the edge types some code path of the pipeline CONSTRUCTS
(`emitted`) and the declared ones that are not (`never_emitted`). The UI's generic edge renderer reads it so a modality without a dedicated renderer still tells real
from schema-only edges. `--check` exits 1 when the file on disk differs from a fresh scan (run it with the audit; regenerate after a pipeline edit)."""
import importlib.util, json, os, sys
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
spec = importlib.util.spec_from_file_location("audit", os.path.join(ROOT, "tools", "relationship_audit", "audit_relationship_emission.py"))
audit = importlib.util.module_from_spec(spec); spec.loader.exec_module(audit)
scan = audit.scan()
ledger = json.load(open(os.path.join(ROOT, "assets", "pipelines", "modalities", "reserved_edge_types.json")))
derived = ledger.get("derived_by_rule", {})  # edges the graph derivation engine (src/graph_derive.rs) adds to a persisted graph: real once derived
out = {}
for m, v in sorted(scan.items()):
    d = set(derived.get(m, []))
    out[m] = {"emitted": sorted(set(v["emitted"]) | d), "derived_by_rule": sorted(d), "never_emitted": sorted(set(v["never_emitted"]) - d)}
text = json.dumps(out, indent=1, ensure_ascii=False) + "\n"
path = os.path.join(ROOT, "ui", "src", "graphRenderers", "emittedEdgeTypes.json")
if "--check" in sys.argv:
    cur = open(path).read() if os.path.exists(path) else ""
    if cur != text:
        print("emittedEdgeTypes.json is stale — run tools/relationship_audit/gen_ui_emitted_edges.py"); sys.exit(1)
    print("emittedEdgeTypes.json is current"); sys.exit(0)
open(path, "w").write(text)
print(f"wrote {path} ({len(out)} modalities)")
