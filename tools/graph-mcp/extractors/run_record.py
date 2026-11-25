"""H11 (written 2026-11-25, EDITED — not run): RUN / GATE / VALIDATION / MEASUREMENT records as graph nodes. Input JSON = {"run": {"name", "campaign"?, "started", "finished", "code_version"?, "measure_spec"?, "steps":[{id,status,error?}]}, "records": [{"kind": "gate"|"validation"|"sanity"|"bias_audit"|"measurement", "name", "ok"?: bool,
"values": {…}, "intervals"?: {…}, "refs": {"containers":[ids], "profile"?: name, "table_sha256"?: …, "excluded_speakers"?: n}}]}. Nodes: Run > Step; Record (kind-labelled) with its values as properties; Container reference nodes. Edges: Contains (Run → Step / Record), RunOf (Step → Record), ValidatedBy (Profile/Table reference → Record),
DerivedFrom (Record → Container references). Provenance chain table → containers → recordings is thereby a path, and a missing gate is visible as an absent edge, never a default. Modality `run_record` (ext .json)."""
import json
from graph_extract import G
def extract(path):
    d = json.load(open(path)); g = G(); run = d.get("run") or {}
    r = g.node("Run", run.get("name", "run"), f"run {run.get('name')}", **{k: v for k, v in run.items() if k not in ("steps", "name") and not isinstance(v, (dict, list))})
    steps = {}
    for s in run.get("steps", []):
        n = g.node("Step", s["id"], f"{s['id']}: {s.get('status')}", **{k: v for k, v in s.items() if k != "id"}); g.edge(r, n, "Contains"); steps[s["id"]] = n
    for i, rec in enumerate(d.get("records", [])):
        vals = rec.get("values") or {}
        n = g.node("Record", rec["name"], f"{rec['kind']} {rec['name']}", kind=rec["kind"], ok=rec.get("ok"), **{k: v for k, v in vals.items() if not isinstance(v, (dict, list))}, values_json=json.dumps(vals), intervals_json=json.dumps(rec.get("intervals") or {}))
        g.edge(r, n, "Contains")
        for sid, sn in steps.items():
            if rec.get("step") == sid: g.edge(sn, n, "RunOf")
        refs = rec.get("refs") or {}
        for cid in refs.get("containers", []):
            c = g.node("ContainerRef", str(cid), f"graph container {cid}", container_id=cid); g.edge(n, c, "DerivedFrom")
        if refs.get("profile"): p = g.node("ProfileRef", refs["profile"], f"profile {refs['profile']}", profile=refs["profile"]); g.edge(p, n, "ValidatedBy")
        if refs.get("table_sha256"): t = g.node("TableRef", refs["table_sha256"][:12], "table", sha256=refs["table_sha256"]); g.edge(t, n, "ValidatedBy")
    return g.out([f"Run {run.get('name')}: {len(steps)} steps, {len(d.get('records', []))} records."], domain="run record", entry_points=[run.get("name", "run")])
