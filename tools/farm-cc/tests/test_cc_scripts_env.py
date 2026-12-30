"""The REAL Command Center (cc_projects.py, run by cc_run.py) driving the REAL local script environment (farm_scripts.py): no mock of either side. Real HTTP on a loopback port, real worker processes.
It proves the claim "the Command Center handles more than one kind of farm": the same cc_projects.py code that runs inside Browser-Farm provisions, starts, pauses, stops, replaces and deletes script workers here,
over the standard-library HTTP path (this Python has no aiohttp), through both command channels (the farm's shared-state key and the same-machine file channel).
    python3 -B -I -m unittest discover -s tools/farm-cc/tests -p 'test_*.py'
Written 2026-12-30. Not covered here, and said so: Browser-Farm itself (its live Command Center was pinged and listed through the forwarding stub on 2026-12-30, by hand), and pyautogui (not installed here).
"""
import asyncio
import importlib.util
import json
import os
import shutil
import tempfile
import threading
import time
import unittest
from pathlib import Path

_CC = Path(__file__).resolve().parents[1]


def _load(name, alias=None):
    spec = importlib.util.spec_from_file_location(alias or name, str(_CC / f"{name}.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


fl = _load("farm_scripts")
run = _load("cc_run")

TEMPLATE = '''"""a demo project's worker bootstrap"""
PROFILE = "demo-main-x-01"
DEMO_ROOT = "/old/root"


async def main(context):
    n = 0
    while True:
        n += 1
        open("beat.txt", "w").write(f"{PROFILE}|{DEMO_ROOT}|{n}")
        await asyncio.sleep(0.05)
'''


class CommandCenterOverLocalEnv(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.mkdtemp(prefix="cc_local_env_")
        cls.home = Path(cls.tmp) / "home"
        cls.proj = Path(cls.tmp) / "project"
        (cls.proj / "scripts").mkdir(parents=True)
        (cls.proj / "scripts" / "demo_bootstrap.py").write_text(TEMPLATE)
        cls.farm = fl.Farm(str(cls.home), monitor_interval=0.3, grace_seconds=3.0)
        cls.srv = fl.make_server(cls.farm, "127.0.0.1", 0)
        cls.url = f"http://127.0.0.1:{cls.srv.server_address[1]}"
        cls.farm.url = cls.url
        threading.Thread(target=cls.srv.serve_forever, daemon=True).start()
        (cls.home / "projects.json").write_text(json.dumps({"projects": {"demo": {"root": str(cls.proj), "bootstrap": "scripts/demo_bootstrap.py", "root_var": "DEMO_ROOT", "max_workers": 3}}}))
        # the environment names cc_projects reads at import, exactly as cc_run sets them
        run.set_environment(cls.url, cls.home)
        get_state, set_state = run.make_state_functions(cls.url, str(cls.home / "api_key"))
        cls.get_state, cls.set_state = staticmethod(get_state), staticmethod(set_state)   # plain functions, as the farm hands them to a script (not bound to the test case)
        cls.cc = _load("cc_projects", "cc_projects_under_test")
        cls.cc.get_state, cls.cc.set_state = get_state, set_state

    @classmethod
    def tearDownClass(cls):
        cls.farm.shutdown()
        cls.srv.shutdown()
        cls.srv.server_close()
        shutil.rmtree(cls.tmp, ignore_errors=True)

    def cmd(self, type_, **args):
        return asyncio.run(self.cc._handle({"id": f"t-{time.time_ns()}", "type": type_, "args": args}))

    def wait_status(self, name, status, secs=15):
        end = time.time() + secs
        while time.time() < end:
            ws = {w["name"]: w for w in self.cmd("list_workers")["workers"]}
            if ws.get(name, {}).get("status") == status:
                return ws[name]
            time.sleep(0.1)
        raise AssertionError(f"{name} never became {status}: {ws}")

    def test_the_standard_library_path_is_the_one_in_use(self):
        with self.assertRaises(ImportError):
            import aiohttp  # noqa: F401  (this machine's Python has none: the test would otherwise prove the other path)

    def test_full_lifecycle_through_the_commands(self):
        name = "demo-main-x-01"
        self.assertEqual(self.cmd("ping"), {"pong": True})
        self.assertEqual(self.cmd("projects")["projects"]["demo"]["max_workers"], 3)
        self.assertEqual(self.cmd("list_workers")["workers"], [])

        made = self.cmd("provision_worker", profile=name)
        self.assertTrue(made["provisioned"])
        self.assertIsNone(made["proxy_id"])
        again = self.cmd("provision_worker", profile=name)          # idempotent
        self.assertEqual((again["provisioned"], again["exists"]), (False, True))
        w = self.wait_status(name, "idle")
        self.assertTrue(w["owned"])                                    # in this Command Center's ledger
        led = self.cmd("ledger")["owned"]
        self.assertEqual([(r["name"], r["scope"], r["created_by"]) for r in led], [(name, "demo", "command-center")])
        self.assertTrue((self.home / "state" / "owned_profiles.json").is_file(), "the ledger lives in THIS environment's home, not in another farm's")

        out = self.cmd("start_worker", profile=name)
        self.assertEqual(out["farm_said"]["status"], "running")
        self.wait_status(name, "running")
        beat = self.home / "profiles" / made["id"] / "beat.txt"
        end = time.time() + 10
        while not beat.exists() and time.time() < end:
            time.sleep(0.05)
        self.assertRegex(beat.read_text(), rf"^{name}\|{self.proj}\|\d+$")   # the template's PROFILE and root lines were set by render_bootstrap

        self.assertEqual(self.cmd("pause_worker", profile=name)["farm_said"]["status"], "paused")
        self.assertEqual(self.cmd("worker_status", profile=name)["worker"]["status"], "paused")
        self.assertEqual(self.cmd("start_worker", profile=name)["farm_said"].get("resumed"), True)

        with self.assertRaises(ValueError) as cm:                       # the Command Center's own rule: never while running
            self.cmd("delete_worker", profile=name, confirm=name)
        self.assertIn("stop it first", str(cm.exception))
        self.assertEqual(self.cmd("stop_worker", profile=name)["farm_said"]["status"], "stopped")
        self.wait_status(name, "stopped")

        with self.assertRaises(ValueError) as cm:                       # confirm must be the exact name
            self.cmd("delete_worker", profile=name, confirm="nope")
        self.assertIn("exact worker name", str(cm.exception))
        rep = self.cmd("replace_worker", profile=name, confirm=name)
        self.assertEqual(rep["replaced"], name)
        self.assertNotEqual(rep["old_id"], rep["new_id"])
        self.wait_status(name, "idle")
        self.assertEqual(self.cmd("stop_worker", profile=name)["farm_said"].get("note"), "was not running")
        self.assertEqual(self.cmd("delete_worker", profile=name, confirm=name)["deleted"]["name"], name)
        self.assertEqual(self.cmd("list_workers")["workers"], [])
        self.assertEqual(self.cmd("ledger")["owned"], [])

    def test_a_worker_of_an_unregistered_project_and_a_proxy_are_refused_by_the_right_side(self):
        with self.assertRaises(ValueError):
            self.cmd("provision_worker", profile="other-a-b-01")             # the Command Center refuses (no such project)
        with self.assertRaises(RuntimeError) as cm:                           # the ENVIRONMENT refuses a proxy, and the Command Center shows why
            self.cmd("provision_worker", profile="demo-main-x-02", proxy_id="p1")
        self.assertIn("proxy_id is refused", str(cm.exception))
        self.assertEqual(self.cmd("list_workers")["workers"], [])

    def test_the_worker_cap_is_enforced_and_hold_all_reaches_the_shared_state(self):
        for i in (1, 2, 3):
            self.cmd("provision_worker", profile=f"demo-main-x-0{i}")
        with self.assertRaises(RuntimeError) as cm:
            self.cmd("provision_worker", profile="demo-main-x-04")
        self.assertIn("cap is 3", str(cm.exception))
        self.cmd("hold_all", reason="test", project="demo")
        held = asyncio.run(self.get_state("demo~hold_all"))
        self.assertTrue(held["on"])
        self.assertEqual(held["reason"], "test")
        self.cmd("release_all", project="demo")
        self.assertFalse(asyncio.run(self.get_state("demo~hold_all"))["on"])
        for i in (1, 2, 3):
            self.cmd("delete_worker", profile=f"demo-main-x-0{i}", confirm=f"demo-main-x-0{i}")

    def test_screenshot_is_refused_clearly_for_a_worker_with_no_display(self):
        name = "demo-main-x-01"
        self.cmd("provision_worker", profile=name)
        self.cmd("start_worker", profile=name)
        self.wait_status(name, "running")
        with self.assertRaises(RuntimeError) as cm:
            self.cmd("screenshot", profile=name)
        self.assertIn("no virtual display", str(cm.exception))
        self.cmd("stop_worker", profile=name)
        self.wait_status(name, "stopped")
        self.cmd("delete_worker", profile=name, confirm=name)

    def test_both_command_channels_through_the_real_loop_step(self):
        """cc_run's own one_step: a command written to the farm's shared-state key, then one written to the same-machine file, each answered on BOTH result channels."""
        async def go():
            await self.set_state("ozone~commands~command-center", {"id": "k1", "type": "echo", "args": {"via": "state"}})
            last = await run.one_step(None, self.get_state, self.set_state)
            res = await self.get_state("ozone~results~command-center")
            return last, res
        last, res = asyncio.run(go())
        self.assertEqual(last, "k1")
        self.assertEqual((res["id"], res["ok"], res["output"]), ("k1", True, {"args": {"via": "state"}}))
        self.assertEqual(json.loads((self.home / "state" / "command-center_result.json").read_text())["id"], "k1")

        (self.home / "state").mkdir(exist_ok=True)
        (self.home / "state" / "command-center_command.json").write_text(json.dumps({"id": "k2", "type": "ping"}))
        last = asyncio.run(run.one_step("k1", self.get_state, self.set_state))
        self.assertEqual(last, "k2")
        self.assertEqual(json.loads((self.home / "state" / "command-center_result.json").read_text())["output"], {"pong": True})
        self.assertFalse((self.home / "state" / "command-center_command.json").exists(), "a file command is consumed once")

        asyncio.run(self.set_state("ozone~commands~command-center", {"id": "k3", "type": "no_such_command"}))
        asyncio.run(run.one_step("k2", self.get_state, self.set_state))
        bad = asyncio.run(self.get_state("ozone~results~command-center"))
        self.assertEqual((bad["id"], bad["ok"]), ("k3", False))
        self.assertIn("unknown command type", bad["error"])


class RunnerArguments(unittest.TestCase):
    def test_a_remote_farm_is_refused_without_the_flag_and_a_missing_key_says_so(self):
        with self.assertRaises(SystemExit) as cm:
            run.main(["--url", "http://example.org:8080", "--home", "/tmp", "--once"])
        self.assertIn("this machine only", str(cm.exception))
        d = tempfile.mkdtemp()
        try:
            with self.assertRaises(SystemExit) as cm:
                run.main(["--url", "http://127.0.0.1:1", "--home", d, "--once"])
            self.assertIn("api_key not found", str(cm.exception))
        finally:
            shutil.rmtree(d, ignore_errors=True)

    def test_an_unreachable_farm_is_reported_not_a_dead_loop(self):
        d = tempfile.mkdtemp()
        try:
            Path(d, "api_key").write_text("k\n")
            os.environ.pop("FX_FARM_URL", None)
            # --once against a closed port: the step fails, the runner reports it on stderr (it cannot reach the farm to write the result) and returns instead of raising
            asyncio.run(run.run("http://127.0.0.1:1", d, 0.01, True))
        finally:
            shutil.rmtree(d, ignore_errors=True)


if __name__ == "__main__":
    unittest.main()
