#!/usr/bin/env python3
"""H11 (written 2026-11-25, EDITED — not run): turn a gate / sanity / validation / bias-audit / campaign report into a RUN-RECORD graph (modality `run_record`) and record it with graph-mcp, so decisions and validations are graph entities with provenance (Run › Step, Record, ContainerRef, ProfileRef, TableRef).
Usage: record_run.py <kind: gate|validation|sanity|bias_audit|campaign> <report.json> [--containers 1,2,…] [--profile name] [--run-name name] [--campaign name]. Scalars of the report become Record properties; the whole report is kept as `values_json`."""
import json, os, sys, time, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
def main(a):
    kind, rp = a[0], os.path.expanduser(a[1]); opt = {a[i]: a[i + 1] for i in range(2, len(a) - 1) if a[i].startswith("--")}; rep = json.load(open(rp))
    ok = {"gate": rep.get("accept"), "validation": rep.get("pass"), "sanity": rep.get("critical_failures", 1) == 0}.get(kind)
    refs = {"containers": [int(x) for x in opt.get("--containers", "").split(",") if x], **({"profile": opt["--profile"]} if "--profile" in opt else {}), **({"table_sha256": rep["table_sha256"]} if rep.get("table_sha256") else {})}
    steps = []
    if kind == "campaign": steps = [{"id": s["id"], "status": s.get("status"), "error": s.get("error")} for s in rep.get("steps", [])]
    doc = {"run": {"name": opt.get("--run-name", f"{kind}-{time.strftime('%Y%m%d_%H%M%S')}"), "campaign": opt.get("--campaign"), "finished": time.strftime("%Y-%m-%d %H:%M:%S"), "steps": steps},
           "records": [{"kind": "validation" if kind == "campaign" else kind, "name": os.path.basename(rp)[:-5], "ok": ok, "values": {k: v for k, v in rep.items() if not isinstance(v, (dict, list))} | {"report": os.path.relpath(rp, os.path.expanduser("~/ozone-data")) if rp.startswith(os.path.expanduser("~/ozone-data")) else rp}, "intervals": {k: v for k, v in rep.items() if "ci95" in k}, "refs": refs}]}
    p = os.path.join(os.path.expanduser("~/ozone-data/voicebox/records"), os.path.basename(rp)[:-5] + ".run_record.json"); os.makedirs(os.path.dirname(p), exist_ok=True); json.dump(doc, open(p, "w"), indent=1)
    from host_call import call
    r = call("graph_build", {"modality": "run_record", "path": p}); print(json.dumps({k: r.get(k) for k in ("recorded_container_id", "nodes", "edges")}))
if __name__ == "__main__": main(sys.argv[1:]) if len(sys.argv) >= 3 else print(__doc__)
