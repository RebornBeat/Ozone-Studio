"""I9 (written 2026-11-26, EDITED, not run): NODE → IDENTITY lookup. Each identity hub builder (build_identity_hub.py, build_name_hub.py) calls `update_index` after recording
its hub, so any source node can find its hub without scanning all hubs.

The source graphs are NOT rewritten (the originals are kept). The hub graph's MemberRef nodes are the truth, and this index is a derived cache, rebuilt by re-running the
builders. It lives at zsei_data/identity_index.json:
  {"<graph>:<node>": {"<domain>": {"hub": <hub container id>, "identity_key": "...", "added_by_review"?: "..."}}}
A node can carry identities in several domains (a ligand node: compound + drug). A domain's entries are replaced as a whole on each run, so stale members never linger.
Lookup: `lookup("<graph>:<node>")`."""
import json, os
IDX = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "identity_index.json")
def _load():
    try: return json.load(open(IDX))
    except Exception: return {}
def update_index(domain, hub, groups):
    idx = _load()
    for ref in list(idx):
        idx[ref].pop(domain, None)
        if not idx[ref]: del idx[ref]
    for g in groups:
        for m in g.get("members", []):
            e = {"hub": hub, "identity_key": g["identity_key"]}
            if m.get("added_by_review"): e["added_by_review"] = m["added_by_review"]
            idx.setdefault(m["id"], {})[domain] = e
    tmp = IDX + ".tmp"; json.dump(idx, open(tmp, "w")); os.replace(tmp, IDX)
    return len(idx)
def lookup(ref): return _load().get(ref, {})
