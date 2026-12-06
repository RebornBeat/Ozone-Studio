#!/usr/bin/env python3
"""Send one note to the shared-context MCP server over stdio (initialize -> initialized -> tools/call note_add).

usage: note_add.py <kind> <title> <body-file> [file ...]
Read-only toward the repository apart from what the server itself records under .ozone-context/.
"""
import json
import subprocess
import sys

kind, title, body_file, *files = sys.argv[1:]
body = open(body_file, encoding="utf-8").read().strip()
p = subprocess.Popen(["node", "tools/ozone-shared-context/server.js"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)


def send(obj):
    p.stdin.write(json.dumps(obj) + "\n")
    p.stdin.flush()


def recv(want_id):
    while True:
        line = p.stdout.readline()
        if not line:
            sys.exit("the server closed before answering")
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        if msg.get("id") == want_id:
            return msg


send({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "zcode-stdio", "version": "1"}}})
init = recv(1)
send({"jsonrpc": "2.0", "method": "notifications/initialized"})
send({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "note_add", "arguments": {"agent": "zcode", "kind": kind, "title": title, "body": body, "files": files, "scope": "workspace"}}})
res = recv(2)
p.stdin.close()
try:
    p.wait(timeout=5)
except subprocess.TimeoutExpired:
    p.kill()   # the server keeps serving after stdin closes; the answer has been read
print("server:", json.dumps(init.get("result", {}).get("serverInfo", {}))[:120])
print("note_add:", json.dumps(res.get("result", res.get("error")))[:600])
