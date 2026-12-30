"""farm_scripts: the LOCAL SCRIPT ENVIRONMENT, a second kind of farm for the Command Center (tools/farm-cc).

Browser-Farm runs workers that are Playwright browsers. This runs workers that are plain SCRIPTS on this machine: pyautogui, xdotool, anything that is not a browser. It speaks the same small HTTP contract as
Browser-Farm, so the Command Center (cc_projects.py, run by cc_run.py) and farm-mcp drive it unchanged, and one farm-mcp can address both environments (OZONE_FARM_SERVERS_FILE: browser -> :8080, local -> here).

    python3 -I tools/farm-cc/farm_scripts.py --home <dir> [--port 8090]        loopback only; --home or FARM_SCRIPTS_HOME or <OZONE_ZSEI_DATA_DIR>/farm_scripts

THE CONTRACT (every request needs the header X-API-Key; the key is generated into <home>/api_key, mode 0600, and is never printed):
    GET  /health                                {"status":"ok","environment":"local-scripts",...}
    GET|POST|DELETE /state/<key>                shared state; a value is a JSON object, a missing key reads as {} (keys: [A-Za-z0-9._:~-]{1,200}, values up to 256 KiB, 2000 keys)
    GET  /profiles | POST /profiles             list | create  ->  {"id": "profile_<ms>", "status": "created"}
    GET  /profiles/<id> | DELETE /profiles/<id> one profile | delete it (refused while it runs or is paused)
    POST /profiles/<id>/start|pause|stop        start (or resume a paused worker) | SIGSTOP the worker's whole process group | stop it (SIGTERM, then SIGKILL after a grace period)
    GET  /profiles/<id>/screen                  a PNG of the worker's virtual display (display "xvfb" only; needs ImageMagick's `import`), else 409/501
    GET  /profiles/<id>/metrics                 pid, uptime, memory of the worker's process group
    status values: idle (created, or its scripts finished) | running | paused | stopped | crashed          (the Browser-Farm names, minus the browser-only initializing/installing)

WHAT A WORKER IS: a profile whose `scripts` are Python sources. Each runs as `python3 -I -u farm_scripts_worker.py` in its own process group (own session), in the worker's folder, with a MINIMAL environment (PATH, HOME, LANG,
FARM_URL, FARM_KEY_FILE, PROFILE_ID, PROFILE_NAME and DISPLAY when it has one): none of this server's own environment, so a token the server was started with never reaches a worker. See farm_scripts_worker.py for the namespace.

WHAT IT REFUSES, ON PURPOSE (each is an HTTP 400 that says why, never a silent ignore):
    mode other than "automated"   a script worker has no manual mode, and the Command Center runs as its own process (cc_run.py), not as a profile
    requirements                  nothing is installed here; a script uses what the machine's Python already has
    proxy_id                      workers use this machine's network; there is no proxy vault
    accounts on start             workers start with no accounts, as in every farm
    a script that does not parse  rejected at creation with the line number
Browser-only fields (timezone, locale, os_fingerprint, browser_engine) are accepted so the Command Center's payload works unchanged, recorded, and not used; the response lists them under "ignored".

DISPLAY: "none" (default) gives the worker no display at all. "xvfb" starts a private Xvfb for it (1280x800x24, no TCP) and exports DISPLAY, so pyautogui/xdotool drive THAT screen and never this machine's real mouse
and keyboard. There is no option to hand a worker the real display: that is a decision for a person, not a payload field.

MEMORY: a worker whose process group's resident memory passes memory_threshold_mb is paused (SIGSTOP) with paused_reason saying so, and stays paused until start resumes it. (Browser-Farm's monitor pauses and never says why.)
RESTARTS: if this server dies, workers notice (their parent changed) and exit within about two seconds; a worker paused at that moment is stopped by the next server at startup (reap_orphans).
Standard library only. Written 2026-12-30.
"""
import argparse
import ast
import hashlib
import hmac
import http.server
import json
import os
import re
import secrets
import shutil
import signal
import socketserver
import subprocess
import sys
import threading
import time
import urllib.parse
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORKER = HERE / "farm_scripts_worker.py"
ID_RE = re.compile(r"[A-Za-z0-9._:-]{1,80}")
KEY_RE = re.compile(r"[A-Za-z0-9._:~-]{1,200}")
MODES = ("automated",)
DISPLAYS = ("none", "xvfb")
MAX_BODY = 3 * 1024 * 1024
MAX_STATE_VALUE = 256 * 1024
MAX_STATE_KEYS = 2000
MAX_SCRIPTS = 8
MAX_SCRIPT = 256 * 1024
LOG_ROTATE_BYTES = 2 * 1024 * 1024
BROWSER_ONLY = ("timezone", "locale", "os_fingerprint", "browser_engine")
KNOWN = {"name", "mode", "scripts", "requirements", "proxy_id", "memory_threshold_mb", "display"} | set(BROWSER_ONLY)
BUSY = ("running", "paused", "initializing")


class HttpError(Exception):
    def __init__(self, status, detail):
        super().__init__(detail)
        self.status = status
        self.detail = detail


def _now():
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def group_rss_mb(pgid):
    """Resident memory, in MB, of every process in a process group (/proc/<pid>/stat, field 24 in pages). Shared pages are counted once per process, as everywhere on Linux when summing RSS."""
    page = os.sysconf("SC_PAGE_SIZE")
    total = 0
    try:
        names = os.listdir("/proc")
    except OSError:
        return 0.0
    for n in names:
        if not n.isdigit():
            continue
        try:
            with open(f"/proc/{n}/stat", encoding="utf-8", errors="replace") as f:
                data = f.read()
            rest = data[data.rindex(")") + 2:].split()
            if int(rest[2]) == pgid:
                total += int(rest[21]) * page
        except (OSError, ValueError, IndexError):
            continue
    return total / (1024 * 1024)


def validate_create(body):
    """The checked, normalised profile fields from a POST /profiles body, plus the list of fields that were recorded but are not used. Raises HttpError. Pure."""
    if not isinstance(body, dict):
        raise HttpError(422, "the body must be a JSON object")
    name = body.get("name")
    if not isinstance(name, str) or not ID_RE.fullmatch(name):
        raise HttpError(400, "name is required: letters, digits and . _ : - only, 1 to 80 characters")
    mode = body.get("mode", "automated")
    if mode not in MODES:
        raise HttpError(400, f"mode {mode!r} is not supported here: a script worker is always 'automated' (the Command Center runs as its own process, cc_run.py, not as a profile)")
    scripts = body.get("scripts")
    if not isinstance(scripts, list) or not 1 <= len(scripts) <= MAX_SCRIPTS or not all(isinstance(s, str) for s in scripts):
        raise HttpError(400, f"scripts must be a list of 1 to {MAX_SCRIPTS} Python source strings")
    for i, src in enumerate(scripts):
        if len(src.encode("utf-8")) > MAX_SCRIPT:
            raise HttpError(413, f"script {i + 1} is over {MAX_SCRIPT // 1024} KiB")
        try:
            ast.parse(src)
        except SyntaxError as e:
            raise HttpError(400, f"script {i + 1} does not parse: {e.msg} at line {e.lineno}")
    if body.get("requirements"):
        raise HttpError(400, "requirements are refused: nothing is installed here, a script uses what this machine's Python already has")
    if body.get("proxy_id") not in (None, ""):
        raise HttpError(400, "proxy_id is refused: workers use this machine's network, there is no proxy vault in the local script environment")
    display = body.get("display", "none")
    if display not in DISPLAYS:
        raise HttpError(400, f"display must be one of {DISPLAYS}: a worker can never be handed this machine's real display")
    mem = body.get("memory_threshold_mb", 1500)
    if isinstance(mem, bool) or not isinstance(mem, int) or not 50 <= mem <= 65536:
        raise HttpError(400, "memory_threshold_mb must be an integer 50..65536")
    meta = {}
    for k in BROWSER_ONLY:
        if k in body and body[k] is not None:
            if not isinstance(body[k], str) or len(body[k]) > 64:
                raise HttpError(400, f"{k} must be a string of at most 64 characters")
            meta[k] = body[k]
    return {"name": name, "mode": mode, "scripts": scripts, "display": display, "memory_threshold_mb": mem, **meta}, sorted(set(meta) | (set(body) - KNOWN))


class Farm:
    def __init__(self, home, monitor_interval=5.0, grace_seconds=5.0, url="", python=None):
        self.home = Path(home)
        self.monitor_interval = monitor_interval
        self.grace = grace_seconds
        self.url = url
        self.python = python or sys.executable
        self.lock = threading.RLock()
        self.run = {}        # profile id -> {"proc","pgid","xvfb","display","intent","started"}
        self.profiles = {}   # profile id -> the persisted record
        self._halt = threading.Event()
        for d in ("profiles", "state", "run"):
            (self.home / d).mkdir(parents=True, exist_ok=True)
            os.chmod(self.home / d, 0o700)
        os.chmod(self.home, 0o700)
        self.key_file = self.home / "api_key"
        self.key = self._load_or_make_key()
        self._load_profiles()
        self.reap_orphans()
        self._monitor = threading.Thread(target=self._monitor_loop, daemon=True)
        self._monitor.start()

    # ------------------------------------------------------------------------------------------------ key and storage
    def _load_or_make_key(self):
        if not self.key_file.exists():
            fd = os.open(self.key_file, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
            with os.fdopen(fd, "w") as f:
                f.write("fl_" + secrets.token_urlsafe(32) + "\n")
        os.chmod(self.key_file, 0o600)
        return self.key_file.read_text(encoding="utf-8").strip()

    def check_key(self, supplied):
        return bool(supplied) and hmac.compare_digest(str(supplied).encode("utf-8"), self.key.encode("utf-8"))

    def pdir(self, pid):
        return self.home / "profiles" / pid

    def _load_profiles(self):
        for d in sorted((self.home / "profiles").iterdir()):
            try:
                self.profiles[d.name] = json.loads((d / "profile.json").read_text(encoding="utf-8"))
            except Exception as e:
                print(f"farm_scripts: {d.name}: profile.json unreadable ({e}); left on disk, not loaded", file=sys.stderr)

    def _save(self, p):
        d = self.pdir(p["id"])
        tmp = d / "profile.json.tmp"
        tmp.write_text(json.dumps(p, indent=1), encoding="utf-8")
        os.chmod(tmp, 0o600)
        os.replace(tmp, d / "profile.json")

    def _get(self, pid):
        if not ID_RE.fullmatch(str(pid)) or pid not in self.profiles:
            raise HttpError(404, f"no profile {pid}")
        return self.profiles[pid]

    @staticmethod
    def public(p, with_scripts=False):
        keep = ("id", "name", "mode", "status", "created_at", "display", "memory_threshold_mb", "exit_code", "paused_reason", "started_at", "finished_at", "note", "timezone", "locale",
                "os_fingerprint", "browser_engine", "proxy_id")
        out = {k: p.get(k) for k in keep if k in p}
        out["proxy_id"] = None
        out["environment"] = "local-scripts"
        if with_scripts:
            out["scripts"] = p.get("scripts", [])
        return out

    # ------------------------------------------------------------------------------------------------ shared state
    def _state_file(self, key):
        return self.home / "state" / (hashlib.sha256(key.encode("utf-8")).hexdigest() + ".json")

    @staticmethod
    def _check_key_name(key):
        if not KEY_RE.fullmatch(key):
            raise HttpError(400, "state key must match [A-Za-z0-9._:~-]{1,200}")

    def state_get(self, key):
        self._check_key_name(key)
        with self.lock:
            try:
                return json.loads(self._state_file(key).read_text(encoding="utf-8")).get("value", {})
            except FileNotFoundError:
                return {}

    def state_set(self, key, value):
        self._check_key_name(key)
        if not isinstance(value, dict):
            raise HttpError(422, "a state value must be a JSON object")
        raw = json.dumps({"key": key, "value": value})
        if len(raw.encode("utf-8")) > MAX_STATE_VALUE:
            raise HttpError(413, f"a state value is limited to {MAX_STATE_VALUE // 1024} KiB")
        with self.lock:
            f = self._state_file(key)
            if not f.exists() and len(list((self.home / "state").glob("*.json"))) >= MAX_STATE_KEYS:
                raise HttpError(507, f"the state store holds {MAX_STATE_KEYS} keys already")
            tmp = f.with_suffix(".tmp")
            tmp.write_text(raw, encoding="utf-8")
            os.chmod(tmp, 0o600)
            os.replace(tmp, f)

    def state_delete(self, key):
        self._check_key_name(key)
        with self.lock:
            try:
                self._state_file(key).unlink()
            except FileNotFoundError:
                pass

    # ------------------------------------------------------------------------------------------------ profiles
    def health(self):
        with self.lock:
            return {"status": "ok", "environment": "local-scripts", "profiles": len(self.profiles), "running": sum(1 for p in self.profiles.values() if p["status"] == "running"),
                    "xvfb_available": bool(shutil.which("Xvfb")), "screenshot_available": bool(shutil.which("import"))}

    def list(self):
        with self.lock:
            return [self.public(p) for p in self.profiles.values()]

    def get(self, pid):
        with self.lock:
            return self.public(self._get(pid), with_scripts=True)

    def create(self, body):
        fields, ignored = validate_create(body)
        with self.lock:
            if any(p["name"] == fields["name"] for p in self.profiles.values()):
                raise HttpError(409, f"a profile named {fields['name']} exists already")
            pid = f"profile_{int(time.time() * 1000)}"
            while pid in self.profiles:
                pid += "x"
            d = self.pdir(pid)
            d.mkdir(mode=0o700)
            p = {"id": pid, "status": "idle", "created_at": _now(), "exit_code": None, "paused_reason": None, "requirements": [], "proxy_id": None, **fields}
            for i, src in enumerate(p["scripts"]):
                f = d / f"script_{i}.py"
                f.write_text(src, encoding="utf-8")
                os.chmod(f, 0o600)
            self.profiles[pid] = p
            self._save(p)
        out = {"id": pid, "status": "created"}
        if ignored:
            out["ignored"] = ignored
        return out

    def delete(self, pid):
        with self.lock:
            p = self._get(pid)
            if p["status"] in BUSY or pid in self.run:
                raise HttpError(409, f"{p['name']} is {p['status']}: stop it first")
            shutil.rmtree(self.pdir(pid), ignore_errors=True)
            del self.profiles[pid]
        return {"status": "deleted", "id": pid}

    # ------------------------------------------------------------------------------------------------ processes
    def _worker_env(self, p, display):
        env = {"PATH": os.environ.get("PATH", "/usr/local/bin:/usr/bin:/bin"), "HOME": os.environ.get("HOME", str(self.home)), "LANG": os.environ.get("LANG", "C.UTF-8"),
               "FARM_URL": self.url, "FARM_KEY_FILE": str(self.key_file), "PROFILE_ID": p["id"], "PROFILE_NAME": p["name"], "PYTHONDONTWRITEBYTECODE": "1"}
        if display:
            env["DISPLAY"] = display
        return env

    def _start_xvfb(self, d):
        if not shutil.which("Xvfb"):
            raise HttpError(501, "display 'xvfb' needs the Xvfb program, which is not installed on this machine")
        taken = {n[1:] for n in os.listdir("/tmp/.X11-unix")} if os.path.isdir("/tmp/.X11-unix") else set()
        base = 200 + secrets.randbelow(80)
        for k in range(100):
            n = 200 + (base - 200 + k) % 100
            if str(n) not in {t.lstrip("X") for t in taken} and not os.path.exists(f"/tmp/.X{n}-lock"):
                break
        else:
            raise HttpError(503, "no free X display number between 200 and 299")
        log = open(d / "xvfb.log", "ab")
        proc = subprocess.Popen(["Xvfb", f":{n}", "-screen", "0", "1280x800x24", "-nolisten", "tcp"], stdin=subprocess.DEVNULL, stdout=log, stderr=log, cwd=str(d), start_new_session=True)
        log.close()
        for _ in range(100):
            if os.path.exists(f"/tmp/.X11-unix/X{n}"):
                return proc, f":{n}"
            if proc.poll() is not None:
                break
            time.sleep(0.05)
        proc.kill()
        raise HttpError(500, f"Xvfb :{n} did not come up (see {d / 'xvfb.log'})")

    def _kill_xvfb(self, r):
        x = r.get("xvfb")
        if x and x.poll() is None:
            try:
                os.killpg(x.pid, signal.SIGTERM)
                x.wait(timeout=3)
            except Exception:
                try:
                    os.killpg(x.pid, signal.SIGKILL)
                except Exception:
                    pass

    def start(self, pid, body=None):
        if isinstance(body, dict) and body.get("accounts"):
            raise HttpError(400, "accounts are refused: workers start with no accounts, and this environment has no account vault")
        with self.lock:
            p = self._get(pid)
            r = self.run.get(pid)
            if p["status"] == "paused" and r:
                os.killpg(r["pgid"], signal.SIGCONT)
                p.update(status="running", paused_reason=None)
                self._save(p)
                return {"status": "running", "resumed": True}
            if p["status"] in BUSY or r:
                raise HttpError(409, f"{p['name']} is already {p['status']}")
            d = self.pdir(pid)
            xproc, display = (None, None)
            if p.get("display") == "xvfb":
                xproc, display = self._start_xvfb(d)
            logp = d / "worker.log"
            if logp.exists() and logp.stat().st_size > LOG_ROTATE_BYTES:
                os.replace(logp, d / "worker.log.1")
            marker = f"farm_scripts_worker:{pid}"
            log = open(logp, "ab")
            try:
                proc = subprocess.Popen([self.python, "-I", "-u", str(WORKER), marker], cwd=str(d), env=self._worker_env(p, display), stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
                                        start_new_session=True)
            except Exception:
                if xproc:
                    self._kill_xvfb({"xvfb": xproc})
                raise
            finally:
                log.close()
            self.run[pid] = {"proc": proc, "pgid": proc.pid, "xvfb": xproc, "display": display, "intent": None, "started": time.time()}
            (self.home / "run" / f"{pid}.json").write_text(json.dumps({"pid": proc.pid, "pgid": proc.pid, "marker": marker, "xvfb_pid": xproc.pid if xproc else None}), encoding="utf-8")
            p.update(status="running", started_at=_now(), finished_at=None, exit_code=None, paused_reason=None, note=None)
            self._save(p)
            threading.Thread(target=self._watch, args=(pid, proc), daemon=True).start()
            return {"status": "running", "pid": proc.pid, "display": display}

    def _watch(self, pid, proc):
        rc = proc.wait()
        with self.lock:
            r = self.run.get(pid)
            if not r or r["proc"] is not proc:
                return
            p = self.profiles.get(pid)
            if p is not None:
                status = "stopped" if r["intent"] == "stop" else ("idle" if rc == 0 else "crashed")
                p.update(status=status, exit_code=rc, finished_at=_now(), paused_reason=None)
                self._save(p)
            self._kill_xvfb(r)
            self.run.pop(pid, None)
            try:
                (self.home / "run" / f"{pid}.json").unlink()
            except FileNotFoundError:
                pass

    def pause(self, pid):
        with self.lock:
            p = self._get(pid)
            r = self.run.get(pid)
            if p["status"] != "running" or not r:
                raise HttpError(409, f"{p['name']} is {p['status']}: only a running worker can be paused")
            os.killpg(r["pgid"], signal.SIGSTOP)
            p.update(status="paused", paused_reason="paused by request")
            self._save(p)
            return {"status": "paused"}

    def stop(self, pid):
        with self.lock:
            p = self._get(pid)
            r = self.run.get(pid)
            if not r:
                return {"status": p["status"], "note": "was not running"}
            r["intent"] = "stop"
            pgid = r["pgid"]
        for sig in (signal.SIGCONT, signal.SIGTERM):
            try:
                os.killpg(pgid, sig)
            except ProcessLookupError:
                break
        end = time.time() + self.grace
        while time.time() < end:
            with self.lock:
                if pid not in self.run:
                    return {"status": self.profiles[pid]["status"]}
            time.sleep(0.05)
        try:
            os.killpg(pgid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        end = time.time() + 3
        while time.time() < end:
            with self.lock:
                if pid not in self.run:
                    break
            time.sleep(0.05)
        with self.lock:
            return {"status": self.profiles[pid]["status"], "killed": True}

    def screen(self, pid):
        with self.lock:
            p = self._get(pid)
            r = self.run.get(pid)
            if p.get("display") != "xvfb":
                raise HttpError(501, f"{p['name']} has no virtual display (display is 'none'): there is nothing to capture")
            if not r or p["status"] not in ("running", "paused"):
                raise HttpError(409, f"{p['name']} is {p['status']}: its display exists only while it runs")
            display = r["display"]
        if not shutil.which("import"):
            raise HttpError(501, "screenshots need ImageMagick's `import`, which is not installed on this machine")
        out = subprocess.run(["import", "-display", display, "-window", "root", "png:-"], capture_output=True, timeout=15)
        if out.returncode != 0 or not out.stdout.startswith(b"\x89PNG"):
            raise HttpError(500, "the screen capture failed: " + out.stderr.decode("utf-8", "replace")[:160])
        return out.stdout

    def metrics(self, pid):
        with self.lock:
            p = self._get(pid)
            r = self.run.get(pid)
            return {"id": pid, "status": p["status"], "pid": r["proc"].pid if r else None, "uptime_s": round(time.time() - r["started"], 1) if r else None,
                    "rss_mb": round(group_rss_mb(r["pgid"]), 1) if r else None, "memory_threshold_mb": p["memory_threshold_mb"], "display": r["display"] if r else None}

    # ------------------------------------------------------------------------------------------------ supervision
    def _monitor_loop(self):
        while not self._halt.wait(self.monitor_interval):
            with self.lock:
                for pid, r in list(self.run.items()):
                    p = self.profiles.get(pid)
                    if not p or p["status"] != "running":
                        continue
                    mb = group_rss_mb(r["pgid"])
                    if mb > p["memory_threshold_mb"]:
                        try:
                            os.killpg(r["pgid"], signal.SIGSTOP)
                        except ProcessLookupError:
                            continue
                        p.update(status="paused", paused_reason=f"memory: {mb:.0f} MB resident, over its limit of {p['memory_threshold_mb']} MB; start resumes it")
                        self._save(p)

    def reap_orphans(self):
        """At startup: a worker the previous server left behind (it was paused when that server died, or the server was killed too hard) is stopped, but only if the process still carries ITS marker."""
        for f in sorted((self.home / "run").glob("*.json")):
            pid = f.stem
            rec, cmd = {}, ""   # per file: a record that cannot be read must never be answered with the PREVIOUS file's record
            try:
                rec = json.loads(f.read_text(encoding="utf-8"))
                cmd = Path(f"/proc/{int(rec['pid'])}/cmdline").read_bytes().replace(b"\0", b" ").decode("utf-8", "replace")
            except Exception:
                cmd = ""
                if not isinstance(rec, dict):
                    rec = {}
            if rec.get("marker") and rec["marker"] in cmd:
                for sig in (signal.SIGCONT, signal.SIGTERM):
                    try:
                        os.killpg(int(rec["pgid"]), sig)
                    except Exception:
                        break
                for _ in range(60):
                    if not os.path.exists(f"/proc/{int(rec['pid'])}"):
                        break
                    time.sleep(0.05)
                else:
                    try:
                        os.killpg(int(rec["pgid"]), signal.SIGKILL)
                    except Exception:
                        pass
            xp = rec.get("xvfb_pid")
            if xp:
                try:
                    if "Xvfb" in Path(f"/proc/{int(xp)}/cmdline").read_bytes().decode("utf-8", "replace"):
                        os.killpg(int(xp), signal.SIGTERM)
                except Exception:
                    pass
            p = self.profiles.get(pid)
            if p is not None and p["status"] in BUSY:
                p.update(status="stopped", finished_at=_now(), paused_reason=None, note="stopped at server start: the previous server was gone")
                self._save(p)
            try:
                f.unlink()
            except FileNotFoundError:
                pass

    def shutdown(self):
        """Stop every worker (the normal way out: a stopped farm leaves nothing running)."""
        self._halt.set()
        with self.lock:
            ids = list(self.run)
        for pid in ids:
            try:
                self.stop(pid)
            except Exception:
                pass

    def abandon(self):
        """Test hook: stop supervising WITHOUT touching the workers, as a crashed server would."""
        self._halt.set()


# ----------------------------------------------------------------------------------------------------------- HTTP
ROUTE = re.compile(r"^/(health|state/([^/]+)|profiles|profiles/([^/]+)|profiles/([^/]+)/([a-z_]+))$")


def make_handler(farm):
    class Handler(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"
        server_version = "farm-local/1"

        def log_message(self, *a):   # no access log: nothing in a request line is worth keeping, and a header must never be
            pass

        def _send(self, status, payload, raw=None, ctype="application/json"):
            body = raw if raw is not None else json.dumps(payload).encode("utf-8")
            self.send_response(status)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def _body(self):
            n = int(self.headers.get("Content-Length") or 0)
            if n > MAX_BODY:
                raise HttpError(413, "request body too large")
            if n == 0:
                return None
            try:
                return json.loads(self.rfile.read(n).decode("utf-8"))
            except Exception:
                raise HttpError(422, "the body is not valid JSON")

        def _dispatch(self, method):
            try:
                if not farm.check_key(self.headers.get("X-API-Key")):
                    raise HttpError(401, "invalid or missing API key")
                path = urllib.parse.urlparse(self.path).path
                m = ROUTE.match(path)
                if not m:
                    raise HttpError(404, "not found")
                if path == "/health" and method == "GET":
                    return self._send(200, farm.health())
                if m.group(2):
                    key = urllib.parse.unquote(m.group(2))
                    if method == "GET":
                        return self._send(200, farm.state_get(key))
                    if method == "POST":
                        farm.state_set(key, self._body())
                        return self._send(200, {"status": "ok"})
                    if method == "DELETE":
                        farm.state_delete(key)
                        return self._send(200, {"status": "ok"})
                elif path == "/profiles":
                    if method == "GET":
                        return self._send(200, farm.list())
                    if method == "POST":
                        return self._send(200, farm.create(self._body()))
                elif m.group(3):
                    pid = urllib.parse.unquote(m.group(3))
                    if method == "GET":
                        return self._send(200, farm.get(pid))
                    if method == "DELETE":
                        return self._send(200, farm.delete(pid))
                elif m.group(4):
                    pid, action = urllib.parse.unquote(m.group(4)), m.group(5)
                    if method == "POST" and action == "start":
                        return self._send(200, farm.start(pid, self._body()))
                    if method == "POST" and action == "pause":
                        return self._send(200, farm.pause(pid))
                    if method == "POST" and action == "stop":
                        return self._send(200, farm.stop(pid))
                    if method == "GET" and action == "screen":
                        return self._send(200, None, raw=farm.screen(pid), ctype="image/png")
                    if method == "GET" and action == "metrics":
                        return self._send(200, farm.metrics(pid))
                    farm._get(pid)
                    raise HttpError(501, f"{action} is not available: this is a script worker, not a browser")
                raise HttpError(405, "method not allowed")
            except HttpError as e:
                self._send(e.status, {"detail": e.detail})
            except Exception as e:
                print(f"farm_scripts: {method} {self.path.split('?')[0]}: {type(e).__name__}: {e}", file=sys.stderr, flush=True)
                self._send(500, {"detail": "internal error"})

        def do_GET(self):
            self._dispatch("GET")

        def do_POST(self):
            self._dispatch("POST")

        def do_DELETE(self):
            self._dispatch("DELETE")

    return Handler


class Server(socketserver.ThreadingMixIn, http.server.HTTPServer):
    daemon_threads = True
    allow_reuse_address = True


def make_server(farm, host="127.0.0.1", port=8090):
    if host not in ("127.0.0.1", "localhost", "::1"):
        raise SystemExit(f"refusing to listen on {host}: this environment starts processes on this machine and is loopback-only")
    return Server((host, port), make_handler(farm))


def default_home(env=os.environ):
    if env.get("FARM_SCRIPTS_HOME"):
        return env["FARM_SCRIPTS_HOME"]
    if env.get("OZONE_ZSEI_DATA_DIR"):
        return os.path.join(env["OZONE_ZSEI_DATA_DIR"], "farm_scripts")
    return None


def main(argv=None):
    ap = argparse.ArgumentParser(description="the local script environment (a farm for non-browser workers)")
    ap.add_argument("--home", default=default_home())
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--port", type=int, default=8090)
    a = ap.parse_args(argv)
    if not a.home:
        raise SystemExit("no home: pass --home <dir>, or set FARM_SCRIPTS_HOME or OZONE_ZSEI_DATA_DIR")
    farm = Farm(a.home, url=f"http://127.0.0.1:{a.port}")
    srv = make_server(farm, a.host, a.port)
    signal.signal(signal.SIGTERM, lambda *_: threading.Thread(target=srv.shutdown, daemon=True).start())
    print(f"farm_scripts: local script environment on http://127.0.0.1:{a.port} | home {a.home} | key file {farm.key_file} (mode 0600, never printed)", file=sys.stderr, flush=True)
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        farm.shutdown()
        srv.server_close()


if __name__ == "__main__":
    main()
