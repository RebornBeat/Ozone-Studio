"""Helper (X12): {recording_id: {token_index: word}} for the non-SIL phone tokens of aligned speech_corpus containers (the Word —Contains→ Phone edges)."""
import collections, json, os
GR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "zsei_data", "graphs")
def word_tokens(ids):
    out = {}
    for gid in ids:
        g = json.load(open(f"{GR}/structured_{gid}.json")); N = {n["node_id"]: n for n in g["nodes"]}
        wp = {}
        for e in g["edges"]:
            if e["edge_type"] == "Contains" and N[e["from_node"]]["node_type"] == "Word" and N[e["to_node"]]["node_type"] == "Phone": wp[e["to_node"]] = N[e["from_node"]]["name"].strip(".,;:!?\"'()-").lower()
        ph = collections.defaultdict(list)
        for e in g["edges"]:
            if e["edge_type"] == "Contains" and N[e["from_node"]]["node_type"] == "Recording" and N[e["to_node"]]["node_type"] == "Phone": ph[e["from_node"]].append(N[e["to_node"]])
        for rid, pl in ph.items():
            pl.sort(key=lambda n: n["properties"]["index"]); toks = [p for p in pl if p["name"] != "SIL"]
            out[N[rid]["name"]] = {i: wp.get(p["node_id"]) for i, p in enumerate(toks)}
    return out
