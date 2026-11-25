"""J8 (written 2026-11-25, EDITED — not run): a CORPUS HUB graph. A corpus recorded as N speaker shards has no container that stands for the corpus itself, so span-out from one shard could not reach its siblings. Input JSON {"corpus": name, "kind": "audio|eeg|…", "shards": [container ids], "license"?, "source"?, "derived": {"aligned": [ids], "cells": [ids], "profiles": [ids]}?}.
Nodes: Corpus (name, counts) > ShardRef (container_id, role) per shard/derived container. Edges: Contains (Corpus → ShardRef). The container-level links (shard —PartOf→ hub, hub —Contains→ shard, derived —DerivedFrom→ source …) are written by link_lineage.py through graph_link. Modality `corpus_index` (ext .json)."""
import json
from graph_extract import G
def extract(path):
    d = json.load(open(path)); g = G()
    corp = g.node("Corpus", d["corpus"], f"corpus {d['corpus']}: {len(d.get('shards', []))} shards", kind=d.get("kind"), license=d.get("license"), source=d.get("source"), shards=len(d.get("shards", [])))
    for cid in d.get("shards", []): n = g.node("ShardRef", str(cid), f"corpus shard container {cid}", container_id=cid, role="corpus"); g.edge(corp, n, "Contains")
    for role, ids in (d.get("derived") or {}).items():
        for cid in ids: n = g.node("ShardRef", str(cid), f"{role} container {cid}", container_id=cid, role=role); g.edge(corp, n, "Contains")
    return g.out([f"Corpus hub {d['corpus']}: {len(d.get('shards', []))} shards."], domain="corpus index", entry_points=[d["corpus"]])
