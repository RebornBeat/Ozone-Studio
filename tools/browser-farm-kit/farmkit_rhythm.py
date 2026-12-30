"""farmkit_rhythm: the RHYTHM GOVERNOR. One place that sees ALL activity of ALL workers and decides, for each command, whether running it NOW fits a human pattern. If not, the command is DEFERRED (not failed) and resumes
by itself when it fits. Generic: no project names; a project supplies a small config (timezone, hours) and the worker runtime calls decide() before every non-exempt command and records start/end events.

What "looks human" means here (every rule is a soft, explainable rule; each can be bypassed only by an URGENT command, with a reason, within a daily cap, and every bypass is recorded):
  active_hours   nobody browses all night: work only inside a daily window (jittered a little each day)
  rest_day       most people skip a day now and then: each profile gets a seeded rest day in most weeks
  sessions       activity comes in SESSIONS (gaps under 12 min join one): a session is capped in length, followed by a rest, and the number per day is capped and varies day to day
  burst          no more than N page loads in a minute
  metronome      commands at suspiciously regular intervals (low variation) are pushed apart
  same_ip        workers that share an exit IP never act at the same moment: one at a time, staggered
HARD rules never bypassed: the quiet hours for WRITE actions (post, reply, follow, ...) and everything the project already enforces (blocks, budgets, challenges).
TIME-CRITICAL: a command may carry `urgent` + `urgent_reason`, or a `deadline_epoch`. With a deadline the governor says whether the pattern lets it finish in time; if not, it bypasses (if the cap allows) or answers
"skip: cannot meet the deadline without breaking the pattern" instead of silently doing either.
Pure functions (decide, plan_day, sessions, merge_events, ...) are unit-tested; the file helpers only append JSON lines. UNRUN (2026-12-25).
"""
import datetime
import hashlib
import json
import math
import os
import random
import statistics
from pathlib import Path

READ = {"observe", "observe_search", "observe_trending", "snapshot_profiles", "export_analytics", "reddit_observe", "youtube_observe", "trends_collect", "tiktok_observe", "browse_session",
        "roblox_observe", "community_snapshot"}
WRITE = {"publish_draft", "reply_draft", "follow_shortlist", "run_flow", "publish_flow"}   # publish_flow: an approved draft through a flow a person taught the farm (any platform)
EXEMPT = {"status", "reload_scripts", "identify_page", "selftest", "site_health", "resume", "abort"}
SETUP = {"setup_account", "session_open", "record_session"}   # a person drives these: never delayed by the governor

DEFAULTS = {
    "timezone": "UTC", "active_start": 8.0, "active_end": 23.0, "active_jitter_h": 0.75,
    "write_quiet_start": 1.0, "write_quiet_end": 6.5,
    "session_gap_s": 720, "max_session_min": 40, "min_rest_min": 15, "min_gap_min": 25, "sessions_per_day": 5,
    "max_loads_per_min": 8, "metronome_cv_min": 0.22, "metronome_window": 7,
    "rest_day_prob": 6 / 7, "stagger_s": 120, "overrides_per_day": 3, "max_defer_h": 36,
}


def cfg_with(overrides=None):
    c = dict(DEFAULTS)
    c.update({k: v for k, v in (overrides or {}).items() if k in DEFAULTS})
    return c


def cfg_from(project_overrides, plan, system_tz="UTC"):
    """A worker's settings: defaults < the project's rhythm.json < this profile's plan (timezone, ip_group / proxy_id, rhythm{...}). Returns (cfg, ip_group). The worker and the Command Center both call this one function. Pure."""
    over = {"timezone": system_tz}
    over.update(project_overrides or {})
    plan = plan if isinstance(plan, dict) else {}
    if isinstance(plan.get("timezone"), str):
        over["timezone"] = plan["timezone"]
    if isinstance(plan.get("rhythm"), dict):
        over.update(plan["rhythm"])
    group = str(plan.get("ip_group") or (f"proxy:{plan['proxy_id']}" if plan.get("proxy_id") else "home"))
    return cfg_with(over), group


def classify_command(ctype, extra=None):
    """read / write / setup / exempt. `extra` may map command names to a class. Unknown commands are treated as read (the conservative middle)."""
    if extra and ctype in extra:
        return extra[ctype]
    if ctype in EXEMPT:
        return "exempt"
    if ctype in SETUP:
        return "setup"
    if ctype in WRITE:
        return "write"
    return "read"


def _tz(name):
    try:
        from zoneinfo import ZoneInfo
        return ZoneInfo(name)
    except Exception:
        return datetime.timezone.utc


def local_dt(epoch, tzname):
    return datetime.datetime.fromtimestamp(epoch, _tz(tzname))


def _rng(*parts):
    return random.Random(hashlib.sha256("|".join(str(p) for p in parts).encode()).hexdigest())


def active_window(profile, day, cfg):
    """(start_hour, end_hour) for one local day: the configured window shifted a little, differently every day, the same for the same profile+day."""
    r = _rng("window", profile, day)
    j = cfg["active_jitter_h"]
    return cfg["active_start"] + r.uniform(-j, j), cfg["active_end"] + r.uniform(-j, j)


def rest_day(profile, iso_year, iso_week, cfg):
    """The weekday (0=Monday) this profile rests this week, or None (most weeks have one; deterministic per profile+week)."""
    r = _rng("rest", profile, iso_year, iso_week)
    return r.randrange(7) if r.random() < cfg["rest_day_prob"] else None


def sessions_per_day(profile, day, cfg):
    return max(1, round(cfg["sessions_per_day"] * _rng("n", profile, day).uniform(0.7, 1.3)))


def merge_events(lines):
    """Start/end JSON lines -> one dict per command: {id, profile, group, type, klass, t0, t1 (None while running), loads, override}. Pure."""
    by = {}
    for e in lines:
        if not isinstance(e, dict) or "id" not in e:
            continue
        cur = by.setdefault(e["id"], {"id": e["id"], "t1": None, "loads": 0, "override": False})
        if e.get("k") == "start":
            cur.update({k: e[k] for k in ("profile", "group", "type", "klass", "t0") if k in e})
            cur["override"] = bool(e.get("override"))
        elif e.get("k") == "end":
            cur["t1"] = e.get("t1")
            cur["loads"] = int(e.get("loads") or 0)
    return [v for v in by.values() if "t0" in v and "profile" in v]


def sessions(events, gap_s):
    """Group one profile's events into sessions: [(start, end)], a new session when the gap since the previous end exceeds gap_s. A running command counts as ending now-ish (its start). Pure."""
    spans = sorted(((e["t0"], e["t1"] if e.get("t1") else e["t0"]) for e in events if e.get("klass") in ("read", "write")))
    out = []
    for a, b in spans:
        if out and a - out[-1][1] <= gap_s:
            out[-1] = (out[-1][0], max(out[-1][1], b))
        else:
            out.append((a, b))
    return out


def _cv(xs):
    if len(xs) < 2:
        return None
    m = statistics.mean(xs)
    return (statistics.pstdev(xs) / m) if m else None


def _next_window_start(now, tzname, profile, cfg):
    """Epoch of the next active-window start after `now` (today's if still ahead, else tomorrow's), with a little seeded jitter so workers never start on the minute."""
    lt = local_dt(now, tzname)
    for add in (0, 1, 2):
        d = (lt + datetime.timedelta(days=add)).date()
        a0, _ = active_window(profile, d.isoformat(), cfg)
        start = datetime.datetime.combine(d, datetime.time(0), tzinfo=lt.tzinfo) + datetime.timedelta(hours=a0, minutes=_rng("start", profile, d.isoformat()).uniform(0, 40))
        if start.timestamp() > now:
            return start.timestamp()
    return now + 3600


def _tomorrow_start(now, tzname, profile, cfg):
    """Epoch of tomorrow's (local) active-window start."""
    lt = local_dt(now, tzname)
    midnight = datetime.datetime.combine(lt.date() + datetime.timedelta(days=1), datetime.time(0), tzinfo=lt.tzinfo).timestamp()
    return _next_window_start(midnight - 1, tzname, profile, cfg)


def decide(profile, ctype, now, events, cfg, group="home", urgent=False, urgent_reason="", deadline_epoch=None, overrides_today=0, klass=None):
    """The governor's verdict for ONE command now. Returns {"action": allow|defer|skip, "until": epoch|None, "reasons": [...], "override": bool, "bypassed": [...], "class": ...}. Pure."""
    klass = klass or classify_command(ctype)
    base = {"action": "allow", "until": None, "reasons": [], "override": False, "bypassed": [], "class": klass}
    if klass in ("exempt", "setup"):
        return base
    tzname = cfg["timezone"]
    lt = local_dt(now, tzname)
    day = lt.date().isoformat()
    hour = lt.hour + lt.minute / 60.0
    hard, soft = [], []   # (rule, until_epoch, explanation)

    # --- HARD: writes never happen in the dead of night, urgent or not
    if klass == "write" and cfg["write_quiet_start"] <= hour < cfg["write_quiet_end"]:
        until = datetime.datetime.combine(lt.date(), datetime.time(0), tzinfo=lt.tzinfo) + datetime.timedelta(hours=cfg["write_quiet_end"], minutes=_rng("q", profile, day).uniform(5, 40))
        hard.append(("quiet_hours", until.timestamp(), f"write actions pause between {cfg['write_quiet_start']:.0f}:00 and {cfg['write_quiet_end']:.1f}h local"))

    # --- SOFT 1: active hours
    a0, a1 = active_window(profile, day, cfg)
    if not (a0 <= hour < a1):
        soft.append(("active_hours", _next_window_start(now, tzname, profile, cfg) if hour >= a1 or hour < a0 else now, f"outside today's active window ({a0:.1f}-{a1:.1f}h local)"))
    # --- SOFT 2: rest day
    iso = lt.isocalendar()
    if rest_day(profile, iso[0], iso[1], cfg) == lt.weekday():
        soft.append(("rest_day", _tomorrow_start(now, tzname, profile, cfg), "today is this profile's rest day this week"))

    mine = [e for e in events if e.get("profile") == profile and e.get("klass") in ("read", "write")]
    ss = sessions(mine, cfg["session_gap_s"])
    # --- SOFT 3: sessions (length, rest between, count per day)
    if ss:
        s0, s1 = ss[-1]
        in_session = now - s1 <= cfg["session_gap_s"]
        if in_session and now - s0 >= cfg["max_session_min"] * 60:
            soft.append(("session_length", s1 + cfg["min_rest_min"] * 60 * _rng("rest", profile, int(s0)).uniform(1.0, 1.5), f"this session has run {int((now - s0) / 60)} min (limit {cfg['max_session_min']})"))
        elif not in_session and now - s1 < cfg["min_gap_min"] * 60:
            soft.append(("session_gap", s1 + cfg["min_gap_min"] * 60 * _rng("gap", profile, int(s1)).uniform(1.0, 1.4), "too soon after the previous session"))
        if not in_session:
            today = [x for x in ss if local_dt(x[0], tzname).date().isoformat() == day]
            if len(today) >= sessions_per_day(profile, day, cfg):
                soft.append(("sessions_today", _tomorrow_start(now, tzname, profile, cfg), f"{len(today)} sessions already today (limit {sessions_per_day(profile, day, cfg)})"))
    # --- SOFT 4: page-load bursts
    loads = sum(e.get("loads", 0) for e in mine if now - e["t0"] < 60)
    if loads >= cfg["max_loads_per_min"]:
        soft.append(("burst", now + _rng("burst", profile, int(now // 60)).uniform(45, 100), f"{loads} page loads in the last minute"))
    # --- SOFT 5: metronome (too regular)
    starts = sorted(e["t0"] for e in mine)[-cfg["metronome_window"]:]
    gaps = [b - a for a, b in zip(starts, starts[1:])]
    cv = _cv(gaps) if len(gaps) >= cfg["metronome_window"] - 1 else None
    if cv is not None and cv < cfg["metronome_cv_min"]:
        soft.append(("metronome", now + _rng("metro", profile, int(now // 60)).uniform(70, 260), f"recent commands are too regular (variation {cv:.2f}, minimum {cfg['metronome_cv_min']})"))
    # --- SOFT 6: workers sharing this exit IP act one at a time
    for e in events:
        if e.get("group") == group and e.get("profile") != profile and e.get("klass") in ("read", "write"):
            if e.get("t1") is None and now - e["t0"] < 3600:
                soft.append(("same_ip", now + _rng("ip", profile, int(now // 30)).uniform(60, 180), f"{e['profile']} is acting on the same exit IP right now"))
                break
            if e.get("t1") and now - e["t1"] < cfg["stagger_s"]:
                soft.append(("same_ip", e["t1"] + cfg["stagger_s"] * _rng("ipS", profile, int(e["t1"])).uniform(1.0, 1.8), f"{e['profile']} just finished on the same exit IP"))
                break

    if not hard and not soft:
        return base
    reasons = [f"{r}: {why}" for r, _, why in hard + soft]
    until = max(u for _, u, _ in hard + soft)   # every rule must be satisfied: wait for the latest

    if hard:   # never bypassed
        return {**base, "action": "defer", "until": until, "reasons": reasons, "class": klass}

    # soft only: an urgent command may bypass (reason + cap), a deadline decides defer / bypass / skip
    wants_bypass = False
    if urgent and not str(urgent_reason or "").strip():
        reasons.append("urgent was ignored: an urgent_reason is required")
    elif urgent:
        wants_bypass = True
    late = deadline_epoch is not None and until > deadline_epoch
    if late:
        wants_bypass = True
    if wants_bypass and overrides_today < cfg["overrides_per_day"]:
        return {**base, "action": "allow", "override": True, "bypassed": [r for r, _, _ in soft], "reasons": reasons, "class": klass}
    if late:
        return {**base, "action": "skip", "until": until, "reasons": reasons + ["the pattern allows this only after the deadline, and today's override cap is used up"], "class": klass}
    if wants_bypass:
        reasons.append(f"override cap reached ({cfg['overrides_per_day']} a day): deferring")
    return {**base, "action": "defer", "until": until, "reasons": reasons, "class": klass}


def describe(profile, now, events, cfg, group="home"):
    """What the Command Center shows for one worker: last activity, today's sessions and overrides, and whether a read could start now (and if not, when and why). Pure."""
    tz = cfg["timezone"]
    day = local_dt(now, tz).date().isoformat()
    mine = [e for e in events if e.get("profile") == profile and e.get("klass") in ("read", "write")]
    ss = sessions(mine, cfg["session_gap_s"])
    today = [s for s in ss if local_dt(s[0], tz).date().isoformat() == day]
    d = decide(profile, "observe", now, events, cfg, group=group, overrides_today=0)
    last = max((e["t1"] or e["t0"] for e in mine), default=None)
    iso_cal = local_dt(now, tz).isocalendar()
    return {"profile": profile, "group": group, "timezone": tz, "local_now": local_dt(now, tz).strftime("%Y-%m-%d %H:%M"), "last_activity": iso(last) if last else None,
            "sessions_today": len(today), "sessions_limit_today": sessions_per_day(profile, day, cfg), "overrides_today": overrides_today(events, profile, now, tz),
            "override_cap": cfg["overrides_per_day"], "rest_day_today": rest_day(profile, iso_cal[0], iso_cal[1], cfg) == local_dt(now, tz).weekday(),
            "a_read_may_start": d["action"] == "allow", "next_read_at": None if d["action"] == "allow" else iso(d["until"]), "why_not": d["reasons"]}


def plan_day(profile, day, cfg):
    """A suggested day: session start times (local HH:MM) and lengths, inside the active window, spaced by at least the minimum gap, different every day, the same for the same profile+day. Empty on a rest day."""
    d = datetime.date.fromisoformat(day)
    iso = d.isocalendar()
    if rest_day(profile, iso[0], iso[1], cfg) == d.weekday():
        return {"day": day, "rest_day": True, "sessions": []}
    a0, a1 = active_window(profile, day, cfg)
    n = sessions_per_day(profile, day, cfg)
    r = _rng("plan", profile, day)
    span = a1 - a0
    gap_h = (cfg["min_gap_min"] + cfg["max_session_min"] / 2) / 60.0
    starts, tries = [], 0
    while len(starts) < n and tries < 200:
        tries += 1
        s = a0 + r.uniform(0, max(0.1, span - 0.5))
        if all(abs(s - x) >= gap_h for x in starts):
            starts.append(s)
    out = []
    for s in sorted(starts):
        out.append({"start": f"{int(s):02d}:{int((s % 1) * 60):02d}", "minutes": int(r.uniform(6, cfg["max_session_min"] * 0.8))})
    return {"day": day, "rest_day": False, "window": [round(a0, 2), round(a1, 2)], "sessions": out}


# ---------------------------------------------------------------------------------------------- activity file (append-only JSON lines)

def append_event(path, ev):
    p = Path(path)
    p.parent.mkdir(parents=True, exist_ok=True)
    with p.open("a", encoding="utf-8") as f:
        f.write(json.dumps(ev) + "\n")
    try:
        os.chmod(p, 0o600)
    except Exception:
        pass


def load_events(path, since_epoch):
    out = []
    try:
        with open(path, encoding="utf-8") as f:
            for line in f:
                try:
                    e = json.loads(line)
                except Exception:
                    continue
                if e.get("t0", e.get("t1", 0)) >= since_epoch or e.get("k") == "end":
                    out.append(e)
    except FileNotFoundError:
        pass
    return merge_events(out)


def prune(path, keep_s=7 * 86400, now=None, max_bytes=2_000_000):
    """Drop lines older than keep_s once the file is large; keeps the file small. Returns lines kept."""
    p = Path(path)
    if not p.exists() or p.stat().st_size < max_bytes:
        return None
    cut = (now or datetime.datetime.now().timestamp()) - keep_s
    keep = []
    for line in p.read_text(encoding="utf-8").splitlines():
        try:
            e = json.loads(line)
        except Exception:
            continue
        if e.get("t0", e.get("t1", cut)) >= cut:
            keep.append(line)
    p.write_text("\n".join(keep) + ("\n" if keep else ""), encoding="utf-8")
    return len(keep)


def overrides_today(events, profile, now, tzname):
    day = local_dt(now, tzname).date().isoformat()
    return sum(1 for e in events if e.get("profile") == profile and e.get("override") and local_dt(e["t0"], tzname).date().isoformat() == day)


def iso(epoch):
    return datetime.datetime.fromtimestamp(epoch, datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
