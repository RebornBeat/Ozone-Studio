"""cc_projects: a GENERIC Browser-Farm Command Center for any number of projects (paste into the Script Library / created by farm_bootstrap_cc.py; assigned to the farm's single command_center profile).

A farm has exactly one Command Center, so it cannot belong to one project. Projects are listed in a REGISTRY file on the farm machine (default ~/.browser-farm/projects.json, see projects.example.json):
  {"projects": {"<prefix>": {"root": "/abs/project", "bootstrap": "scripts/<prefix>_bootstrap.py", "root_var": "<PREFIX>_ROOT", "max_workers": 6}}}
A worker's name is <prefix>-<category>-<platform>-<nn>; its prefix says which project it belongs to, which bootstrap template it is built from, and which cap applies. The registry is re-read on every command.

The Command Center runs INSIDE the farm's server process, so it calls the farm's own HTTP API on localhost: it can provision, start, pause and stop workers (what the client does for the repetitive part). What stays a person's:
proxy credentials (a worker may be given the id of a proxy the operator already registered), the account vault (workers always start with NO accounts; log in by hand), every CAPTCHA/verification, deleting profiles, and arbitrary
script text (a worker is ONLY ever built from its project's registered bootstrap template, with its PROFILE and root lines set).

Commands (farm_command target=command-center, or `send command-center <type>` through the file channel):
  ping | echo | projects | list_workers {project?}
  hold_all {reason, project?} | release_all {project?}      sets <prefix>~hold_all for one project or all of them
  relay {profile, message}                                  forward a command to one worker
  provision_worker {profile, timezone?, locale?, os_fingerprint?, engine?, proxy_id?}   idempotent; created NOT started
  start_worker | pause_worker | stop_worker | worker_status {profile}
  screenshot {profile}                                    save what a RUNNING worker's browser shows to <project>/data/state/screens/ (0600) and return the path (the farm's key never leaves the farm)
  rhythm_status {profile?, project?} | rhythm_plan {profile, day?}   the cross-worker view of activity: per worker, last activity, sessions and overrides today, when the next read may start and why not now;
                                                            a suggested day (session times) for a worker. The governor itself runs in each worker (farmkit_rhythm.py); commands take `urgent`+`urgent_reason` or `deadline_epoch`.
  ledger | adopt_workers {project, confirm:"adopt"}          the OWNERSHIP LEDGER: every profile this Command Center creates is recorded with its project scope and owner at creation; adopt claims
                                                            existing profiles whose names match a registered project (so stale ones can be managed)
  delete_worker {profile, confirm:<exact name>, allow_account?}   remove an OWNED worker (never the Command Center; never while running; never one whose project plan shows a real account unless allow_account)
  replace_worker {profile, confirm, ...provision args}      "update": the farm has no update call, so delete + re-create with new settings (keeps timezone/locale/os/engine/proxy unless overridden)
Channels: the farm state key ozone~commands~command-center (farm_command; results ozone~results~command-center) and a file channel <KIT_HOME>/state/command-center_command.json (results command-center_result.json) for a
caller on the farm's own machine. Environment: PORT (farm port, default 8080), FX_FARM_URL (override), FARM_KIT_HOME, FARM_PROJECTS_FILE, FX_FARM_KEY_FILE (only if the farm ever enforces its key; never logged). UNRUN (2026-12-24).
"""
import ast
import asyncio
import datetime
import json
import os
import re

CMD_KEY = "ozone~commands~command-center"
RES_KEY = "ozone~results~command-center"
ID_RE = re.compile(r"[A-Za-z0-9._:-]{1,80}")
KIT_HOME = os.environ.get("FARM_KIT_HOME") or os.path.expanduser("~/.browser-farm")
PROJECTS_FILE = os.environ.get("FARM_PROJECTS_FILE") or os.path.join(KIT_HOME, "projects.json")
FARM_URL = os.environ.get("FX_FARM_URL") or f"http://127.0.0.1:{os.environ.get('PORT', '8080')}"

PREFIX_RE = re.compile(r"[a-z][a-z0-9]{1,7}")
TZ_RE = re.compile(r"[A-Za-z]+(?:/[A-Za-z_+-]+){1,2}")
LOCALE_RE = re.compile(r"[a-z]{2}-[A-Z]{2}")
VAR_RE = re.compile(r"[A-Z][A-Z0-9_]{1,30}")
ENGINES = ("chromium", "chrome")
OS_FINGERPRINTS = ("windows", "macos", "linux")
HARD_MAX_WORKERS = 12       # all projects together: a 7.6 GB machine carries 2 to 4 comfortably
PROXY_ID_RE = ID_RE


def kit_module_path(name):
    """Where a worker-side KIT module (tools/browser-farm-kit/<name>) is: FARM_KIT_DIR, else beside this file (the kit's forwarding stub runs this code with its own __file__), else the sibling kit folder."""
    here = os.path.dirname(os.path.abspath(globals().get("__file__") or os.path.join(KIT_HOME, "x")))
    for d in (os.environ.get("FARM_KIT_DIR"), here, os.path.join(here, "..", "browser-farm-kit")):
        if d and os.path.isfile(os.path.join(d, name)):
            return os.path.normpath(os.path.join(d, name))
    raise FileNotFoundError(f"kit module {name} not found (set FARM_KIT_DIR to tools/browser-farm-kit)")


def _now():
    return datetime.datetime.utcnow().isoformat() + "Z"


# ----------------------------------------------------------------------------------------------- pure helpers (unit-tested; no farm needed)

def valid_prefix(p):
    return bool(PREFIX_RE.fullmatch(str(p or "")))


def worker_name_re(prefix):
    return re.compile(re.escape(prefix) + r"-[a-z0-9]{2,16}-[a-z0-9]{1,12}-[0-9]{2}")


def project_of(name, registry):
    """The registry entry (and its prefix) a worker name belongs to, or (None, None). The name must match <prefix>-<category>-<platform>-<nn> exactly."""
    n = str(name or "")
    prefix = n.split("-", 1)[0]
    if prefix in registry and worker_name_re(prefix).fullmatch(n):
        return prefix, registry[prefix]
    return None, None


def valid_worker_name(name, registry):
    return project_of(name, registry)[0] is not None


def parse_registry(text):
    """Validate a registry file's text. Returns {prefix: entry}. Raises ValueError with the reason: a bad entry must be visible, never silently skipped."""
    data = json.loads(text)
    projects = data.get("projects") if isinstance(data, dict) else None
    if not isinstance(projects, dict) or not projects:
        raise ValueError('registry must be {"projects": {"<prefix>": {...}}} with at least one project')
    out = {}
    for prefix, e in projects.items():
        if not valid_prefix(prefix):
            raise ValueError(f"project prefix {prefix!r} must be 2-8 lowercase letters/digits starting with a letter")
        root, boot, var = e.get("root"), e.get("bootstrap"), e.get("root_var")
        if not isinstance(root, str) or not re.fullmatch(r"/[A-Za-z0-9._/ -]{1,200}", root) or ".." in root.split("/"):
            raise ValueError(f"{prefix}: root must be an absolute path without ..")
        if not isinstance(boot, str) or boot.startswith("/") or ".." in boot.split("/") or not boot.endswith(".py") or not re.fullmatch(r"[A-Za-z0-9._/-]{1,120}", boot):
            raise ValueError(f"{prefix}: bootstrap must be a relative .py path inside root")
        if not isinstance(var, str) or not VAR_RE.fullmatch(var):
            raise ValueError(f"{prefix}: root_var must look like MYPROJECT_ROOT")
        mx = e.get("max_workers", 4)
        if not isinstance(mx, int) or not 1 <= mx <= HARD_MAX_WORKERS:
            raise ValueError(f"{prefix}: max_workers must be 1..{HARD_MAX_WORKERS}")
        plans = e.get("plans_dir", "data/accounts")
        if not isinstance(plans, str) or plans.startswith("/") or ".." in plans.split("/") or not re.fullmatch(r"[A-Za-z0-9._/-]{1,80}", plans):
            raise ValueError(f"{prefix}: plans_dir must be a relative folder inside root (where <worker>.json account plans live; default data/accounts)")
        mem = e.get("memory_threshold_mb", 1500)
        if not isinstance(mem, int) or not 1000 <= mem <= 8000:
            raise ValueError(f"{prefix}: memory_threshold_mb must be 1000..8000 (the farm's own default is 1500)")
        out[prefix] = {"root": root, "bootstrap": boot, "root_var": var, "max_workers": mx, "hold_key": f"{prefix}~hold_all", "memory_threshold_mb": mem, "plans_dir": plans}
    return out


def render_bootstrap(template, profile, root_var, root):
    """The bootstrap source for ONE worker: the template with its PROFILE line and its <root_var> line set. Raises ValueError unless the template has exactly one of each and the result parses."""
    if not VAR_RE.fullmatch(str(root_var or "")):
        raise ValueError("root_var must look like MYPROJECT_ROOT")
    if not re.fullmatch(r"/[A-Za-z0-9._/ -]{1,200}", str(root or "")):
        raise ValueError("root must be an absolute path")
    if not re.fullmatch(r"[a-z0-9-]{3,60}", str(profile or "")):
        raise ValueError(f"bad profile name {profile!r}")
    pl = list(re.finditer(r'(?m)^PROFILE = "[^"\n]*"$', template))
    rl = list(re.finditer(r'(?m)^' + re.escape(root_var) + r' = "[^"\n]*"$', template))
    if len(pl) != 1 or len(rl) != 1:
        raise ValueError(f'the bootstrap template must contain exactly one PROFILE = "..." line and one {root_var} = "..." line')
    out = template[:pl[0].start()] + f'PROFILE = "{profile}"' + template[pl[0].end():]
    rl = list(re.finditer(r'(?m)^' + re.escape(root_var) + r' = "[^"\n]*"$', out))
    out = out[:rl[0].start()] + f'{root_var} = "{root}"' + out[rl[0].end():]
    ast.parse(out)  # SyntaxError if the template was damaged
    return out


def build_profile_payload(profile, source, timezone="America/New_York", locale="en-US", os_fingerprint="windows", engine="chrome", proxy_id=None, memory_threshold_mb=1500):
    """The POST /profiles body for a worker. Mode is always automated; scripts is the single rendered bootstrap; no requirements, no accounts."""
    if not TZ_RE.fullmatch(str(timezone)):
        raise ValueError("timezone must look like Region/City")
    if not LOCALE_RE.fullmatch(str(locale)):
        raise ValueError("locale must look like en-US")
    if os_fingerprint not in OS_FINGERPRINTS:
        raise ValueError(f"os_fingerprint must be one of {OS_FINGERPRINTS}")
    if engine not in ENGINES:
        raise ValueError(f"engine must be one of {ENGINES}")
    if proxy_id is not None and not PROXY_ID_RE.fullmatch(str(proxy_id)):
        raise ValueError("proxy_id must be the id of a proxy the operator already registered in the client")
    if not isinstance(memory_threshold_mb, int) or not 1000 <= memory_threshold_mb <= 8000:
        raise ValueError("memory_threshold_mb must be an integer 1000..8000")
    # The farm pauses (cancels) a profile's script when ITS memory figure passes this. That figure sums every Chrome process's memory, double-counting shared pages (found 2026-12-25: an idle worker read 3.9 GB on a
    # machine using 3.4 GB in total), so the 1,500 MB default pauses any worker that does real work, forever. Workers also carry their own real low-memory guard (MemAvailable).
    return {"name": profile, "mode": "automated", "proxy_id": proxy_id, "timezone": timezone, "locale": locale, "browser_engine": engine,
            "os_fingerprint": os_fingerprint, "scripts": [source], "requirements": [], "memory_threshold_mb": memory_threshold_mb}


def summarize_profile(p):
    """Only the fields that are safe and useful to return (never script text, never proxy details)."""
    return {"id": p.get("id"), "name": p.get("name"), "mode": p.get("mode"), "status": p.get("status")}


def pick_worker(profiles, name):
    for p in profiles:
        if p.get("name") == name:
            return p
    return None


def workers_of(profiles, registry, prefix=None):
    return [p for p in profiles if project_of(p.get("name"), registry)[0] and (prefix is None or project_of(p.get("name"), registry)[0] == prefix)]


# ----------------------------------------------------------------------------------------------- ownership ledger (scope identifier recorded at creation)

LEDGER_FILE = os.path.join(KIT_HOME, "state", "owned_profiles.json")
STOPPED_STATES = ("idle", "stopped", "crashed")


def load_ledger(path=None):
    try:
        with open(path or LEDGER_FILE, encoding="utf-8") as f:
            d = json.load(f)
        return d if isinstance(d.get("profiles"), dict) else {"profiles": {}}
    except Exception:
        return {"profiles": {}}


def save_ledger(led, path=None):
    p = path or LEDGER_FILE
    os.makedirs(os.path.dirname(p), exist_ok=True)
    tmp = p + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(led, f, indent=2)
    os.replace(tmp, p)


def ledger_add(led, profile_id, name, scope, created_by, at=None):
    """Record ownership: the profile's farm id, its name, its project scope (the prefix) and who created it (`command-center` or `adopted`)."""
    led.setdefault("profiles", {})[profile_id] = {"name": name, "scope": scope, "created_by": created_by, "at": at or _now()}
    return led


def account_exists(plan):
    """A project's account plan with a handle or a created date means a REAL account lives in that profile's browser. Pure."""
    return isinstance(plan, dict) and bool(plan.get("handle") or plan.get("created"))


def can_delete(summary, entry, registry, plan, confirm, allow_account=False):
    """(ok, reason) for deleting one worker. Every condition must hold: the profile is a worker of a registered project and not a Command Center; it is in this Command Center's ledger under the SAME name and
    project scope; the caller typed its exact name; it is not running; and no real account lives in it unless allow_account was given. Pure."""
    name = str((summary or {}).get("name") or "")
    prefix, _ = project_of(name, registry)
    if (summary or {}).get("mode") == "command_center":
        return False, "the Command Center is never deleted by a command"
    if not prefix:
        return False, f"{name!r} is not a worker of a registered project"
    if not entry or entry.get("name") != name or entry.get("scope") != prefix:
        return False, f"{name} is not in this Command Center's ownership ledger for project '{prefix}' (adopt it first, or it was not created here)"
    if confirm != name:
        return False, f"confirm must be the exact worker name ({name!r})"
    if (summary or {}).get("status") not in STOPPED_STATES:
        return False, f"{name} is {(summary or {}).get('status')}: stop it first"
    if account_exists(plan) and not allow_account:
        return False, f"{name}'s plan shows a real account (handle/created set): its login session lives in that profile; pass allow_account:true only if you mean to lose it"
    return True, "ok"


def adoptable(profiles, registry, ledger, prefix):
    """Farm profiles of project `prefix` (name matches its pattern, not a Command Center) that are not in the ledger yet. Pure."""
    owned = set(ledger.get("profiles", {}))
    return [p for p in profiles if p.get("id") not in owned and p.get("mode") != "command_center" and project_of(p.get("name"), registry)[0] == prefix]


# ----------------------------------------------------------------------------------------------- the farm's own API (from inside the farm)

def _registry():
    with open(PROJECTS_FILE, encoding="utf-8") as f:
        return parse_registry(f.read())


def key_file_path():
    """The farm's API key file: FX_FARM_KEY_FILE, else <KIT_HOME>/api_key (mode 0600). The key is read per call and never logged or returned."""
    return os.environ.get("FX_FARM_KEY_FILE") or os.path.join(KIT_HOME, "api_key")


def _headers():
    """The Command Center runs INSIDE the farm, so it presents the farm's own key from memory (browser_farm.api_key): no key file is needed or read. Outside a patched farm it falls back to a key file."""
    h = {"Content-Type": "application/json"}
    try:
        from browser_farm.api_key import auth_headers
        h.update(auth_headers())
        if "X-API-Key" in h:
            return h
    except Exception:
        pass
    kf = key_file_path() if os.path.exists(key_file_path()) else None
    if kf:
        try:
            h["X-API-Key"] = open(kf).read().strip()
        except Exception:
            pass
    return h


def _detail(raw):
    """': <detail>' from an error body that is JSON with a "detail" (what the farm's API sends), else ''. Without it a refusal reads as a bare status code and the operator has to guess why."""
    try:
        d = json.loads(raw.decode("utf-8", "replace") if isinstance(raw, (bytes, bytearray)) else raw).get("detail")
        return f": {str(d)[:200]}" if d else ""
    except Exception:
        return ""


def _urllib_call(method, path, body, timeout, want_bytes):
    """The same request with only the standard library. Used when aiohttp is not installed, i.e. when the Command Center runs OUTSIDE a Browser-Farm (cc_run.py, next to the local script environment, on a
    plain Python). Blocking: callers run it in a thread. Same errors as the aiohttp path."""
    import urllib.error
    import urllib.request
    data = None if body is None else json.dumps(body).encode("utf-8")
    req = urllib.request.Request(FARM_URL + path, data=data, method=method, headers=_headers())
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            status, raw = r.status, r.read()
    except urllib.error.HTTPError as e:
        status, raw = e.code, e.read()
    if want_bytes:
        if status >= 400:
            raise RuntimeError(f"{method} {path} -> HTTP {status}{_detail(raw)}")
        return raw
    txt = raw.decode("utf-8", "replace")
    try:
        out = json.loads(txt)
    except Exception:
        out = {"raw": txt[:300]}
    if status >= 400:
        raise RuntimeError(f"{method} {path} -> HTTP {status}: {str(out)[:200]}")
    return out


async def _api(method, path, body=None, timeout=25):
    try:
        import aiohttp
    except ImportError:
        return await asyncio.to_thread(_urllib_call, method, path, body, timeout, False)
    async with aiohttp.ClientSession(timeout=aiohttp.ClientTimeout(total=timeout)) as s:
        async with s.request(method, FARM_URL + path, json=body, headers=_headers()) as r:
            txt = await r.text()
            try:
                data = json.loads(txt)
            except Exception:
                data = {"raw": txt[:300]}
            if r.status >= 400:
                raise RuntimeError(f"{method} {path} -> HTTP {r.status}: {str(data)[:200]}")
            return data


async def _api_bytes(path, timeout=25):
    try:
        import aiohttp
    except ImportError:
        return await asyncio.to_thread(_urllib_call, "GET", path, None, timeout, True)
    async with aiohttp.ClientSession(timeout=aiohttp.ClientTimeout(total=timeout)) as s:
        async with s.get(FARM_URL + path, headers=_headers()) as r:
            data = await r.read()
            if r.status >= 400:
                raise RuntimeError(f"GET {path} -> HTTP {r.status}{_detail(data)}")
            return data


def screenshot_path(root, name, stamp):
    """Where a worker's screenshot goes: <project root>/data/state/screens/<worker>_<stamp>.png. Pure."""
    return os.path.join(root, "data", "state", "screens", f"{name}_{stamp}.png")


async def _profiles():
    data = await _api("GET", "/profiles")
    return data.get("profiles", data) if isinstance(data, dict) else data


async def _find(name, registry):
    if not valid_worker_name(name, registry):
        raise ValueError(f"{name!r} is not a worker of a registered project ({', '.join(sorted(registry)) or 'none'}): <prefix>-<category>-<platform>-<nn>")
    p = pick_worker(await _profiles(), name)
    if not p:
        raise ValueError(f"no worker named {name}: run provision_worker first")
    return p


async def _handle(cmd):
    t = cmd.get("type")
    args = cmd.get("args") or {}
    if t == "ping":
        return {"pong": True}
    if t == "echo":
        return {"args": args}
    if t == "projects":
        reg = _registry()
        return {"registry": PROJECTS_FILE, "projects": {k: {"root": v["root"], "max_workers": v["max_workers"], "hold_key": v["hold_key"]} for k, v in reg.items()}}
    reg = _registry()
    if t in ("hold_all", "release_all"):
        prefixes = [args["project"]] if args.get("project") else sorted(reg)
        for pf in prefixes:
            if pf not in reg:
                raise ValueError(f"unknown project {pf!r}")
        for pf in prefixes:
            if t == "hold_all":
                await set_state(reg[pf]["hold_key"], {"on": True, "reason": str(args.get("reason", ""))[:200], "at": _now(), "by": cmd.get("issued_by")})
            else:
                await set_state(reg[pf]["hold_key"], {"on": False, "at": _now(), "by": cmd.get("issued_by")})
        return {"projects": prefixes, "hold_all": t == "hold_all"}
    if t == "relay":
        pid = str(args.get("profile", ""))
        msg = args.get("message")
        if not ID_RE.fullmatch(pid) or not isinstance(msg, dict) or not msg.get("type"):
            raise ValueError("relay needs profile (a safe id) and message {type, args}")
        rec = {"id": cmd.get("id") + "-r", "type": str(msg["type"]), "args": msg.get("args") or {}, "issued_by": "command-center", "issued_at": _now()}
        await set_state(f"ozone~commands~{pid}", rec)
        return {"relayed_to": pid, "command_id": rec["id"]}
    if t == "list_workers":
        led = load_ledger()["profiles"]
        return {"workers": [{**summarize_profile(p), "owned": p.get("id") in led} for p in workers_of(await _profiles(), reg, args.get("project"))]}
    if t == "provision_worker":
        name = str(args.get("profile", ""))
        prefix, entry = project_of(name, reg)
        if not prefix:
            raise ValueError(f"{name!r} is not a worker name of a registered project ({', '.join(sorted(reg))}): <prefix>-<category>-<platform>-<nn>")
        profiles = await _profiles()
        found = pick_worker(profiles, name)
        if found:
            return {"provisioned": False, "exists": True, "worker": summarize_profile(found)}
        mine, everyone = workers_of(profiles, reg, prefix), workers_of(profiles, reg)
        if len(mine) >= entry["max_workers"]:
            raise RuntimeError(f"project {prefix} already has {len(mine)} workers; its cap is {entry['max_workers']} (delete one in the client first)")
        if len(everyone) >= HARD_MAX_WORKERS:
            raise RuntimeError(f"{len(everyone)} workers exist across all projects; the hard cap is {HARD_MAX_WORKERS}")
        with open(os.path.join(entry["root"], entry["bootstrap"]), encoding="utf-8") as f:
            template = f.read()
        source = render_bootstrap(template, name, entry["root_var"], entry["root"])
        payload = build_profile_payload(name, source, args.get("timezone", "America/New_York"), args.get("locale", "en-US"),
                                        args.get("os_fingerprint", "windows"), args.get("engine", "chrome"), args.get("proxy_id"), args.get("memory_threshold_mb", entry["memory_threshold_mb"]))
        made = await _api("POST", "/profiles", payload)
        led = load_ledger()
        save_ledger(ledger_add(led, made.get("id"), name, prefix, "command-center"))   # the scope identifier, recorded at creation
        return {"provisioned": True, "id": made.get("id"), "name": name, "project": prefix, "proxy_id": payload["proxy_id"], "memory_threshold_mb": payload["memory_threshold_mb"],
                "note": "created and NOT started; no accounts, no credentials. Start it with start_worker, then log in by hand in the live view."}
    if t in ("start_worker", "pause_worker", "stop_worker"):
        p = await _find(str(args.get("profile", "")), reg)
        verb = t.split("_")[0]
        # a worker is always started with NO accounts: the operator logs in by hand and the persistent profile keeps the session
        res = await _api("POST", f"/profiles/{p['id']}/{verb}", {} if verb == "start" else None)
        return {"worker": summarize_profile(p), "action": verb, "farm_said": res}
    if t in ("rhythm_status", "rhythm_plan"):
        import importlib.util
        import time as _time
        spec = importlib.util.spec_from_file_location("farmkit_rhythm_cc", kit_module_path("farmkit_rhythm.py"))
        rh = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(rh)

        def settings(name):
            prefix, entry = project_of(name, reg)
            try:
                project = json.load(open(os.path.join(entry["root"], "rhythm.json"), encoding="utf-8"))
            except Exception:
                project = {}
            try:
                plan = json.load(open(os.path.join(entry["root"], entry["plans_dir"], f"{name}.json"), encoding="utf-8"))
            except Exception:
                plan = {}
            try:
                tz = open("/etc/timezone").read().strip() or "UTC"
            except Exception:
                tz = "UTC"
            return rh.cfg_from(project, plan, tz)
        if t == "rhythm_plan":
            name = str(args.get("profile", ""))
            if not valid_worker_name(name, reg):
                raise ValueError(f"{name!r} is not a worker of a registered project")
            cfgx, _ = settings(name)
            day = str(args.get("day") or rh.local_dt(_time.time(), cfgx["timezone"]).date().isoformat())
            return {"profile": name, "timezone": cfgx["timezone"], **rh.plan_day(name, day, cfgx), "note": "a suggestion: the governor in each worker enforces the pattern whatever is sent"}
        now = _time.time()
        events = rh.load_events(os.path.join(KIT_HOME, "state", "activity.jsonl"), now - 3 * 86400)
        rows = []
        for p in workers_of(await _profiles(), reg, args.get("project")):
            if args.get("profile") and p.get("name") != args.get("profile"):
                continue
            cfgx, group = settings(p["name"])
            rows.append({**rh.describe(p["name"], now, events, cfgx, group), "status": p.get("status")})
        return {"workers": rows}
    if t == "ledger":
        led = load_ledger()
        return {"file": LEDGER_FILE, "owned": [{"id": k, **v} for k, v in sorted(led["profiles"].items(), key=lambda kv: kv[1].get("name", ""))]}
    if t == "adopt_workers":
        prefix = str(args.get("project", ""))
        if prefix not in reg:
            raise ValueError(f"unknown project {prefix!r}")
        if args.get("confirm") != "adopt":
            raise ValueError('adopting claims existing profiles for this Command Center: pass confirm:"adopt"')
        led = load_ledger()
        mine = adoptable(await _profiles(), reg, led, prefix)
        for p in mine:
            ledger_add(led, p["id"], p["name"], prefix, "adopted")
        save_ledger(led)
        return {"adopted": [summarize_profile(p) for p in mine], "project": prefix}
    if t in ("delete_worker", "replace_worker"):
        name = str(args.get("profile", ""))
        p = await _find(name, reg)
        prefix, entry = project_of(name, reg)
        plan = None
        try:
            with open(os.path.join(entry["root"], entry["plans_dir"], f"{name}.json"), encoding="utf-8") as f:
                plan = json.load(f)
        except Exception:
            plan = None
        led = load_ledger()
        ok, why = can_delete(p, led["profiles"].get(p["id"]), reg, plan, args.get("confirm"), bool(args.get("allow_account")))
        if not ok:
            raise ValueError(why)
        old = await _api("GET", f"/profiles/{p['id']}")
        await _api("DELETE", f"/profiles/{p['id']}")
        led["profiles"].pop(p["id"], None)
        save_ledger(led)
        if t == "delete_worker":
            return {"deleted": summarize_profile(p), "note": "the profile row is gone; its browser-data folder stays on disk, orphaned"}
        # replace = the "update" the farm lacks: same name, re-created with the old settings unless overridden
        keep = {"timezone": old.get("timezone"), "locale": old.get("locale"), "os_fingerprint": old.get("os_fingerprint"), "engine": old.get("browser_engine"), "proxy_id": old.get("proxy_id"),
                "memory_threshold_mb": old.get("memory_threshold_mb")}
        merged = {**{k: v for k, v in keep.items() if v is not None}, **{k: v for k, v in args.items() if k in keep}}
        with open(os.path.join(entry["root"], entry["bootstrap"]), encoding="utf-8") as f:
            template = f.read()
        source = render_bootstrap(template, name, entry["root_var"], entry["root"])
        payload = build_profile_payload(name, source, merged.get("timezone", "America/New_York"), merged.get("locale", "en-US"), merged.get("os_fingerprint", "windows"),
                                        merged.get("engine", "chrome"), merged.get("proxy_id"), merged.get("memory_threshold_mb", entry["memory_threshold_mb"]))
        made = await _api("POST", "/profiles", payload)
        save_ledger(ledger_add(load_ledger(), made.get("id"), name, prefix, "command-center"))
        return {"replaced": name, "old_id": p["id"], "new_id": made.get("id"), "settings": {k: payload[k] for k in ("timezone", "locale", "browser_engine", "os_fingerprint", "proxy_id", "memory_threshold_mb")},
                "note": "re-created NOT started. The old browser data (logins) is not carried over: it stays orphaned on disk."}
    if t == "screenshot":
        p = await _find(str(args.get("profile", "")), reg)
        if p.get("status") != "running":
            raise ValueError(f"{p['name']} is {p.get('status')}, not running: nothing to show")
        prefix, entry = project_of(p["name"], reg)
        png = await _api_bytes(f"/profiles/{p['id']}/screen")
        path = screenshot_path(entry["root"], p["name"], _now().replace(":", "").replace("-", "").replace(".", "")[:16] + "Z")
        os.makedirs(os.path.dirname(path), mode=0o700, exist_ok=True)
        with open(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "wb") as f:
            f.write(png)
        return {"path": path, "bytes": len(png)}
    if t == "worker_status":
        p = await _find(str(args.get("profile", "")), reg)
        return {"worker": summarize_profile(await _api("GET", f"/profiles/{p['id']}"))}
    raise ValueError(f"unknown command type '{t}' (ping | echo | projects | hold_all | release_all | relay | list_workers | provision_worker | start_worker | pause_worker | stop_worker | worker_status | screenshot | rhythm_status | rhythm_plan | ledger | adopt_workers | delete_worker | replace_worker)")


# ----------------------------------------------------------------------------------------------- the same-machine file channel

def _state_dir():
    return os.path.join(KIT_HOME, "state")


def _take_file_command():
    """<KIT_HOME>/state/command-center_command.json, read once and removed; None if absent or unreadable (a half-written file must not wedge the channel)."""
    p = os.path.join(_state_dir(), "command-center_command.json")
    try:
        rec = json.loads(open(p).read())
    except FileNotFoundError:
        return None
    except Exception:
        rec = None
    try:
        os.unlink(p)
    except Exception:
        pass
    return rec if isinstance(rec, dict) and rec.get("id") and rec.get("type") else None


def _write_result_file(rec):
    try:
        os.makedirs(_state_dir(), exist_ok=True)
        tmp = os.path.join(_state_dir(), "command-center_result.json.tmp")
        open(tmp, "w").write(json.dumps(rec))
        os.replace(tmp, os.path.join(_state_dir(), "command-center_result.json"))
    except Exception:
        pass


async def step(last_id):
    """One poll: take at most one command (the farm state key, else the file channel), run it, publish the result. Returns the id to remember. The thin loader (cc_loader.py) re-reads THIS file and calls it
    every loop, so the Command Center's behaviour is whatever is on disk now: it can never go stale inside the farm."""
    cmd = await get_state(CMD_KEY)
    if not (isinstance(cmd, dict) and cmd.get("id") and cmd["id"] != last_id):
        cmd = _take_file_command()
    if isinstance(cmd, dict) and cmd.get("id") and cmd["id"] != last_id:
        last_id = cmd["id"]
        try:
            rec = {"id": cmd["id"], "type": cmd.get("type"), "ok": True, "output": await _handle(cmd), "finished_at": _now()}
        except Exception as e:
            rec = {"id": cmd["id"], "type": cmd.get("type"), "ok": False, "error": str(e)[:300], "finished_at": _now()}
        await set_state(RES_KEY, rec)
        _write_result_file(rec)
    return last_id


async def main(context):
    """Standalone loop (a Command Center pasted whole into the client works too; the loader is preferred)."""
    last_id = None
    while True:
        last_id = await step(last_id)
        await asyncio.sleep(2)
