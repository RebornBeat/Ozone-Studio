#!/usr/bin/env python3
"""Y14 (written 2026-11-25): read-only HEALTH PROBES. (1) USB: count kernel `xHC error in resume` / `Disabling` / `device not accepting address` / `unable to enumerate` lines since this boot, and list the xHCI controllers with their connected devices (lsusb) so "device present but not detected" can be compared with "not present";
(2) tool servers: is each port accepting TCP (ears 3283, graph 3289, android 3277, re 3260, browser 3280, cerebrix etc.) — i.e. did they autostart after the host restarted. Every unreadable source is REPORTED as unreadable (no silent zero). Output JSON to stdout. Usage: health_probe.py"""
import json, re, socket, subprocess
def run(c):
    try: p = subprocess.run(c, capture_output=True, text=True, timeout=20); return p.returncode, p.stdout, p.stderr
    except Exception as e: return -1, "", repr(e)
out = {}
for name, cmd in (("dmesg", ["dmesg"]), ("journal_kernel", ["journalctl", "-k", "-b", "--no-pager"])):
    rc, so, se = run(cmd)
    if rc == 0 and so.strip():
        pats = {"xhc_error_in_resume": r"xHC error in resume", "port_disabled": r"Disabling", "not_accepting_address": r"not accepting address", "unable_to_enumerate": r"unable to enumerate", "usb_disconnect": r"USB disconnect"}
        out["usb_kernel_log"] = {"source": name, **{k: len(re.findall(v, so)) for k, v in pats.items()}}; break
    out.setdefault("usb_kernel_log_unreadable", []).append({"source": name, "rc": rc, "why": (se or "empty")[:160]})
rc, so, se = run(["lsusb"]); out["lsusb"] = so.strip().splitlines() if rc == 0 else {"unreadable": (se or "")[:160]}
ports = {"re": 3260, "android": 3277, "browser": 3280, "farm": 3281, "document": 3282, "ears": 3283, "graph": 3289, "host": 50051}
res = {}
for n, p in ports.items():
    s = socket.socket(); s.settimeout(1.0)
    try: s.connect(("127.0.0.1", p)); res[n] = {"port": p, "up": True}
    except Exception as e: res[n] = {"port": p, "up": False, "why": type(e).__name__}
    finally: s.close()
out["tool_servers"] = res
print(json.dumps(out, indent=1))
