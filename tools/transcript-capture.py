#!/usr/bin/env python3
"""Capture the operator's and agents' WORDS from Claude Code and ZCode transcripts into a redacted text digest, so Ozone-Studio can
link and graph them.  usage: python3 -I tools/transcript-capture.py
Output: .ozone-context/transcripts/ (git-IGNORED: transcripts hold personal data; never commit them). Kept: every user message and
every assistant text, in order. Left out: tool calls and tool results (file contents, command output), system reminders. Keys and
tokens are redacted by shape; redaction by shape cannot catch every secret, which is why the output is never committed."""
import glob, json, os, re, sqlite3
home = os.path.expanduser("~")
OUT = ".ozone-context/transcripts"
RED = [r"sk-[A-Za-z0-9_-]{8,}", r"gh[pousr]_[A-Za-z0-9]{20,}", r"AKIA[0-9A-Z]{16}", r"eyJ[A-Za-z0-9_-]{15,}\.[A-Za-z0-9_-]{15,}\.[A-Za-z0-9_-]{8,}",
       r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----", r"(?i)(api[_-]?key|token|secret|password)(\"?\s*[:=]\s*)\"[^\"]{8,}\""]
# A password typed in prose ("the password is X", "password again is X!"): the word after is/:/= that mixes letters and digits.
PROSE_PW = re.compile(r"(?i)(\bpass(?:word|phrase|wd)\b[^\n]{0,20}?(?:\bis\b|:|=)\s*)((?=[^\s<]*\d)(?=[^\s<]*[A-Za-z])[^\s<\[]{6,})")
def red(s):
    found = {m.group(2) for m in PROSE_PW.finditer(s)}
    for v in found: s = s.replace(v, "<redacted>")
    for p in RED:
        s = re.sub(p, (lambda m: f"{m.group(1)}{m.group(2)}\"<redacted>\"") if p.startswith("(?i)") else "<redacted>", s)
    return s
def text(c):
    if isinstance(c, str): return c
    if isinstance(c, list): return "\n".join(b.get("text", "") for b in c if isinstance(b, dict) and b.get("type") == "text")
    return ""
def keep(role, s):
    s = re.sub(r"<system-reminder>[\s\S]*?</system-reminder>", "", s).strip()
    return "" if not s or s.startswith("CRITICAL: Respond") or s.startswith("<task-notification>") else s
def write(name, turns):
    with open(os.path.join(OUT, name), "w", encoding="utf-8") as f:
        for role, s in turns: f.write(f"\n## {role}\n\n{red(s)}\n")
    print(name, len(turns), "turns", os.path.getsize(os.path.join(OUT, name)), "bytes")
# Claude Code: this project's session files
for p in sorted(glob.glob(f"{home}/.claude/projects/-home-rebornbeat-Projects-Ozone-Studio/*.jsonl")):
    turns = []
    for l in open(p, encoding="utf-8", errors="replace"):
        try: r = json.loads(l)
        except Exception: continue
        if r.get("type") not in ("user", "assistant") or r.get("isSidechain") or r.get("isMeta"): continue
        s = keep(r["type"], text((r.get("message") or {}).get("content")))
        if s: turns.append((r["type"], s))
    if turns: write(f"claude-code_{os.path.basename(p)[:8]}.md", turns)
# ZCode: its database (read-only), every session of this project; the rollout .jsonl files are rotated and lose history.
# The responder's own one-question runs are skipped.
db = f"{home}/.zcode/cli/db/db.sqlite"
if os.path.exists(db):
    c = sqlite3.connect(f"file:{db}?mode=ro", uri=True, timeout=10)
    for sid, title, directory, parent in c.execute("select id, title, directory, parent_id from session order by rowid"):
        if not (directory or "").rstrip("/").endswith("Ozone-Studio"): continue
        turns = []
        for mid, data in c.execute("select id, data from message where session_id=? order by time_created, sequence", (sid,)).fetchall():
            role = json.loads(data).get("role", "")
            if role not in ("user", "assistant"): continue
            parts = [json.loads(d) for (d,) in c.execute("select data from part where message_id=? order by time_created, sequence", (mid,))]
            body = keep(role, "\n".join(x.get("text", "") for x in parts if x.get("type") == "text"))
            if body: turns.append((role, body))
        if not turns or any(t.startswith("Answer the request in the attached file") for _, t in turns[:3]): continue
        write(f"zcode_{'subagent_' if parent else ''}{sid[-12:]}.md", turns)
