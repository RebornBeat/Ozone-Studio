#!/usr/bin/env python3
"""Add to a target store every methodology the source store has and the target lacks, BY NAME; a same-named one with a different body is
added beside it as "<name> (repo store)". Nothing in the target is changed. Bodies go to <target>/methodologies/ and are listed in its
index.json (backed up first); the host registers them at its next start.  usage: python3 -I tools/sync/merge_methodologies.py <source data dir> <target data dir> [--write]"""
import json, os, re, shutil, sys, hashlib

if len(sys.argv) < 3:
    sys.exit(__doc__)
src, tgt = sys.argv[1:3]

def methodologies(data):
    out = {}
    local = os.path.join(data, "local")
    for f in os.listdir(local):
        if not f.endswith(".json"):
            continue
        try:
            c = json.load(open(os.path.join(local, f)))
        except Exception:
            continue
        ls = c.get("local_state") or c
        md = ls.get("metadata") or {}
        if md.get("container_type") != "Methodology" or not md.get("name"):
            continue
        rel = (ls.get("storage") or {}).get("object_store_path")
        path = None
        for base in (data, "."):
            p = rel if rel and rel.startswith("/") else os.path.join(base, rel or "")
            if rel and os.path.isfile(p):
                path = p
                break
        out[md["name"]] = (ls, path)
    return out

a, b = methodologies(src), methodologies(tgt)
index_path = os.path.join(tgt, "methodologies", "index.json")
index = json.load(open(index_path))
entries = index["methodologies"]
listed = {e["name"] for e in entries}
next_id = max((e["methodology_id"] for e in entries), default=0) + 1
todo, no_body = [], []
for name, (ls, path) in sorted(a.items()):
    new_name = name
    if name in b:
        other = b[name][1]
        if not path or not other or hashlib.sha1(open(path, "rb").read()).digest() == hashlib.sha1(open(other, "rb").read()).digest():
            continue
        new_name = f"{name} (repo store)"
    if new_name in listed:
        continue
    if not path:
        no_body.append(name)
        continue
    todo.append((new_name, ls, path))
print(f"source {len(a)} | target {len(b)} | to add {len(todo)} | without a body file {len(no_body)}")
if "--write" not in sys.argv:
    sys.exit(0)
shutil.copy2(index_path, index_path + ".before-merge")
for name, ls, path in todo:
    body = json.load(open(path))
    body = body if isinstance(body, dict) else {"content": body}
    body["name"] = name
    ctx = ls.get("context") or {}
    categories = list(dict.fromkeys((ctx.get("keywords") or []) + (ctx.get("topics") or [])))
    # an id whose container the target already uses would be skipped at registration
    while os.path.exists(os.path.join(tgt, "local", f"{30000 + next_id}.json")):
        next_id += 1
    file = "merged_" + re.sub(r"[^a-z0-9]+", "_", name.lower()).strip("_")[:80] + f"_{next_id}.json"
    with open(os.path.join(tgt, "methodologies", file), "w") as f:
        json.dump(body, f, indent=2)
    entries.append({"methodology_id": next_id, "name": name, "categories": categories, "file": file})
    next_id += 1
with open(index_path + ".tmp", "w") as f:
    json.dump(index, f, indent=2)
os.replace(index_path + ".tmp", index_path)
print(f"written: index now {len(entries)} entries (backup {index_path}.before-merge)")
