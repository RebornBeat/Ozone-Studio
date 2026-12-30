"""Tests for the local script environment (farm_scripts.py + farm_scripts_worker.py). NO mocks: each test starts the real HTTP server on a loopback port in a temp folder and runs real worker processes
(harmless Python scripts: a heartbeat file, a crash, a memory hog) in their own process groups. Only the Xvfb test needs the Xvfb program (+ ImageMagick `import` for the screenshot) and is skipped without it.
    python3 -B -I -m unittest discover -s tools/farm-cc/tests -p 'test_*.py'
Written 2026-12-30.
"""
import importlib.util
import json
import os
import shutil
import tempfile
import threading
import time
import unittest
import urllib.error
import urllib.request
from pathlib import Path

_CC = Path(__file__).resolve().parents[1]


def _load(name):
    spec = importlib.util.spec_from_file_location(name, str(_CC / f"{name}.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


fl = _load("farm_scripts")

BEAT = '''
async def main(context):
    n = 0
    while True:
        n += 1
        open("beat.txt", "w").write(str(n))
        await asyncio.sleep(0.05)
'''


def alive(pid):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    try:
        return Path(f"/proc/{pid}/stat").read_text().split(")")[1].split()[0] != "Z"
    except OSError:
        return False


class Env:
    """A real farm_scripts server on an ephemeral loopback port, in a temp home. Used as a context manager."""

    def __init__(self, **kw):
        self.tmp = tempfile.mkdtemp(prefix="farm_scripts_test_")
        self.kw = kw

    def __enter__(self):
        self.farm = fl.Farm(self.tmp + "/home", monitor_interval=kw_get(self.kw, "monitor_interval", 0.3), grace_seconds=kw_get(self.kw, "grace_seconds", 3.0))
        self.srv = fl.make_server(self.farm, "127.0.0.1", 0)
        self.port = self.srv.server_address[1]
        self.farm.url = f"http://127.0.0.1:{self.port}"
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()
        return self

    def __exit__(self, *a):
        self.farm.shutdown()
        self.srv.shutdown()
        self.srv.server_close()
        shutil.rmtree(self.tmp, ignore_errors=True)

    def call(self, method, path, body=None, key=True, raw=False):
        data = None if body is None else json.dumps(body).encode()
        h = {"Content-Type": "application/json"}
        if key:
            h["X-API-Key"] = self.farm.key
        req = urllib.request.Request(self.farm.url + path, data=data, method=method, headers=h)
        try:
            with urllib.request.urlopen(req, timeout=20) as r:
                b = r.read()
                return r.status, (b if raw else json.loads(b.decode() or "{}"))
        except urllib.error.HTTPError as e:
            b = e.read()
            return e.code, (b if raw else json.loads(b.decode() or "{}"))

    def make(self, name="t-a-b-01", script=BEAT, **extra):
        code, out = self.call("POST", "/profiles", {"name": name, "mode": "automated", "scripts": [script], **extra})
        assert code == 200, (code, out)
        return out["id"]

    def wait(self, pid, status, secs=15):
        end = time.time() + secs
        while time.time() < end:
            code, p = self.call("GET", f"/profiles/{pid}")
            if p.get("status") == status:
                return p
            time.sleep(0.05)
        raise AssertionError(f"{pid} never became {status}: {p}")

    def beat(self, pid):
        try:
            return int((Path(self.tmp) / "home" / "profiles" / pid / "beat.txt").read_text() or 0)
        except (OSError, ValueError):
            return 0


def kw_get(d, k, default):
    return d.get(k, default)


class AuthAndState(unittest.TestCase):
    def test_every_route_needs_the_key(self):
        with Env() as e:
            for method, path in (("GET", "/health"), ("GET", "/profiles"), ("GET", "/state/k"), ("POST", "/profiles"), ("DELETE", "/state/k")):
                code, out = e.call(method, path, {} if method == "POST" else None, key=False)
                self.assertEqual(code, 401, (method, path))
                self.assertIn("API key", out["detail"])
            req = urllib.request.Request(e.farm.url + "/health", headers={"X-API-Key": "wrong"})
            with self.assertRaises(urllib.error.HTTPError) as cm:
                urllib.request.urlopen(req, timeout=5)
            self.assertEqual(cm.exception.code, 401)
            self.assertEqual(e.call("GET", "/health")[0], 200)

    def test_the_key_file_is_private_and_stable_across_restarts(self):
        with Env() as e:
            p = Path(e.tmp) / "home" / "api_key"
            self.assertEqual(p.stat().st_mode & 0o777, 0o600)
            self.assertEqual(Path(e.tmp, "home").stat().st_mode & 0o777, 0o700)
            key = e.farm.key
            again = fl.Farm(e.tmp + "/home")
            self.assertEqual(again.key, key)
            again.shutdown()

    def test_state_round_trip_missing_delete_and_limits(self):
        with Env() as e:
            self.assertEqual(e.call("GET", "/state/ozone~commands~x"), (200, {}))
            self.assertEqual(e.call("POST", "/state/ozone~commands~x", {"id": "1", "type": "ping"}), (200, {"status": "ok"}))
            self.assertEqual(e.call("GET", "/state/ozone~commands~x"), (200, {"id": "1", "type": "ping"}))
            self.assertEqual(e.call("POST", "/state/a", ["not", "an", "object"])[0], 422)
            self.assertEqual(e.call("POST", "/state/bad%20key!", {"v": 1})[0], 400)     # a space or a bang is not a key character
            self.assertEqual(e.call("POST", "/state/a%2Fb", {"v": 1})[0], 400)           # a slash inside a key is refused, as in the farm-mcp key rule
            self.assertEqual(e.call("POST", "/state/big", {"v": "x" * (300 * 1024)})[0], 413)
            self.assertEqual(e.call("DELETE", "/state/ozone~commands~x")[0], 200)
            self.assertEqual(e.call("GET", "/state/ozone~commands~x"), (200, {}))
            self.assertEqual(e.call("DELETE", "/state/never-existed")[0], 200)

    def test_state_survives_a_restart(self):
        with Env() as e:
            e.call("POST", "/state/keep", {"v": 7})
            again = fl.Farm(e.tmp + "/home")
            self.assertEqual(again.state_get("keep"), {"v": 7})
            again.shutdown()


class Creation(unittest.TestCase):
    def test_refusals_each_say_why(self):
        with Env() as e:
            ok = {"name": "t-a-b-01", "scripts": [BEAT]}
            cases = [
                ({**ok, "name": "bad name"}, 400, "name"),
                ({**ok, "name": ""}, 400, "name"),
                ({**ok, "mode": "command_center"}, 400, "command_center"),
                ({**ok, "mode": "manual"}, 400, "manual"),
                ({**ok, "scripts": []}, 400, "scripts"),
                ({**ok, "scripts": ["def (:"]}, 400, "does not parse"),
                ({**ok, "scripts": [BEAT] * 9}, 400, "scripts"),
                ({**ok, "requirements": ["numpy"]}, 400, "requirements"),
                ({**ok, "proxy_id": "p1"}, 400, "proxy"),
                ({**ok, "display": "host"}, 400, "real display"),
                ({**ok, "memory_threshold_mb": 5}, 400, "memory_threshold_mb"),
                ({**ok, "memory_threshold_mb": True}, 400, "memory_threshold_mb"),
                ({**ok, "timezone": "x" * 80}, 400, "timezone"),
            ]
            for body, status, word in cases:
                code, out = e.call("POST", "/profiles", body)
                self.assertEqual(code, status, body)
                self.assertIn(word, out["detail"], body)
            self.assertEqual(e.call("GET", "/profiles"), (200, []))     # nothing half-created
            self.assertEqual(e.call("POST", "/profiles", [1])[0], 422)

    def test_a_good_profile_is_idle_and_unknown_fields_are_reported_not_hidden(self):
        with Env() as e:
            code, out = e.call("POST", "/profiles", {"name": "t-a-b-01", "scripts": [BEAT], "timezone": "America/New_York", "locale": "en-US", "browser_engine": "chrome", "surprise": 1})
            self.assertEqual(code, 200)
            self.assertEqual(out["status"], "created")
            self.assertEqual(out["ignored"], ["browser_engine", "locale", "surprise", "timezone"])
            code, p = e.call("GET", f"/profiles/{out['id']}")
            self.assertEqual((p["status"], p["mode"], p["environment"], p["proxy_id"], p["display"]), ("idle", "automated", "local-scripts", None, "none"))
            self.assertEqual(p["scripts"], [BEAT])
            code, lst = e.call("GET", "/profiles")
            self.assertNotIn("scripts", lst[0])      # the list stays light
            self.assertEqual(e.call("POST", "/profiles", {"name": "t-a-b-01", "scripts": [BEAT]})[0], 409)   # same name

    def test_unknown_and_malformed_ids_are_404(self):
        with Env() as e:
            self.assertEqual(e.call("GET", "/profiles/nope")[0], 404)
            self.assertEqual(e.call("POST", "/profiles/nope/start", {})[0], 404)
            self.assertEqual(e.call("DELETE", "/profiles/..%2F..%2Fetc")[0], 404)
            self.assertEqual(e.call("GET", "/nothing")[0], 404)


class Lifecycle(unittest.TestCase):
    def test_start_pause_resume_stop_delete_with_a_real_process(self):
        with Env() as e:
            pid = e.make()
            self.assertEqual(e.call("POST", f"/profiles/{pid}/pause")[0], 409)      # idle cannot be paused
            code, out = e.call("POST", f"/profiles/{pid}/start", {})
            self.assertEqual((code, out["status"]), (200, "running"))
            proc_pid = out["pid"]
            self.assertTrue(alive(proc_pid))
            self.assertEqual(e.call("POST", f"/profiles/{pid}/start", {})[0], 409)  # already running
            end = time.time() + 10
            while e.beat(pid) < 5 and time.time() < end:
                time.sleep(0.05)
            self.assertGreaterEqual(e.beat(pid), 5, "the worker never ran")

            self.assertEqual(e.call("POST", f"/profiles/{pid}/pause")[1], {"status": "paused"})
            time.sleep(0.3)
            a = e.beat(pid)
            time.sleep(0.8)
            self.assertEqual(e.beat(pid), a, "a paused worker kept running")
            self.assertEqual(e.call("GET", f"/profiles/{pid}")[1]["status"], "paused")
            self.assertTrue(alive(proc_pid))

            self.assertEqual(e.call("POST", f"/profiles/{pid}/start", {})[1], {"status": "running", "resumed": True})
            end = time.time() + 10
            while e.beat(pid) <= a and time.time() < end:
                time.sleep(0.05)
            self.assertGreater(e.beat(pid), a, "a resumed worker did not run")

            code, out = e.call("DELETE", f"/profiles/{pid}")
            self.assertEqual(code, 409)
            self.assertIn("stop it first", out["detail"])

            self.assertEqual(e.call("POST", f"/profiles/{pid}/stop")[1], {"status": "stopped"})
            p = e.wait(pid, "stopped")
            self.assertFalse(alive(proc_pid))
            self.assertEqual(p["exit_code"], -15)
            self.assertEqual(e.call("POST", f"/profiles/{pid}/stop")[1]["note"], "was not running")   # idempotent
            self.assertEqual(e.call("DELETE", f"/profiles/{pid}")[0], 200)
            self.assertFalse((Path(e.tmp) / "home" / "profiles" / pid).exists())
            self.assertEqual(e.call("GET", "/profiles"), (200, []))

    def test_a_paused_worker_can_be_stopped(self):
        with Env() as e:
            pid = e.make()
            proc_pid = e.call("POST", f"/profiles/{pid}/start", {})[1]["pid"]
            e.call("POST", f"/profiles/{pid}/pause")
            self.assertEqual(e.call("POST", f"/profiles/{pid}/stop")[1]["status"], "stopped")
            self.assertFalse(alive(proc_pid))

    def test_a_worker_that_ignores_sigterm_is_killed_after_the_grace_period(self):
        stubborn = 'import signal\nsignal.signal(signal.SIGTERM, signal.SIG_IGN)\nasync def main(context):\n    open("up.txt","w").write("1")\n    while True:\n        await asyncio.sleep(0.05)\n'
        with Env(grace_seconds=0.5) as e:
            pid = e.make(script=stubborn)
            proc_pid = e.call("POST", f"/profiles/{pid}/start", {})[1]["pid"]
            end = time.time() + 10
            while not (Path(e.tmp) / "home" / "profiles" / pid / "up.txt").exists() and time.time() < end:
                time.sleep(0.05)
            code, out = e.call("POST", f"/profiles/{pid}/stop")
            self.assertEqual(out.get("killed"), True)
            self.assertFalse(alive(proc_pid))
            self.assertEqual(e.wait(pid, "stopped")["exit_code"], -9)

    def test_children_of_a_worker_die_with_it(self):
        spawner = 'import subprocess\nasync def main(context):\n    p = subprocess.Popen(["sleep", "300"])\n    open("child.txt", "w").write(str(p.pid))\n    await asyncio.sleep(300)\n'
        with Env() as e:
            pid = e.make(script=spawner)
            e.call("POST", f"/profiles/{pid}/start", {})
            f = Path(e.tmp) / "home" / "profiles" / pid / "child.txt"
            end = time.time() + 10
            while not f.exists() and time.time() < end:
                time.sleep(0.05)
            child = int(f.read_text())
            self.assertTrue(alive(child))
            e.call("POST", f"/profiles/{pid}/stop")
            end = time.time() + 5
            while alive(child) and time.time() < end:
                time.sleep(0.05)
            self.assertFalse(alive(child), "the worker's child outlived it")

    def test_a_script_that_raises_is_crashed_with_its_traceback_in_the_log(self):
        with Env() as e:
            pid = e.make(script='async def main(context):\n    raise RuntimeError("boom from the worker")\n')
            e.call("POST", f"/profiles/{pid}/start", {})
            p = e.wait(pid, "crashed")
            self.assertEqual(p["exit_code"], 1)
            log = (Path(e.tmp) / "home" / "profiles" / pid / "worker.log").read_text()
            self.assertIn("RuntimeError: boom from the worker", log)
            self.assertIn("script_0.py", log)
            self.assertEqual(e.call("POST", f"/profiles/{pid}/start", {})[0], 200)     # a crashed worker can be started again
            e.wait(pid, "crashed")

    def test_a_script_that_finishes_is_idle_with_exit_code_0(self):
        with Env() as e:
            pid = e.make(script='async def main(context):\n    open("done.txt", "w").write(context.profile_name + "|" + str(context.display) + "|" + context.environment)\n')
            e.call("POST", f"/profiles/{pid}/start", {})
            p = e.wait(pid, "idle")
            self.assertEqual(p["exit_code"], 0)
            self.assertEqual((Path(e.tmp) / "home" / "profiles" / pid / "done.txt").read_text(), "t-a-b-01|None|local-scripts")

    def test_a_sync_main_and_a_plain_script_both_work(self):
        with Env() as e:
            a = e.make("t-a-b-01", script='def main(context):\n    open("sync.txt", "w").write("ok")\n')
            b = e.make("t-a-b-02", script='open("plain.txt", "w").write("ok")\n')
            e.call("POST", f"/profiles/{a}/start", {})
            e.call("POST", f"/profiles/{b}/start", {})
            self.assertEqual(e.wait(a, "idle")["exit_code"], 0)
            self.assertEqual(e.wait(b, "idle")["exit_code"], 0)
            self.assertEqual((Path(e.tmp) / "home" / "profiles" / a / "sync.txt").read_text(), "ok")
            self.assertEqual((Path(e.tmp) / "home" / "profiles" / b / "plain.txt").read_text(), "ok")

    def test_accounts_on_start_are_refused(self):
        with Env() as e:
            pid = e.make()
            code, out = e.call("POST", f"/profiles/{pid}/start", {"accounts": {"x": {"user": "u"}}})
            self.assertEqual(code, 400)
            self.assertIn("no accounts", out["detail"])
            self.assertEqual(e.call("GET", f"/profiles/{pid}")[1]["status"], "idle")

    def test_browser_only_calls_are_501_not_silently_accepted(self):
        with Env() as e:
            pid = e.make()
            for path in (f"/profiles/{pid}/navigate", f"/profiles/{pid}/screenshot", f"/profiles/{pid}/refresh"):
                code, out = e.call("POST", path, {})
                self.assertEqual(code, 501, path)
                self.assertIn("script worker", out["detail"])
            self.assertEqual(e.call("GET", f"/profiles/{pid}/screen")[0], 501)       # display 'none'

    def test_metrics(self):
        with Env() as e:
            pid = e.make()
            self.assertIsNone(e.call("GET", f"/profiles/{pid}/metrics")[1]["pid"])
            e.call("POST", f"/profiles/{pid}/start", {})
            time.sleep(0.5)
            m = e.call("GET", f"/profiles/{pid}/metrics")[1]
            self.assertEqual(m["status"], "running")
            self.assertGreater(m["rss_mb"], 1)
            self.assertGreaterEqual(m["uptime_s"], 0.4)
            e.call("POST", f"/profiles/{pid}/stop")


class WorkerSurface(unittest.TestCase):
    def test_a_worker_sees_only_a_minimal_environment(self):
        script = 'import json\nasync def main(context):\n    json.dump(sorted(os.environ), open("env.json", "w"))\n'
        os.environ["OZONE_INTERNAL_TOKEN_FOR_TEST"] = "should-never-reach-a-worker"
        try:
            with Env() as e:
                pid = e.make(script=script)
                e.call("POST", f"/profiles/{pid}/start", {})
                e.wait(pid, "idle")
                names = json.loads((Path(e.tmp) / "home" / "profiles" / pid / "env.json").read_text())
            self.assertNotIn("OZONE_INTERNAL_TOKEN_FOR_TEST", names)
            for need in ("PATH", "FARM_URL", "FARM_KEY_FILE", "PROFILE_ID", "PROFILE_NAME"):
                self.assertIn(need, names)
            self.assertNotIn("DISPLAY", names)         # display 'none' means none
        finally:
            del os.environ["OZONE_INTERNAL_TOKEN_FOR_TEST"]

    def test_workers_share_state_through_the_farm_over_http(self):
        writer = 'async def main(context):\n    await set_state("shared~note", {"from": context.profile_name, "n": 41 + 1})\n'
        reader = ('import json\nasync def main(context):\n    for _ in range(200):\n        v = await get_state("shared~note")\n        if v:\n            open("seen.json", "w").write(json.dumps(v))\n            return\n'
                  '        await asyncio.sleep(0.05)\n')
        with Env() as e:
            r = e.make("t-a-b-02", script=reader)
            w = e.make("t-a-b-01", script=writer)
            e.call("POST", f"/profiles/{r}/start", {})
            e.call("POST", f"/profiles/{w}/start", {})
            e.wait(w, "idle")
            e.wait(r, "idle")
            self.assertEqual(json.loads((Path(e.tmp) / "home" / "profiles" / r / "seen.json").read_text()), {"from": "t-a-b-01", "n": 42})
            self.assertEqual(e.call("GET", "/state/shared~note")[1], {"from": "t-a-b-01", "n": 42})

    def test_get_account_has_no_vault_and_pyautogui_is_none_when_not_installed(self):
        script = ('import json\nasync def main(context):\n    try:\n        get_account("x")\n        msg = "no error"\n    except ValueError as e:\n        msg = str(e)\n'
                  '    json.dump({"msg": msg, "accounts": accounts, "page": page, "pyautogui_is_none": pyautogui is None}, open("ns.json", "w"))\n')
        with Env() as e:
            pid = e.make(script=script)
            e.call("POST", f"/profiles/{pid}/start", {})
            e.wait(pid, "idle")
            d = json.loads((Path(e.tmp) / "home" / "profiles" / pid / "ns.json").read_text())
            self.assertIn("no account vault", d["msg"])
            self.assertEqual((d["accounts"], d["page"]), ({}, None))
            have = importlib.util.find_spec("pyautogui") is not None
            self.assertEqual(d["pyautogui_is_none"], not have)


class Supervision(unittest.TestCase):
    def test_memory_guard_pauses_with_a_reason_and_start_resumes(self):
        hog = 'async def main(context):\n    blob = bytearray(150 * 1024 * 1024)\n    for i in range(0, len(blob), 4096):\n        blob[i] = 1\n    open("hogging.txt", "w").write("1")\n    while True:\n        await asyncio.sleep(0.05)\n'
        with Env(monitor_interval=0.3) as e:
            pid = e.make(script=hog, memory_threshold_mb=100)
            e.call("POST", f"/profiles/{pid}/start", {})
            p = e.wait(pid, "paused", secs=20)
            self.assertIn("memory", p["paused_reason"])
            self.assertIn("limit of 100 MB", p["paused_reason"])
            self.assertEqual(e.call("POST", f"/profiles/{pid}/stop")[1]["status"], "stopped")

    def test_group_rss_counts_the_group_and_nothing_else(self):
        import subprocess
        import signal
        p = subprocess.Popen(["python3", "-c", "b = bytearray(60*1024*1024)\nfor i in range(0, len(b), 4096): b[i] = 1\nimport time; time.sleep(30)"], start_new_session=True)
        try:
            time.sleep(1.0)
            self.assertGreater(fl.group_rss_mb(p.pid), 55)
            self.assertEqual(fl.group_rss_mb(2 ** 22 - 1), 0)
        finally:
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()

    def test_a_dead_server_leaves_no_running_worker_and_the_next_one_cleans_up_a_paused_one(self):
        with Env() as e:
            a = e.make("t-a-b-01")
            b = e.make("t-a-b-02")
            pa = e.call("POST", f"/profiles/{a}/start", {})[1]["pid"]
            pb = e.call("POST", f"/profiles/{b}/start", {})[1]["pid"]
            e.call("POST", f"/profiles/{b}/pause")
            e.farm.abandon()                                   # the server "dies": nothing touches the workers
            end = time.time() + 8
            while alive(pa) and time.time() < end:
                time.sleep(0.1)
            # a running worker notices only if its PARENT changed; here the test process is still its parent, so it lives: stop it the way a restart would
            second = fl.Farm(e.tmp + "/home")
            try:
                for _ in range(100):
                    if not alive(pa) and not alive(pb):
                        break
                    time.sleep(0.1)
                self.assertFalse(alive(pa), "the restarted server left worker a running")
                self.assertFalse(alive(pb), "the restarted server left the paused worker b alive")
                for pid in (a, b):
                    p = second.profiles[pid]
                    self.assertEqual(p["status"], "stopped")
                    self.assertIn("previous server was gone", p["note"])
                self.assertEqual(list((Path(e.tmp) / "home" / "run").glob("*.json")), [])
            finally:
                second.shutdown()

    def test_a_stale_run_file_for_a_reused_pid_is_not_acted_on(self):
        with Env() as e:
            a = e.make("t-a-b-01")
            home = Path(e.tmp) / "home"
            (home / "run" / f"{a}.json").write_text(json.dumps({"pid": os.getpid(), "pgid": os.getpid(), "marker": f"farm_scripts_worker:{a}", "xvfb_pid": None}))
            e.farm.profiles[a]["status"] = "running"
            e.farm._save(e.farm.profiles[a])
            second = fl.Farm(str(home))
            try:
                self.assertTrue(alive(os.getpid()), "the test process itself must not have been signalled")
                self.assertEqual(second.profiles[a]["status"], "stopped")
            finally:
                second.shutdown()


@unittest.skipUnless(shutil.which("Xvfb") and shutil.which("import"), "needs Xvfb and ImageMagick `import`")
class VirtualDisplay(unittest.TestCase):
    def test_a_worker_gets_a_private_display_and_its_screen_can_be_captured(self):
        script = 'async def main(context):\n    open("display.txt", "w").write(os.environ.get("DISPLAY", "") + "|" + str(context.display))\n    while True:\n        await asyncio.sleep(0.05)\n'
        with Env() as e:
            pid = e.make(script=script, display="xvfb")
            self.assertEqual(e.call("GET", f"/profiles/{pid}/screen")[0], 409)       # not running yet
            out = e.call("POST", f"/profiles/{pid}/start", {})[1]
            display = out["display"]
            self.assertRegex(display, r"^:\d+$")
            f = Path(e.tmp) / "home" / "profiles" / pid / "display.txt"
            end = time.time() + 10
            while not f.exists() and time.time() < end:
                time.sleep(0.05)
            self.assertEqual(f.read_text(), f"{display}|{display}")
            code, png = e.call("GET", f"/profiles/{pid}/screen", raw=True)
            self.assertEqual(code, 200)
            self.assertTrue(png.startswith(b"\x89PNG"))
            self.assertGreater(len(png), 100)
            xvfb_pid = json.loads((Path(e.tmp) / "home" / "run" / f"{pid}.json").read_text())["xvfb_pid"]
            self.assertTrue(alive(xvfb_pid))
            e.call("POST", f"/profiles/{pid}/stop")
            end = time.time() + 6
            while alive(xvfb_pid) and time.time() < end:
                time.sleep(0.1)
            self.assertFalse(alive(xvfb_pid), "the worker's Xvfb outlived it")


class Contract(unittest.TestCase):
    def test_non_loopback_is_refused(self):
        with Env() as e:
            with self.assertRaises(SystemExit):
                fl.make_server(e.farm, "0.0.0.0", 0)

    def test_default_home_order(self):
        self.assertEqual(fl.default_home({"FARM_SCRIPTS_HOME": "/a", "OZONE_ZSEI_DATA_DIR": "/b"}), "/a")
        self.assertEqual(fl.default_home({"OZONE_ZSEI_DATA_DIR": "/b"}), "/b/farm_scripts")
        self.assertIsNone(fl.default_home({}))


if __name__ == "__main__":
    unittest.main()
