#!/usr/bin/env python3
"""Reads a saved `ozone_agent_requests` result file (the MCP tool returns ~3 MB because stale loop requests never expire, so Claude Code saves it to a file) and prints only the recent
requests: `pending_agent_requests.py <file> <max_age_seconds> [<request_id>]`. With an id it prints that request's whole instruction. Harness helper for the walk-test campaign
(docs/TEST_BACKLOG_2026-11-19.md §0); it only reads the file, it never calls the host."""
import json, re, sys, time
f, age = sys.argv[1], int(sys.argv[2]); show = sys.argv[3] if len(sys.argv) > 3 else None
j = json.load(open(f)); now = time.time()
for r in sorted(j["requests"], key=lambda r: r["at"]):
    if now - r["at"] < age:
        ins = r["input"]["instruction"]
        if show == r["id"]: print(ins); continue
        m = re.search(r"ACTION: (.{0,140})", ins)
        print(r["id"], "|", re.sub(r"\s+", " ", (m.group(1) if m else ins[:170])))
