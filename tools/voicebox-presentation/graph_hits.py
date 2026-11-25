#!/usr/bin/env python3
"""H18 (written 2026-11-25, EDITED — not run): USAGE HITS for graph entities used by training/testing (a Profile, a ContextCell file, a Table, a Lexeme). `hit(container_id, keywords, context)` posts through the graph-mcp tool `graph_hit` → host `/graph/hit` → the keyword program's hit log, so the system learns which entities matter (hits feed ML). Library + CLI:
graph_hits.py <container_id> <keyword,keyword,…> <context>"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
def hit(container_id, keywords, context=""):
    from host_call import call
    return call("graph_hit", {"container_id": int(container_id), "keywords": list(keywords), "context": context})
if __name__ == "__main__":
    if len(sys.argv) >= 4: print(hit(sys.argv[1], sys.argv[2].split(","), sys.argv[3]))
    else: print(__doc__)
