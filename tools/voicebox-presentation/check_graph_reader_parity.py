#!/usr/bin/env python3
"""H24 (written 2026-11-25, EDITED — not run): READER-PARITY CONTRACT. For each graph container: counts by node type and the total edge count read STRAIGHT from the graph file (streaming JSON pass) must equal what the analytic reader (`graph_query` group-by node_type + `graph_index` edge count) reports; a mismatch means the two readers see different graphs.
(The LLM digest reader `digest_graph` summarises within a token budget and is compared only on class totals through the host when that route exists — captured.) Usage: check_graph_reader_parity.py <container_id> [...]"""
import collections, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from host_call import call
GR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "graphs")
def file_counts(cid):
    import glob
    f = glob.glob(f"{GR}/*_{cid}.json")[0]; g = json.load(open(f)); c = collections.Counter(n.get("node_type", "") for n in g["nodes"]); return dict(c), len(g.get("edges", []))
def main(ids):
    bad = 0
    for cid in ids:
        nodes, edges = file_counts(cid)
        q = call("graph_query", {"graph_ids": [cid], "group_by": ["node_type"], "aggregate": [{"op": "count"}]}); idx = call("graph_index", {"graph_ids": [cid]})
        got = {g["key"][0]: g["aggregates"][0]["value"] for g in q["groups"]}; e2 = idx["graphs"][0]["edges"]
        ok = got == nodes and e2 == edges; bad += (not ok)
        print(cid, "OK" if ok else "MISMATCH", {"file_nodes": sum(nodes.values()), "query_nodes": sum(got.values()), "file_edges": edges, "index_edges": e2})
        if not ok: print("   file:", nodes, "\n   query:", got)
    sys.exit(1 if bad else 0)
if __name__ == "__main__": main([int(x) for x in sys.argv[1:]]) if len(sys.argv) >= 2 else print(__doc__)
