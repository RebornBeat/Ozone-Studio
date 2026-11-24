"""Shared helper (written 2026-11-24; EDITED, not run): call an Ozone MCP tool THROUGH the host (`/mcp/call`) — the host's jurisdiction review is answered by the agent; scripts never hold the internal token."""
import json, urllib.request
def call(tool, inp, host="http://127.0.0.1:50051", timeout=3600):
    body = json.dumps({"tool": tool, "input": inp, "agent": "claude-code"}).encode()
    r = json.load(urllib.request.urlopen(urllib.request.Request(host + "/mcp/call", data=body, headers={"content-type": "application/json"}), timeout=timeout))
    o = r.get("output", {}); o = o.get("output", o) if isinstance(o, dict) else o
    if isinstance(o, dict) and o.get("success") is False: raise RuntimeError(o.get("error") or "tool failed")
    return o
