"""farm_scripts_worker: the process one LOCAL SCRIPT worker runs in. Started by farm_scripts.py, never by hand:
    python3 -I -u farm_scripts_worker.py farm_scripts_worker:<profile id>        (working directory = the worker's folder, which holds profile.json and script_<n>.py)

It does what Browser-Farm's script runner does, minus the browser: it executes the worker's scripts, in order, in a namespace that carries
    get_state(key) / set_state(key, value)    the farm's shared state (async, over HTTP to the farm that started this worker; values are JSON objects; a missing key reads as {})
    asyncio, os, random                       the same standard modules the farm hands its scripts
    pyautogui                                 the module when it is installed in this Python, else None (a script that needs it says so itself)
    context                                   a small object: environment, profile_id, profile_name, display (the X display the worker was given, or None); no browser, so no page
    accounts / get_account                    empty: this environment has no account vault (workers start with no accounts, by doctrine)
and then awaits main(context) if the script defines it. Exit code 0 = the scripts finished (the farm records the worker as idle); an exception prints its traceback to the worker's log and exits 1 (crashed).
If the farm that started it disappears, this process notices within about two seconds and exits, so a crashed farm never leaves workers running. Standard library only.
"""
import asyncio
import json
import os
import random
import sys
import threading
import time
import traceback
import urllib.parse
import urllib.request

FARM_URL = os.environ.get("FARM_URL", "")
KEY_FILE = os.environ.get("FARM_KEY_FILE", "")


def _key():
    try:
        with open(KEY_FILE, encoding="utf-8") as f:
            return f.read().strip()
    except Exception:
        return ""


def _call(method, path, body=None):
    data = None if body is None else json.dumps(body).encode("utf-8")
    req = urllib.request.Request(FARM_URL + path, data=data, method=method, headers={"Content-Type": "application/json", "X-API-Key": _key()})
    with urllib.request.urlopen(req, timeout=20) as r:
        raw = r.read().decode("utf-8", "replace")
    return json.loads(raw) if raw.strip() else {}


def _quote(key):
    return urllib.parse.quote(str(key), safe="~")


async def get_state(key):
    """The farm's shared value for `key`, or {} when absent. A failed call is logged and reads as {} (the farm's own script runner does the same)."""
    try:
        return await asyncio.to_thread(_call, "GET", "/state/" + _quote(key))
    except Exception as e:
        print(f"get_state({key!r}) failed: {e}", file=sys.stderr, flush=True)
        return {}


async def set_state(key, value):
    try:
        return await asyncio.to_thread(_call, "POST", "/state/" + _quote(key), value)
    except Exception as e:
        print(f"set_state({key!r}) failed: {e}", file=sys.stderr, flush=True)
        return {"error": str(e)}


def get_account(account_id):
    raise ValueError(f"Account {account_id} not found: the local script environment has no account vault (workers start with no accounts)")


class Context:
    environment = "local-scripts"

    def __init__(self, profile):
        self.profile_id = profile.get("id")
        self.profile_name = profile.get("name")
        self.display = os.environ.get("DISPLAY") or None
        self.pages = []   # no browser: scripts written for a browser worker see an empty page list, not an AttributeError

    def __repr__(self):
        return f"Context(environment={self.environment!r}, profile_name={self.profile_name!r}, display={self.display!r})"


def _watch_parent(ppid):
    while True:
        time.sleep(2)
        if os.getppid() != ppid:
            os._exit(0)


async def run(folder):
    with open(os.path.join(folder, "profile.json"), encoding="utf-8") as f:
        profile = json.load(f)
    n = len(profile.get("scripts") or [])
    try:
        import pyautogui
    except BaseException:   # no module, or no DISPLAY to import it against
        pyautogui = None
    ctx = Context(profile)
    for i in range(n):
        path = os.path.abspath(os.path.join(folder, f"script_{i}.py"))
        with open(path, encoding="utf-8") as f:
            source = f.read()
        ns = {"__name__": "__main__", "__file__": path, "context": ctx, "page": None, "accounts": {}, "get_account": get_account, "get_state": get_state, "set_state": set_state,
              "pyautogui": pyautogui, "asyncio": asyncio, "os": os, "random": random}
        exec(compile(source, path, "exec"), ns)
        main = ns.get("main")
        if callable(main):
            out = main(ctx)
            if asyncio.iscoroutine(out):
                await out
        print(f"script {i + 1}/{n} finished", flush=True)


def main(argv):
    if len(argv) < 2 or not argv[1].startswith("farm_scripts_worker:"):
        print("not meant to be run by hand: farm_scripts.py starts it", file=sys.stderr)
        return 2
    threading.Thread(target=_watch_parent, args=(os.getppid(),), daemon=True).start()
    try:
        asyncio.run(run(os.getcwd()))
    except SystemExit as e:
        return int(e.code or 0) if isinstance(e.code, int) or e.code is None else 1
    except BaseException:
        traceback.print_exc()
        sys.stderr.flush()
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
