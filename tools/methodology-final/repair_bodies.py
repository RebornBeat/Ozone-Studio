#!/usr/bin/env python3
"""Repair methodology containers whose body FILE belongs to a different methodology (same-second body-file collision, found 2026-11-15).
Rebuilds each affected container's body from the FINAL DRAFTS (create payload + the update drafts applied to it, in ledger order), writes it to
a NEW unique file under zsei_data/methodologies_created/ (create_new — nothing is overwritten) and points the container's storage.object_store_path
at it through the store's UpdateContainer (a versioned write). The previous path is recorded in the repair ledger so each repair is reversible.
Usage: repair_bodies.py [--apply]   (dry run by default; needs the host up, uses the internal token)"""
import json, glob, os, sys, time, urllib.request
APPLY = "--apply" in sys.argv
ROOT = "/home/rebornbeat/Projects/Ozone-Studio"
DATA = ROOT + "/zsei_data/"
TOK = open(DATA + ".internal_token").read().strip()
LEDGER_OUT = ROOT + "/docs/evidence/methodology-final/repair_bodies_ledger.json"
def post(path, body):
    r = urllib.request.Request("http://127.0.0.1:50051" + path, data=json.dumps(body).encode(), headers={"x-oz-internal": TOK, "Content-Type": "application/json"})
    return json.load(urllib.request.urlopen(r, timeout=30))
def get_container(i):
    return post("/zsei/query", {"query": {"GetContainer": {"container_id": i}}, "session_token": ""})["result"]["Container"]
drafts = {}
for f in sorted(glob.glob(ROOT + "/docs/evidence/methodology-final/drafts/[0-9]*.json")):
    j = json.load(open(f)); drafts[j["slug"]] = j
applied = json.load(open(ROOT + "/docs/evidence/methodology-final/applied-local-2026-11-15.json"))
def canon_p(p): return {"statement": p.get("name"), "rationale": p.get("description"), "applicability": []}
def canon_h(h): return {"name": h.get("condition"), "when_to_apply": h.get("condition"), "description": h.get("action"), "examples": []}
def canon_r(d): return {"condition": d.get("condition"), "action": d.get("outcome"), "priority": 5, "exceptions": [],
                        "requires": [{"kind": r.get("kind"), "name": r.get("name"), "purpose": r.get("purpose"), "optional": r.get("optional", False)} for r in (d.get("requires") or []) if str(r.get("name", "")).strip()]}
def listify(v): return json.loads(v) if isinstance(v, str) else (v or [])
def body_for(name):
    c = next((d for d in drafts.values() if d["kind"] == "create" and d["payload"]["name"] == name), None)
    if not c: return None, []
    p = c["payload"]
    body = {"name": name, "description": p.get("description"), "category_id": p.get("category_id", 0),
            "principles": [canon_p(x) for x in listify(p.get("principles"))], "heuristics": [canon_h(x) for x in listify(p.get("heuristics"))],
            "decision_rules": [canon_r(x) for x in listify(p.get("decision_rules"))]}
    ups = sorted([(applied[s]["at"], s) for s, d in drafts.items() if d["kind"] == "update" and d.get("target_name") == name and s in applied])
    used = []
    for _, s in ups:
        u = drafts[s]["payload"]
        body["principles"] += [canon_p(x) for x in listify(u.get("add_principles"))]
        body["heuristics"] += [canon_h(x) for x in listify(u.get("add_heuristics"))]
        body["decision_rules"] += [canon_r(x) for x in listify(u.get("add_decision_rules"))]
        used.append(s)
    return body, used
root = get_container(2); out = []
for i in root["global_state"]["child_ids"]:
    if i < 40000: continue
    c = get_container(i); ls = c["local_state"]; name = ls["metadata"]["name"]; p = ls["storage"].get("object_store_path")
    cur = None
    try: cur = json.load(open(DATA + p)).get("name")
    except Exception: cur = "UNREADABLE"
    if cur == name: continue
    body, used = body_for(name)
    row = {"container_id": i, "name": name, "previous_path": p, "previous_body_name": cur, "rebuilt_from": [s for s, d in drafts.items() if d["kind"] == "create" and d["payload"]["name"] == name] + used,
           "rules": len(body["decision_rules"]) if body else None}
    if not body:
        row["status"] = "NO DRAFT (not repaired)"; out.append(row); print("SKIP", i, name); continue
    print(("REPAIR " if APPLY else "WOULD REPAIR ") + str(i), name[:50], "| was:", cur and cur[:34], "| rules", row["rules"], "| from", row["rebuilt_from"])
    if APPLY:
        newp = None
        for k in range(1000):
            fn = f"methodology_repair_{i}_{int(time.time()*1000)}_{k}.json"; fp = DATA + "methodologies_created/" + fn
            try:
                with open(fp, "x") as f: f.write(json.dumps(body, indent=2)); newp = "methodologies_created/" + fn; break
            except FileExistsError: continue
        st = c["local_state"]["storage"]
        post("/zsei/query", {"query": {"UpdateContainer": {"container_id": i, "updates": {"storage": {
            "db_shard_id": st.get("db_shard_id"), "vector_index_ref": st.get("vector_index_ref"), "object_store_path": newp, "compression_type": st.get("compression_type", "None")}}}}, "session_token": ""})
        row["new_path"] = newp; row["status"] = "repaired"
    out.append(row)
if APPLY: json.dump(out, open(LEDGER_OUT, "w"), indent=1)
print("affected:", len(out))
