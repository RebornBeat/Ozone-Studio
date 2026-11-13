# READ-ONLY export of the methodology / blueprint / AMT state, for the coherence audit. Run ON the host that owns the data dir:
#   ssh root@<eu> "python3 - /opt/ozone-studio/zsei_data 60000" < tools/container-coherence/export_readonly.py > export.json
# Only GetContainer reads through the loopback API plus read-only file reads under the data dir (and app root for bodies stored there).
# Writes NOTHING. Never reads config, keys or tokens. Output: one JSON document on stdout.
import json, os, re, sys, urllib.request
from concurrent.futures import ThreadPoolExecutor

DATA = sys.argv[1]
MAXID = int(sys.argv[2])
APPROOT = os.path.dirname(DATA.rstrip("/"))
HOST = os.environ.get("OZONE_HOST", "http://127.0.0.1:50051")

def get(i):
    req = urllib.request.Request(HOST + "/zsei/query", data=json.dumps({"query": {"GetContainer": {"container_id": i}}, "session_token": ""}).encode(), headers={"content-type": "application/json"})
    try:
        return i, json.loads(urllib.request.urlopen(req, timeout=30).read().decode())
    except Exception:
        return i, None

def body_of(c):
    p = (c["local_state"].get("storage") or {}).get("object_store_path")
    if not p:
        return None, None
    for base in (DATA, APPROOT, os.getcwd()):
        f = os.path.join(base, p)
        if os.path.isfile(f):
            try:
                return json.load(open(f)), f
            except Exception:
                return None, f
    return None, None

def rule_text(v):
    if isinstance(v, str):
        return v
    if isinstance(v, dict):
        return " | ".join(str(v[k]) for k in ("name", "condition", "when_to_apply", "outcome", "action", "description", "text", "rule") if k in v)
    return str(v)

out = {"data": DATA, "maxid": MAXID, "methodologies": [], "blueprints": [], "amt": [], "other_citers": [], "counts": {}}
counts = {}
cite_re = re.compile(r"m(\d+):r(\d+)")
with ThreadPoolExecutor(8) as ex:
    for i, j in ex.map(get, range(1, MAXID + 1)):
        c = ((j or {}).get("result") or {}).get("Container")
        if not c:
            continue
        md = c["local_state"]["metadata"]
        t = md.get("container_type")
        counts[t] = counts.get(t, 0) + 1
        name = md.get("name")
        if t == "Methodology":
            body, f = body_of(c)
            rules = []
            heur = []
            requires = []
            if isinstance(body, dict):
                rules = [rule_text(r) for r in body.get("decision_rules", [])]
                heur = [rule_text(h) for h in body.get("heuristics", [])]
                for r in body.get("decision_rules", []):
                    if isinstance(r, dict):
                        for q in r.get("requires", []) or []:
                            requires.append(q if isinstance(q, (str, int)) else json.dumps(q))
            out["methodologies"].append({"id": i, "name": name, "updated_at": md.get("updated_at"), "version": (c["local_state"].get("context") or {}).get("version"),
                "body_found": body is not None, "body_path": f, "rules": rules, "heuristics": heur, "requires": requires,
                "principles": [rule_text(p) for p in (body or {}).get("principles", [])] if isinstance(body, dict) else [],
                "keywords": (c["local_state"].get("context") or {}).get("keywords"), "parent": c["global_state"].get("parent_id")})
        elif t == "Blueprint":
            body, f = body_of(c)
            txt = json.dumps(c["local_state"]) + (json.dumps(body) if body else "")
            ls = c["local_state"]
            mids = set(re.findall(r'"methodolog(?:ies|y_ids)"\s*:\s*\[([0-9, ]*)\]', txt))
            ids = sorted({int(x) for m in mids for x in re.findall(r"\d+", m)})
            out["blueprints"].append({"id": i, "name": name, "methodology_ids": ids, "rule_cites": sorted({"m%s:r%s" % x for x in cite_re.findall(txt)}), "body_found": body is not None})
        elif t == "Derived" and name and "AMT" in name:
            txt = json.dumps(c["local_state"])
            out["amt"].append({"id": i, "name": name, "methodology_ids": sorted({int(x) for m in re.findall(r'"methodolog(?:ies|y_ids)"\s*:\s*\[([0-9, ]*)\]', txt) for x in re.findall(r"\d+", m)})})
out["counts"] = counts
print(json.dumps(out))
