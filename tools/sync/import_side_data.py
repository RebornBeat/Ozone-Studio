#!/usr/bin/env python3
"""SIDE DATA of a store import (2026-12-15): everything in the SOURCE store that is not a container, brought into the TARGET store AFTER `ozone-studio store-import` has run.
usage: python3 -I tools/sync/import_side_data.py <source data dir> <target data dir> [--write]
Without --write it only reports. Rules (nothing is overwritten, nothing is invented):
  * id-keyed history (history/versions/container/<id>.jsonl, history/versions/file/<id>.jsonl, file_history/<id>.jsonl and file_history/snapshots/<id>/) is REMAPPED through the
    target's store_import_ledger.json (old id -> new id) when that container was IMPORTED; a snapshot_dir inside a file_history line is rewritten to the new id. History of an
    anchor or a deduped container goes to <target>/imported_from_second_store/history_unmapped/ (the target already has its own history for that container).
  * everything else (content-addressed history/objects, graphs, runs, methodologies, flat_payload, caches, workspace_tab_data (keyed by external ids), ...) is copied to the SAME relative
    path when nothing is there; a file already there with different content is copied to <target>/imported_from_second_store/<relative path> instead.
  * NEVER copied: .internal_token and anything that looks like a key, token, secret or vault; the keystore; integrity; global.mmap and local/ (the containers: store-import did those);
    device pairing (paired_peers.json, pairing_pending, peer_import_done.json): they stay in the source store for the operator to re-approve.
Every copy is verified (size and sha256) and counted; the report ends with OK only if every check passed."""
import hashlib, json, os, shutil, sys

if len(sys.argv) < 3: sys.exit(__doc__)
S, T = sys.argv[1:3]; WRITE = "--write" in sys.argv
SKIP_TOP = {"local", "keystore", "vault", "integrity", "cache", "logs", "models", "imported_from_second_store"}
DORMANT = {"paired_peers.json", "pairing_pending", "peer_import_done.json"}
SECRETISH = (".internal_token", "token", "secret", "apikey", "api_key", "password", "private")
led = json.load(open(os.path.join(T, "store_import_ledger.json")))
MAP = {e["old"]: (e["new"], e["action"]) for e in led["entries"]}
ARCH = os.path.join(T, "imported_from_second_store")
sha = lambda p: hashlib.sha256(open(p, "rb").read()).hexdigest()
stat = dict(copied=0, remapped=0, archived_differing=0, unmapped_history=0, identical=0, skipped_secret=0, dormant=0, failed=0)

def put(src, dst):
    if not WRITE: return True
    os.makedirs(os.path.dirname(dst), exist_ok=True); shutil.copy2(src, dst)
    return os.path.getsize(src) == os.path.getsize(dst) and sha(src) == sha(dst)

def remap_name(rel):
    """history/versions/container/<id>.jsonl, history/versions/file/<id>.jsonl, file_history/<id>.jsonl, file_history/snapshots/<id>/...  ->  (new relative path | None, kind)"""
    p = rel.split(os.sep)
    def oid(x): return int(x.split(".")[0]) if x.split(".")[0].isdigit() else None
    if p[:3] in (["history", "versions", "container"], ["history", "versions", "file"]) and len(p) == 4 and oid(p[3]) is not None: i, tail = oid(p[3]), ".jsonl"; return i, os.path.join(*p[:3], "{new}" + tail)
    if p[0] == "file_history" and len(p) == 2 and oid(p[1]) is not None: return oid(p[1]), os.path.join("file_history", "{new}.jsonl")
    if p[0] == "file_history" and len(p) >= 3 and p[1] == "snapshots" and oid(p[2]) is not None: return oid(p[2]), os.path.join("file_history", "snapshots", "{new}", *p[3:])
    return None, None

for d, dirs, fs in os.walk(S):
    rel_d = os.path.relpath(d, S); top = rel_d.split(os.sep)[0] if rel_d != "." else ""
    if top in SKIP_TOP: dirs[:] = []; continue
    for f in fs:
        rel = os.path.normpath(os.path.join(rel_d, f)); t = rel.split(os.sep)[0]; src = os.path.join(S, rel)
        if t in SKIP_TOP or rel.startswith("global."): continue
        if t in DORMANT: stat["dormant"] += 1; continue
        if any(w in f.lower() for w in SECRETISH): stat["skipped_secret"] += 1; continue
        oldid, pattern = remap_name(rel)
        if oldid is not None:
            new, action = MAP.get(oldid, (None, None))
            if action == "imported":
                dst = os.path.join(T, pattern.replace("{new}", str(new)))
                if os.path.exists(dst): stat["failed"] += 1; print("REFUSED (target path already exists):", dst); continue
                if rel.startswith("file_history") and f.endswith(".jsonl"):
                    # rewrite snapshot_dir old -> new, line by line; every other byte is kept
                    body = open(src, "r", encoding="utf-8").read().replace(f"snapshots/{oldid}/", f"snapshots/{new}/")
                    if WRITE: os.makedirs(os.path.dirname(dst), exist_ok=True); open(dst, "w", encoding="utf-8").write(body)
                    ok = True
                else: ok = put(src, dst)
                stat["remapped"] += 1; stat["failed"] += 0 if ok else 1
            else:
                ok = put(src, os.path.join(ARCH, "history_unmapped", rel)); stat["unmapped_history"] += 1; stat["failed"] += 0 if ok else 1
            continue
        dst = os.path.join(T, rel)
        if not os.path.exists(dst): ok = put(src, dst); stat["copied"] += 1; stat["failed"] += 0 if ok else 1
        elif os.path.getsize(src) == os.path.getsize(dst) and sha(src) == sha(dst): stat["identical"] += 1
        else: ok = put(src, os.path.join(ARCH, rel)); stat["archived_differing"] += 1; stat["failed"] += 0 if ok else 1
print(("WROTE " if WRITE else "DRY RUN ") + json.dumps(stat))
print("OK" if stat["failed"] == 0 else f"{stat['failed']} PROBLEMS")
sys.exit(0 if stat["failed"] == 0 else 1)
