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

# (3) 2026-12-31: JURISDICTION AND META HEALTH (docs/MCP_AND_HOST_HEALTH_REPORT_2026-12-30.md section 15f). Read-only: COUNTS and AGES of the host's own data files,
# never their content (no request text, no reasoning, no keys). No pass marks and no fixed thresholds: a reading is a number and an age. An unreadable or
# missing file is REPORTED as such, never counted as zero. The data dir is OZONE_ZSEI_DATA_DIR, else the repo's live one.
import os, time, collections
ddir = os.environ.get("OZONE_ZSEI_DATA_DIR") or os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "target", "release", "zsei_data")
now = time.time()
def age_s(p):
    try: return int(now - os.path.getmtime(p))
    except OSError: return None
def jsonl(p):
    rows, bad = [], 0
    with open(p, errors="ignore") as f:
        for l in f:
            if not l.strip(): continue
            try: rows.append(json.loads(l))
            except Exception: bad += 1
    return rows, bad
jur = {"data_dir_exists": os.path.isdir(ddir)}
try:
    rows, bad = jsonl(os.path.join(ddir, "awaiting_items.jsonl")); latest = {}
    for r in rows: latest[r.get("await_id")] = r  # the latest row per await_id wins
    open_items = [r for r in latest.values() if r.get("status") == "awaiting"]
    jur["awaiting_open"] = {"by_kind": dict(collections.Counter(r.get("kind") for r in open_items)), "unreadable_rows": bad,
                            "oldest_opened_age_s": max([int(now - r["created_at_ms"] / 1000) for r in open_items if r.get("created_at_ms")], default=None),
                            "max_attempts_so_far": max([r.get("attempts", 0) for r in open_items], default=None)}
except FileNotFoundError: jur["awaiting_open"] = {"file": "missing"}
except Exception as e: jur["awaiting_open"] = {"unreadable": repr(e)[:120]}
try:
    p = os.path.join(ddir, "jurisdiction_decisions.jsonl"); rows, bad = jsonl(p)
    by = collections.Counter((r.get("entry_point"), r.get("outcome")) for r in rows)
    outb = [r for r in rows if r.get("entry_point") == "outbound"]
    jur["decision_log"] = {"rows": len(rows), "unreadable_rows": bad, "last_row_age_s": int(now - rows[-1]["at"] / 1000) if rows and rows[-1].get("at") else None,
                           "by_entry_and_outcome": {f"{k[0]} / {k[1]}": v for k, v in by.most_common(16)},
                           "outbound_rows_resting_on_no_personal_data": sum(1 for r in outb if r.get("outcome") == "allowed_no_personal_data"), "outbound_rows": len(outb),
                           # since 2026-12-31 a row says `allowed_shapes_only` when only the four regex shapes ran (the backstop vote did not): the honest label
                           "outbound_rows_shapes_only": sum(1 for r in outb if r.get("outcome") == "allowed_shapes_only"),
                           "full_gate_rows": sum(1 for r in rows if r.get("entry_point") == "orchestrate_full_gate"),
                           "mcp_call_rows": sum(1 for r in rows if r.get("entry_point") in ("mcp-call", "mcp-global"))}
except FileNotFoundError: jur["decision_log"] = {"file": "missing"}
except Exception as e: jur["decision_log"] = {"unreadable": repr(e)[:120]}
try:
    q = json.load(open(os.path.join(ddir, "legal_review_queue.json")))
    reasons = collections.Counter(x for i in q.get("items", []) for x in i.get("reasons", []))
    lrows, _ = jsonl(os.path.join(ddir, "legal_review_log.jsonl")) if os.path.exists(os.path.join(ddir, "legal_review_log.jsonl")) else ([], 0)
    jur["legal_review"] = {"queue_items": len(q.get("items", [])), "by_reason": dict(reasons), "checks_ever_logged": len(lrows), "queue_age_s": age_s(os.path.join(ddir, "legal_review_queue.json"))}
except FileNotFoundError: jur["legal_review"] = {"file": "missing"}
except Exception as e: jur["legal_review"] = {"unreadable": repr(e)[:120]}
try:
    cp = os.path.join(ddir, "decision_review_chunks.jsonl"); crows, cbad = jsonl(cp)
    jur["chunk_verdict_cache"] = {"rows": len(crows), "unreadable_rows": cbad, "last_write_age_s": age_s(cp)}
except FileNotFoundError: jur["chunk_verdict_cache"] = {"file": "missing"}
except Exception as e: jur["chunk_verdict_cache"] = {"unreadable": repr(e)[:120]}
try:
    # what the meta HEARD from the jurisdiction path (meta_loop::surface_held_items_once) and the official-source failures (jurisdiction/sources.rs)
    led = json.load(open(os.path.join(ddir, "legal_attention_ledger.json"))) if os.path.exists(os.path.join(ddir, "legal_attention_ledger.json")) else {}
    frows, fbad = jsonl(os.path.join(ddir, "legal_source_failures.jsonl")) if os.path.exists(os.path.join(ddir, "legal_source_failures.jsonl")) else ([], 0)
    jur["meta_heard"] = {"holds_surfaced_ever": len(led), "holds_surfaced_and_closed": sum(1 for v in led.values() if isinstance(v, dict) and v.get("closed")),
                         "source_failures_logged": len(frows), "source_failures_unreadable_rows": fbad,
                         "sources_registry_scopes": len([f for f in os.listdir(os.path.join(ddir, "jurisdiction", "sources")) if f.endswith(".json")]) if os.path.isdir(os.path.join(ddir, "jurisdiction", "sources")) else 0}
except Exception as e: jur["meta_heard"] = {"unreadable": repr(e)[:120]}
jur["call_spans_last_write_age_s"] = age_s(os.path.join(ddir, "capture", "call_spans.jsonl"))
out["jurisdiction_and_meta"] = jur
print(json.dumps(out, indent=1))
