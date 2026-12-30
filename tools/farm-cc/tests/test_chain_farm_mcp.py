"""The whole native chain EXCEPT the Ozone host, with every part real: farm-mcp (a real `node tools/farm-mcp/server.mjs`) addressing the script environment (farm_scripts.py) as a SECOND farm
(`server: "scripts"`), the real Command Center (cc_run.one_step over cc_projects.py) consuming what farm_command wrote, a real worker process, and farm_result reading the answer back.
    operator prompt -> host -> farm-mcp  -- farm_command -->  state key  -- Command Center -->  environment API -> worker  -- farm_result -->  host
This test stands in for the host with its own HTTP calls carrying a random TEST token (the guard on farm-mcp stays ON; the host's real token is never read or sent).
What it cannot show: the host's own gates and review on the way in (that is the walk). Skipped when `node` is missing.
    python3 -B -I -m unittest discover -s tools/farm-cc/tests -p 'test_*.py'
Written 2026-12-30.
"""
import asyncio
import importlib.util
import json
import os
import secrets
import shutil
import socket
import subprocess
import tempfile
import threading
import time
import unittest
import urllib.request
from pathlib import Path

_CC = Path(__file__).resolve().parents[1]
_REPO = _CC.parents[1]


def _load(name, alias=None):
    spec = importlib.util.spec_from_file_location(alias or name, str(_CC / f"{name}.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


fs = _load("farm_scripts")
run = _load("cc_run")

TEMPLATE = '''PROFILE = "demo-main-x-01"
DEMO_ROOT = "/old/root"


async def main(context):
    n = 0
    while True:
        n += 1
        open("beat.txt", "w").write(str(n))
        await asyncio.sleep(0.05)
'''


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


@unittest.skipUnless(shutil.which("node"), "needs node")
class FarmMcpToScriptEnvironment(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = Path(tempfile.mkdtemp(prefix="chain_"))
        cls.home = cls.tmp / "home"
        proj = cls.tmp / "project"
        (proj / "scripts").mkdir(parents=True)
        (proj / "scripts" / "demo_bootstrap.py").write_text(TEMPLATE)
        cls.farm = fs.Farm(str(cls.home), monitor_interval=0.3, grace_seconds=3.0)
        cls.srv = fs.make_server(cls.farm, "127.0.0.1", 0)
        cls.url = f"http://127.0.0.1:{cls.srv.server_address[1]}"
        cls.farm.url = cls.url
        threading.Thread(target=cls.srv.serve_forever, daemon=True).start()
        (cls.home / "projects.json").write_text(json.dumps({"projects": {"demo": {"root": str(proj), "bootstrap": "scripts/demo_bootstrap.py", "root_var": "DEMO_ROOT", "max_workers": 3}}}))
        run.set_environment(cls.url, cls.home)
        cls.get_state, cls.set_state = (staticmethod(f) for f in run.make_state_functions(cls.url, str(cls.home / "api_key")))

        # farm-mcp: its farm list names ONLY the script environment, under the name "scripts" (as a host-started one would via tool_settings farms, here via the servers file)
        servers = cls.tmp / "servers.json"
        servers.write_text(json.dumps({"scripts": {"url": cls.url, "api_key_file": str(cls.home / "api_key")}}))
        cls.token = "chain_" + secrets.token_hex(16)
        cls.port = free_port()
        env = {**os.environ, "OZONE_FARM_PORT": str(cls.port), "OZONE_FARM_SERVERS_FILE": str(servers), "OZONE_INTERNAL_TOKEN": cls.token}
        for k in ("OZONE_FARM_URL", "OZONE_FARM_API_KEY_FILE", "OZONE_FARM_API_KEY", "OZONE_ZSEI_DATA_DIR", "OZONE_FARM_READONLY"):
            env.pop(k, None)
        cls.mcp = subprocess.Popen(["node", str(_REPO / "tools" / "farm-mcp" / "server.mjs")], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        end = time.time() + 15
        while time.time() < end:
            try:
                socket.create_connection(("127.0.0.1", cls.port), timeout=0.5).close()
                break
            except OSError:
                time.sleep(0.1)
        else:
            raise RuntimeError("farm-mcp did not start")

    @classmethod
    def tearDownClass(cls):
        cls.mcp.terminate()
        try:
            cls.mcp.wait(timeout=5)
        except subprocess.TimeoutExpired:
            cls.mcp.kill()
        cls.farm.shutdown()
        cls.srv.shutdown()
        cls.srv.server_close()
        shutil.rmtree(cls.tmp, ignore_errors=True)

    def call(self, tool, **inp):
        req = urllib.request.Request(f"http://127.0.0.1:{self.port}/call", data=json.dumps({"tool": tool, "agent": "chain-test", "input": inp}).encode(), method="POST",
                                     headers={"x-oz-internal": self.token, "content-type": "application/json"})
        with urllib.request.urlopen(req, timeout=30) as r:
            out = json.loads(r.read())
        return out

    def step(self, last):
        return asyncio.run(run.one_step(last, self.get_state, self.set_state))

    def command(self, last, type_, **args):
        issued = self.call("farm_command", server="scripts", target="command-center", type=type_, args=args)
        self.assertTrue(issued["success"], issued)
        cmd_id = issued["output"]["issued"]["id"]
        new_last = self.step(last)
        self.assertEqual(new_last, cmd_id, "the Command Center did not take the command")
        res = self.call("farm_result", server="scripts", target="command-center")
        self.assertTrue(res["success"], res)
        return new_last, res["output"]["untrusted_farm_data"]["result"]

    def test_the_whole_chain(self):
        # 1. farm-mcp reaches the script environment as a farm
        st = self.call("farm_status")
        self.assertTrue(st["success"], st)
        scripts = st["output"]["farms"]["scripts"]
        self.assertTrue(scripts["reachable"])
        self.assertEqual(scripts["health"]["environment"], "local-scripts")
        self.assertNotIn((self.home / "api_key").read_text().strip(), json.dumps(st), "the environment's key must never be returned")

        # 2. a command goes in through farm-mcp, the Command Center takes it, farm_result shows the answer
        last, res = self.command(None, "ping")
        self.assertEqual((res["ok"], res["output"]), (True, {"pong": True}))
        last, res = self.command(last, "provision_worker", profile="demo-main-x-01")
        self.assertTrue(res["ok"], res)
        self.assertTrue(res["output"]["provisioned"])

        # 3. the worker is visible through farm-mcp's own read tools, then started through the Command Center
        profs = self.call("farm_profiles", server="scripts")["output"]["untrusted_farm_data"]["profiles"]
        self.assertEqual([(p["name"], p["status"]) for p in profs], [("demo-main-x-01", "idle")])
        pid = profs[0]["id"]
        last, res = self.command(last, "start_worker", profile="demo-main-x-01")
        self.assertTrue(res["ok"], res)
        end = time.time() + 15
        beat = self.home / "profiles" / pid / "beat.txt"
        while not beat.exists() and time.time() < end:
            time.sleep(0.05)
        self.assertTrue(beat.exists(), "the worker the Command Center started never ran")

        # 4. farm-mcp's own lifecycle tools act on the same environment
        self.assertTrue(self.call("farm_profile_pause", server="scripts", profile_id=pid)["success"])
        self.assertEqual(self.call("farm_profile", server="scripts", profile_id=pid)["output"]["untrusted_farm_data"]["status"], "paused")
        self.assertTrue(self.call("farm_profile_start", server="scripts", profile_id=pid)["success"])
        self.assertTrue(self.call("farm_profile_stop", server="scripts", profile_id=pid)["success"])
        end = time.time() + 10
        while time.time() < end:
            if self.call("farm_profile", server="scripts", profile_id=pid)["output"]["untrusted_farm_data"]["status"] == "stopped":
                break
            time.sleep(0.1)
        self.assertEqual(self.call("farm_profile", server="scripts", profile_id=pid)["output"]["untrusted_farm_data"]["status"], "stopped")

        # 5. the ownership rules still apply: delete needs the exact name, then it is gone
        last, res = self.command(last, "delete_worker", profile="demo-main-x-01", confirm="wrong")
        self.assertFalse(res["ok"])
        self.assertIn("exact worker name", res["error"])
        last, res = self.command(last, "delete_worker", profile="demo-main-x-01", confirm="demo-main-x-01")
        self.assertTrue(res["ok"], res)
        self.assertEqual(self.call("farm_profiles", server="scripts")["output"]["untrusted_farm_data"]["profiles"], [])

    def test_browser_only_tools_say_so_and_the_guard_still_refuses_without_the_token(self):
        pid = self.farm.create({"name": "demo-main-x-02", "scripts": ["pass"]})["id"]
        nav = self.call("farm_screenshot", server="scripts", profile_id=pid)
        self.assertFalse(nav["success"])
        self.assertIn("script worker", nav["error"])
        req = urllib.request.Request(f"http://127.0.0.1:{self.port}/call", data=json.dumps({"tool": "farm_status", "input": {}}).encode(), method="POST")
        with self.assertRaises(urllib.error.HTTPError) as cm:
            urllib.request.urlopen(req, timeout=10)
        self.assertEqual(cm.exception.code, 401)
        self.farm.delete(pid)


if __name__ == "__main__":
    unittest.main()
