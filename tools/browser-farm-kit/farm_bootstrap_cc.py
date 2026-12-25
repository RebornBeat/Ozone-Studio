"""farm_bootstrap_cc: the generic one-time steps for a Browser-Farm that serves any number of projects. Standard library only; loopback only; dry run unless told otherwise.
    python3 -I tools/browser-farm-kit/farm_bootstrap_cc.py --register-from <project>/project.json   add or replace a project in the registry (~/.browser-farm/projects.json); validated first
    python3 -I tools/browser-farm-kit/farm_bootstrap_cc.py --list-projects
    python3 -I tools/browser-farm-kit/farm_bootstrap_cc.py                       dry run: what would be created
    python3 -I tools/browser-farm-kit/farm_bootstrap_cc.py --apply --start       create the farm's Command Center (cc_projects.py) and start it; refuses if one exists
    --replace                    with --apply: stop and delete the EXISTING Command Center (it cannot delete itself) and create the new one; use it when the Command Center's stored stub is out of date
    --url http://127.0.0.1:8080  the farm (loopback only; --allow-remote overrides, and then you answer for the farm's open API)   --engine chromium|chrome (default chromium)
A project.json is {"prefix": "fx", "root": "/abs/project", "bootstrap": "scripts/fx_bootstrap.py", "root_var": "FX_ROOT", "max_workers": 6}.
Sends no account, no proxy and no credential: the Command Center profile has no proxy and is started with an empty accounts object. UNRUN (2026-12-24).
"""
import argparse
import importlib.util
import json
import os
import sys
import urllib.error
import urllib.request
from pathlib import Path
from urllib.parse import urlparse

KIT = Path(__file__).resolve().parent
NAME = "farm-command-center"


def _cc():
    spec = importlib.util.spec_from_file_location("cc_projects", str(KIT / "cc_projects.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def kit_home():
    return Path(os.environ.get("FARM_KIT_HOME") or os.path.expanduser("~/.browser-farm"))


def registry_path():
    return Path(os.environ.get("FARM_PROJECTS_FILE") or (kit_home() / "projects.json"))


def entry_from_project_json(text):
    """(prefix, entry) from a project.json's text; raises ValueError if the CC's own registry parser would reject it. Pure."""
    d = json.loads(text)
    if not isinstance(d, dict) or "prefix" not in d:
        raise ValueError('project.json needs "prefix"')
    entry = {k: d[k] for k in ("root", "bootstrap", "root_var", "max_workers", "memory_threshold_mb") if k in d}
    _cc().parse_registry(json.dumps({"projects": {d["prefix"]: entry}}))
    return d["prefix"], entry


def merge_registry(current_text, prefix, entry):
    """New registry text with `prefix` added or replaced, validated as a whole. `current_text` may be empty. Pure."""
    cur = json.loads(current_text) if current_text and current_text.strip() else {"projects": {}}
    cur.setdefault("projects", {})[prefix] = entry
    _cc().parse_registry(json.dumps(cur))
    return json.dumps(cur, indent=2) + "\n"


def render_loader(kit_dir):
    """cc_loader.py with its KIT_DIR line set to this kit's folder. Pure; the result must parse."""
    import re
    src = (KIT / "cc_loader.py").read_text(encoding="utf-8")
    hits = list(re.finditer(r'(?m)^KIT_DIR = "[^"\n]*"$', src))
    if len(hits) != 1 or not re.fullmatch(r"/[A-Za-z0-9._/ -]{1,200}", str(kit_dir)):
        raise ValueError("cc_loader.py must have exactly one KIT_DIR line and the kit path must be absolute")
    out = src[:hits[0].start()] + f'KIT_DIR = "{kit_dir}"' + src[hits[0].end():]
    compile(out, "cc_loader.py", "exec")
    return out


def api_headers():
    """Content type plus X-API-Key when the farm's key file exists (FX_FARM_KEY_FILE or <kit home>/api_key). Never printed."""
    h = {"Content-Type": "application/json"}
    kf = Path(os.environ.get("FX_FARM_KEY_FILE") or (kit_home() / "api_key"))
    try:
        if kf.is_file():
            h["X-API-Key"] = kf.read_text().strip()
    except Exception:
        pass
    return h


def call(base, method, path, body=None):
    req = urllib.request.Request(base + path, method=method, data=(json.dumps(body).encode() if body is not None else None), headers=api_headers())
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return json.loads(r.read().decode() or "{}")
    except urllib.error.HTTPError as e:
        raise SystemExit(f"{method} {path} -> HTTP {e.code}: {e.read().decode()[:200]}")
    except urllib.error.URLError as e:
        raise SystemExit(f"cannot reach the farm at {base}: {e.reason}. Start it first: bash tools/browser-farm-kit/farm_local_setup.sh --start")


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--url", default="http://127.0.0.1:8080")
    ap.add_argument("--apply", action="store_true")
    ap.add_argument("--start", action="store_true")
    ap.add_argument("--allow-remote", action="store_true")
    ap.add_argument("--engine", default="chromium", choices=["chromium", "chrome"])
    ap.add_argument("--register-from", metavar="PROJECT_JSON")
    ap.add_argument("--list-projects", action="store_true")
    ap.add_argument("--replace", action="store_true")
    ap.add_argument("--memory-mb", type=int, default=4500, help="the farm pauses a profile whose (inflated) memory figure passes this; its default of 1500 would silently pause the Command Center")
    a = ap.parse_args(argv)

    if a.register_from:
        prefix, entry = entry_from_project_json(Path(a.register_from).read_text(encoding="utf-8"))
        rp = registry_path()
        cur = rp.read_text(encoding="utf-8") if rp.exists() else ""
        new = merge_registry(cur, prefix, entry)
        rp.parent.mkdir(parents=True, exist_ok=True)
        tmp = rp.with_suffix(".json.tmp")
        tmp.write_text(new, encoding="utf-8")
        tmp.replace(rp)
        print(f"registered project '{prefix}' ({entry['root']}) in {rp}")
        return 0
    if a.list_projects:
        rp = registry_path()
        reg = _cc().parse_registry(rp.read_text(encoding="utf-8")) if rp.exists() else {}
        for k, v in sorted(reg.items()):
            print(f"{k:8} root={v['root']}  bootstrap={v['bootstrap']}  max_workers={v['max_workers']}")
        print(f"({len(reg)} project(s) in {rp})")
        return 0

    if not 1000 <= a.memory_mb <= 8000:
        raise SystemExit("--memory-mb must be 1000..8000")
    host = (urlparse(a.url).hostname or "").lower()
    if host not in ("127.0.0.1", "localhost", "::1") and not a.allow_remote:
        raise SystemExit(f"{a.url} is not loopback; the farm's API is unauthenticated, so this refuses unless you pass --allow-remote")
    compile((KIT / "cc_projects.py").read_text(encoding="utf-8"), "cc_projects.py", "exec")  # the logic stays on disk; only the thin loader goes into the farm
    source = render_loader(str(KIT))
    payload = {"name": NAME, "mode": "command_center", "proxy_id": None, "timezone": "America/New_York", "locale": "en-US", "browser_engine": a.engine, "os_fingerprint": "linux",
               "scripts": [source], "requirements": [], "memory_threshold_mb": a.memory_mb}
    profiles = call(a.url, "GET", "/profiles")
    profiles = profiles.get("profiles", profiles) if isinstance(profiles, dict) else profiles
    existing = [p for p in profiles if p.get("mode") == "command_center"]
    print(f"farm at {a.url}: {len(profiles)} profile(s); Command Center present: {bool(existing)}")
    if not registry_path().exists():
        print(f"  note: no project registry at {registry_path()} yet: register a project first (--register-from <project>/project.json) or the Command Center will refuse to provision")
    if existing and a.replace:
        p = existing[0]
        if not a.apply:
            print(f"  (dry run) would stop and DELETE the Command Center '{p.get('name')}' ({p.get('id')}, {p.get('status')}) and create a new one. Workers are not touched. Add --apply.")
            return 0
        try:
            print("  stop ->", call(a.url, "POST", f"/profiles/{p['id']}/stop"))
        except SystemExit as e:
            print("  stop: ", e)
        import time
        time.sleep(4)
        print("  delete ->", call(a.url, "DELETE", f"/profiles/{p['id']}"))
        existing = []
    if existing:
        p = existing[0]
        print(f"  existing Command Center: {p.get('name')} id={p.get('id')} status={p.get('status')}")
        if a.start and p.get("status") not in ("running", "initializing"):
            print("  start ->", call(a.url, "POST", f"/profiles/{p['id']}/start", {}) if a.apply else "(dry run) would start it")
        return 0
    print(f"  would create '{NAME}' (mode command_center, engine {a.engine}, no proxy) with the thin loader ({len(source)} chars) that runs {KIT / 'cc_projects.py'}")
    if not a.apply:
        print("dry run: nothing created. Add --apply (and --start) to do it.")
        return 0
    made = call(a.url, "POST", "/profiles", payload)
    print("created:", made)
    if a.start:
        print("start ->", call(a.url, "POST", f"/profiles/{made['id']}/start", {}))
    print("next: send command-center ping (the project's CLI, or the farm_command MCP tool)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
