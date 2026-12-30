"""cc_run: run the Command Center OUTSIDE a Browser-Farm, against any farm environment that speaks the farm's HTTP contract.

Inside Browser-Farm the Command Center is a profile whose thin loader (cc_loader.py) re-reads cc_projects.py every loop and hands it get_state / set_state / asyncio. This is the same loop as an ordinary process, for an
environment that has no such profile: tools/farm-cc/farm_scripts.py (workers that are scripts: pyautogui, xdotool, ...), or any farm you point it at.

    python3 -I tools/farm-cc/cc_run.py --url http://127.0.0.1:8090 --home <farm_scripts home>            run until stopped
    python3 -I tools/farm-cc/cc_run.py --url ... --home ... --once                                     take at most one command, run it, exit (diagnostics)

--home is the environment's folder: it holds api_key (the key is read per call, never printed), projects.json (this environment's own project registry), ledger and the same-machine file channel
(<home>/state/command-center_command.json -> command-center_result.json), so two environments never share a registry or a ledger. Commands arrive through the farm's shared state key
ozone~commands~command-center (what farm-mcp's farm_command writes) or the file channel; the command set is the one at the top of cc_projects.py. Loopback only unless --allow-remote.
Like the loader it re-reads cc_projects.py on every loop, so editing that file changes the running Command Center with no restart. Standard library only (cc_projects falls back from aiohttp to urllib).
"""
import argparse
import asyncio
import json
import os
import sys
import urllib.parse
import urllib.request
from pathlib import Path
from urllib.parse import urlparse

HERE = Path(__file__).resolve().parent
CMD_RESULT_KEY = "ozone~results~command-center"


def make_state_functions(url, key_file):
    """(get_state, set_state): the farm's shared state over HTTP, as the farm hands them to a script. A missing key reads as {}; a failed call is raised (the Command Center's loop reports it)."""
    def call(method, key, body=None):
        try:
            with open(key_file, encoding="utf-8") as f:
                api_key = f.read().strip()
        except OSError:
            api_key = ""
        data = None if body is None else json.dumps(body).encode("utf-8")
        req = urllib.request.Request(url + "/state/" + urllib.parse.quote(str(key), safe="~"), data=data, method=method, headers={"Content-Type": "application/json", "X-API-Key": api_key})
        with urllib.request.urlopen(req, timeout=20) as r:
            raw = r.read().decode("utf-8", "replace")
        return json.loads(raw) if raw.strip() else {}

    async def get_state(key):
        return await asyncio.to_thread(call, "GET", key)

    async def set_state(key, value):
        return await asyncio.to_thread(call, "POST", key, value)

    return get_state, set_state


def set_environment(url, home):
    """The names cc_projects.py reads when it is executed (FARM_URL, KIT_HOME, the key file), set before every execution."""
    os.environ["FX_FARM_URL"] = url
    os.environ["FARM_KIT_HOME"] = str(home)
    os.environ["FX_FARM_KEY_FILE"] = str(Path(home) / "api_key")
    os.environ.setdefault("FARM_KIT_DIR", str(HERE.parent / "browser-farm-kit"))   # where the worker-side kit modules (rhythm, ...) live


async def one_step(last_id, get_state, set_state):
    path = HERE / "cc_projects.py"
    ns = {"__name__": "cc_projects_live", "__file__": str(path), "asyncio": asyncio, "get_state": get_state, "set_state": set_state}
    exec(compile(path.read_text(encoding="utf-8"), "cc_projects.py", "exec"), ns)
    return await ns["step"](last_id)


async def run(url, home, interval, once):
    set_environment(url, home)
    get_state, set_state = make_state_functions(url, str(Path(home) / "api_key"))
    last_id = None
    while True:
        try:
            last_id = await one_step(last_id, get_state, set_state)
        except Exception as e:   # a broken file on disk, or an unreachable farm, must be visible, never a dead loop
            try:
                await set_state(CMD_RESULT_KEY, {"ok": False, "error": "cc_run: " + str(e)[:250], "type": "runner"})
            except Exception:
                print("cc_run: " + str(e)[:250], file=sys.stderr, flush=True)
            if once:
                return last_id
            await asyncio.sleep(10)
        if once:
            return last_id
        await asyncio.sleep(interval)


def main(argv=None):
    ap = argparse.ArgumentParser(description="the Command Center as its own process")
    ap.add_argument("--url", required=True, help="the farm environment, e.g. http://127.0.0.1:8090")
    ap.add_argument("--home", required=True, help="the environment's folder (api_key, projects.json, ledger, state/)")
    ap.add_argument("--interval", type=float, default=2.0)
    ap.add_argument("--once", action="store_true")
    ap.add_argument("--allow-remote", action="store_true", help="permit a non-loopback farm (then you answer for its open API)")
    a = ap.parse_args(argv)
    host = urlparse(a.url).hostname or ""
    if host not in ("127.0.0.1", "localhost", "::1") and not a.allow_remote:
        raise SystemExit(f"refusing {a.url}: the Command Center drives a farm on this machine only (--allow-remote overrides)")
    if not (Path(a.home) / "api_key").is_file():
        raise SystemExit(f"{a.home}/api_key not found: start the environment first (it creates its key), or point --home at it")
    try:
        asyncio.run(run(a.url.rstrip("/"), a.home, a.interval, a.once))
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
