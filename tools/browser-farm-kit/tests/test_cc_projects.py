"""Tests for the pure parts of the generic Command Center (cc_projects.py) and the bootstrap helper (farm_bootstrap_cc.py): registry validation, which project a worker name belongs to, bootstrap rendering for any
root variable, the POST /profiles payload, registry merging. No farm needed.
    python3 -B -I -m unittest discover -s tools/browser-farm-kit/tests -p 'test_*.py'
UNRUN until the operator allows tests (2026-12-24).
"""
import ast
import importlib.util
import json
import unittest
from pathlib import Path

_KIT = Path(__file__).resolve().parents[1]


def _load(name):
    spec = importlib.util.spec_from_file_location(name, str(_KIT / f"{name}.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


cc = _load("cc_projects")
fb = _load("farm_bootstrap_cc")
TEMPLATE = '"""a bootstrap"""\nPROFILE = "demo-a-b-01"\nMYAPP_ROOT = "/old/root"\nOTHER = "keep"\n\nasync def main(context):\n    return PROFILE\n'
REG = {"fx": {"root": "/srv/fandom-x", "bootstrap": "scripts/fx_bootstrap.py", "root_var": "FX_ROOT", "max_workers": 6, "hold_key": "fx~hold_all"},
       "demo": {"root": "/srv/demo", "bootstrap": "boot.py", "root_var": "MYAPP_ROOT", "max_workers": 2, "hold_key": "demo~hold_all"}}


class RegistryTests(unittest.TestCase):
    GOOD = {"projects": {"fx": {"root": "/srv/fandom-x", "bootstrap": "scripts/fx_bootstrap.py", "root_var": "FX_ROOT", "max_workers": 6}}}

    def test_a_good_registry_parses_and_gets_a_hold_key(self):
        r = cc.parse_registry(json.dumps(self.GOOD))
        self.assertEqual(r["fx"]["hold_key"], "fx~hold_all")
        self.assertEqual(r["fx"]["max_workers"], 6)

    def test_memory_threshold_is_validated_and_defaults_to_the_farms_own(self):
        e = dict(self.GOOD["projects"]["fx"])
        self.assertEqual(cc.parse_registry(json.dumps({"projects": {"fx": e}}))["fx"]["memory_threshold_mb"], 1500)
        self.assertEqual(cc.parse_registry(json.dumps({"projects": {"fx": dict(e, memory_threshold_mb=4500)}}))["fx"]["memory_threshold_mb"], 4500)
        for bad in (500, 9000, "4500", None):
            with self.assertRaises(ValueError, msg=str(bad)):
                cc.parse_registry(json.dumps({"projects": {"fx": dict(e, memory_threshold_mb=bad)}}))

    def test_every_bad_field_is_refused_with_a_reason(self):
        def mutate(**kw):
            e = dict(self.GOOD["projects"]["fx"], **kw)
            return json.dumps({"projects": {"fx": e}})
        for bad in (mutate(root="relative/path"), mutate(root="/srv/../etc"), mutate(bootstrap="/abs/boot.py"), mutate(bootstrap="../boot.py"), mutate(bootstrap="boot.sh"),
                    mutate(root_var="lower"), mutate(root_var="X"), mutate(max_workers=0), mutate(max_workers=99), mutate(max_workers="3"),
                    json.dumps({"projects": {"Bad": self.GOOD["projects"]["fx"]}}), json.dumps({"projects": {"x": self.GOOD["projects"]["fx"]}}),
                    json.dumps({"projects": {}}), json.dumps({"nope": 1})):
            with self.assertRaises(ValueError, msg=bad[:80]):
                cc.parse_registry(bad)


class RoutingTests(unittest.TestCase):
    def test_a_worker_belongs_to_the_project_of_its_prefix_only(self):
        self.assertEqual(cc.project_of("fx-games-x-01", REG)[0], "fx")
        self.assertEqual(cc.project_of("demo-site-chrome-12", REG)[0], "demo")
        for bad in ("fx-games-x-1", "fx-games-x-01\n", "other-games-x-01", "fx-Games-x-01", "demo-a-b-001", "", None, "farm-command-center", "fx-games-x-01; rm -rf"):
            self.assertIsNone(cc.project_of(bad, REG)[0], repr(bad))

    def test_prefix_is_not_a_prefix_match(self):
        reg = {"fx": REG["fx"]}
        self.assertIsNone(cc.project_of("fxx-games-x-01", reg)[0])  # fxx is not fx
        self.assertTrue(cc.valid_worker_name("fx-games-x-01", reg))

    def test_workers_of_filters_by_project(self):
        profs = [{"name": "fx-games-x-01"}, {"name": "fx-games-x-02"}, {"name": "demo-site-web-01"}, {"name": "someone-elses"}, {"name": "farm-command-center"}]
        self.assertEqual(len(cc.workers_of(profs, REG)), 3)
        self.assertEqual([p["name"] for p in cc.workers_of(profs, REG, "demo")], ["demo-site-web-01"])


class RenderTests(unittest.TestCase):
    def test_render_sets_profile_and_any_root_variable(self):
        out = cc.render_bootstrap(TEMPLATE, "demo-site-chrome-02", "MYAPP_ROOT", "/srv/demo")
        self.assertEqual([l for l in out.splitlines() if l.startswith("PROFILE = ")], ['PROFILE = "demo-site-chrome-02"'])
        self.assertIn('\nMYAPP_ROOT = "/srv/demo"\n', out)
        self.assertIn('\nOTHER = "keep"\n', out)  # nothing else is touched
        ast.parse(out)

    def test_render_refuses_a_wrong_template_or_input(self):
        for kw in ({"root_var": "NOPE_ROOT"}, {"profile": "Bad Name"}, {"root": "relative"}, {"root_var": "lower"}):
            args = dict(template=TEMPLATE, profile="demo-site-chrome-02", root_var="MYAPP_ROOT", root="/srv/demo")
            args.update(kw)
            with self.assertRaises(ValueError, msg=str(kw)):
                cc.render_bootstrap(**args)
        with self.assertRaises(ValueError):
            cc.render_bootstrap(TEMPLATE + 'PROFILE = "second"\n', "demo-site-chrome-02", "MYAPP_ROOT", "/srv/demo")  # two PROFILE lines
        with self.assertRaises(ValueError):
            cc.render_bootstrap(TEMPLATE + "MYAPP_ROOT = '/x'\n".replace("'", '"'), "demo-site-chrome-02", "MYAPP_ROOT", "/srv/demo")  # two root lines

    def test_the_real_fandom_x_bootstrap_renders(self):
        boot = _KIT.parents[1] / "fandom-x" / "scripts" / "fx_bootstrap.py"
        if boot.exists():
            out = cc.render_bootstrap(boot.read_text(), "fx-anime-x-02", "FX_ROOT", "/srv/fandom-x")
            self.assertIn('\nPROFILE = "fx-anime-x-02"\n', out)
            self.assertEqual(out.count("async def main"), 1)


class PayloadTests(unittest.TestCase):
    def test_payload_shape_matches_the_farm_model(self):
        p = cc.build_profile_payload("fx-anime-x-02", "SRC")
        self.assertEqual((p["mode"], p["scripts"], p["requirements"], p["proxy_id"]), ("automated", ["SRC"], [], None))
        self.assertEqual(set(p), {"name", "mode", "proxy_id", "timezone", "locale", "browser_engine", "os_fingerprint", "scripts", "requirements", "memory_threshold_mb"})

    def test_payload_carries_the_memory_threshold_and_refuses_nonsense(self):
        self.assertEqual(cc.build_profile_payload("fx-anime-x-02", "SRC")["memory_threshold_mb"], 1500)
        self.assertEqual(cc.build_profile_payload("fx-anime-x-02", "SRC", memory_threshold_mb=4500)["memory_threshold_mb"], 4500)
        for bad in (10, 99999, "x", 4500.5):
            with self.assertRaises(ValueError, msg=str(bad)):
                cc.build_profile_payload("fx-anime-x-02", "SRC", memory_threshold_mb=bad)

    def test_everything_forwarded_is_validated_and_no_credential_path_exists(self):
        for kw in ({"timezone": "NotAZone"}, {"locale": "english"}, {"os_fingerprint": "beos"}, {"engine": "firefox"}, {"proxy_id": "a b;c"}, {"proxy_id": "p1\n"}):
            with self.assertRaises(ValueError, msg=str(kw)):
                cc.build_profile_payload("fx-anime-x-02", "SRC", **kw)
        for kw in ({"accounts": {"x": {"password": "p"}}}, {"scripts": ["print(1)"]}, {"password": "p"}):
            with self.assertRaises(TypeError):
                cc.build_profile_payload("fx-anime-x-02", "SRC", **kw)

    def test_summaries_hold_no_script_text_or_proxy(self):
        s = cc.summarize_profile({"id": "p1", "name": "fx-a-b-01", "mode": "automated", "status": "idle", "scripts": ["SECRET"], "proxy_id": "x"})
        self.assertEqual(set(s), {"id", "name", "mode", "status"})


class OwnershipTests(unittest.TestCase):
    REG = {"fx": {"root": "/srv/fandom-x", "bootstrap": "b.py", "root_var": "FX_ROOT", "max_workers": 6, "hold_key": "fx~hold_all", "memory_threshold_mb": 1500, "plans_dir": "data/accounts"},
           "demo": {"root": "/srv/demo", "bootstrap": "b.py", "root_var": "DEMO_ROOT", "max_workers": 2, "hold_key": "demo~hold_all", "memory_threshold_mb": 1500, "plans_dir": "data/accounts"}}
    P = {"id": "profile_1", "name": "fx-games-x-01", "mode": "automated", "status": "idle"}
    OWN = {"name": "fx-games-x-01", "scope": "fx", "created_by": "command-center"}

    def ok(self, **kw):
        a = dict(summary=self.P, entry=self.OWN, registry=self.REG, plan=None, confirm="fx-games-x-01")
        a.update(kw)
        return cc.can_delete(**a)

    def test_an_owned_stopped_confirmed_worker_without_an_account_may_be_deleted(self):
        self.assertEqual(self.ok(), (True, "ok"))
        for st in ("idle", "stopped", "crashed"):
            self.assertTrue(self.ok(summary=dict(self.P, status=st))[0], st)

    def test_every_other_case_is_refused_with_a_reason(self):
        cases = {"not owned": dict(entry=None), "wrong name in the ledger": dict(entry=dict(self.OWN, name="fx-games-x-02")), "wrong scope": dict(entry=dict(self.OWN, scope="demo")),
                 "no confirm": dict(confirm=None), "confirm of another worker": dict(confirm="fx-games-x-02"), "running": dict(summary=dict(self.P, status="running")),
                 "initializing": dict(summary=dict(self.P, status="initializing")), "paused": dict(summary=dict(self.P, status="paused")),
                 "the command center": dict(summary=dict(self.P, name="farm-command-center", mode="command_center")),
                 "unregistered project": dict(summary=dict(self.P, name="zz-games-x-01"), entry=dict(self.OWN, name="zz-games-x-01", scope="zz"), confirm="zz-games-x-01"),
                 "a real account": dict(plan={"handle": "someone"}), "an account by creation date": dict(plan={"created": "2026-11-01"})}
        for label, kw in cases.items():
            ok, why = self.ok(**kw)
            self.assertFalse(ok, label)
            self.assertTrue(why, label)

    def test_an_account_needs_the_explicit_flag(self):
        self.assertTrue(self.ok(plan={"handle": "someone"}, allow_account=True)[0])
        self.assertFalse(cc.account_exists({"name": "Demo", "email": "a@b.c"}))   # a plan with no handle/created is not an account yet
        self.assertTrue(cc.account_exists({"handle": "h"}))
        self.assertFalse(cc.account_exists(None))

    def test_adoptable_only_matches_the_projects_own_unowned_workers(self):
        profs = [{"id": "1", "name": "fx-games-x-01", "mode": "automated"}, {"id": "2", "name": "fx-test-x-00", "mode": "automated"}, {"id": "3", "name": "demo-site-web-01", "mode": "automated"},
                 {"id": "4", "name": "farm-command-center", "mode": "command_center"}, {"id": "5", "name": "someone-elses", "mode": "automated"}]
        led = {"profiles": {"2": {"name": "fx-test-x-00", "scope": "fx"}}}
        self.assertEqual([p["id"] for p in cc.adoptable(profs, self.REG, led, "fx")], ["1"])
        self.assertEqual([p["id"] for p in cc.adoptable(profs, self.REG, led, "demo")], ["3"])

    def test_ledger_round_trip_and_survives_a_missing_or_broken_file(self):
        import tempfile
        with tempfile.TemporaryDirectory() as d:
            p = str(Path(d) / "state" / "owned.json")
            self.assertEqual(cc.load_ledger(p), {"profiles": {}})
            led = cc.ledger_add(cc.load_ledger(p), "profile_9", "fx-games-x-03", "fx", "command-center", "t")
            cc.save_ledger(led, p)
            self.assertEqual(cc.load_ledger(p)["profiles"]["profile_9"], {"name": "fx-games-x-03", "scope": "fx", "created_by": "command-center", "at": "t"})
            Path(p).write_text("{broken")
            self.assertEqual(cc.load_ledger(p), {"profiles": {}})

    def test_plans_dir_is_validated(self):
        base = {"root": "/srv/x", "bootstrap": "b.py", "root_var": "X_ROOT"}
        self.assertEqual(cc.parse_registry(json.dumps({"projects": {"xx": base}}))["xx"]["plans_dir"], "data/accounts")
        self.assertEqual(cc.parse_registry(json.dumps({"projects": {"xx": dict(base, plans_dir="plans")}}))["xx"]["plans_dir"], "plans")
        for bad in ("/etc", "../x", "a/../b", "bad dir", ""):
            with self.assertRaises(ValueError, msg=bad):
                cc.parse_registry(json.dumps({"projects": {"xx": dict(base, plans_dir=bad)}}))


class KeyFileTests(unittest.TestCase):
    def test_the_key_header_appears_only_when_a_key_file_exists_and_is_never_in_a_result(self):
        import os, tempfile
        with tempfile.TemporaryDirectory() as d:
            os.environ["FARM_KIT_HOME"] = d
            os.environ.pop("FX_FARM_KEY_FILE", None)
            try:
                self.assertNotIn("X-API-Key", fb.api_headers())
                (Path(d) / "api_key").write_text("bf_SECRETVALUE\n")
                self.assertEqual(fb.api_headers()["X-API-Key"], "bf_SECRETVALUE")
                self.assertEqual(Path(cc.key_file_path()).name, "api_key") if os.environ.get("FARM_KIT_HOME") == d and cc.KIT_HOME == d else None
                self.assertNotIn("SECRETVALUE", json.dumps(cc.summarize_profile({"id": "1", "name": "n", "mode": "m", "status": "s", "api_key": "bf_SECRETVALUE"})))
            finally:
                os.environ.pop("FARM_KIT_HOME", None)


class ScreenshotTests(unittest.TestCase):
    def test_screenshots_land_inside_the_project_and_nowhere_else(self):
        p = cc.screenshot_path("/srv/fandom-x", "fx-games-x-01", "20261225T110000Z")
        self.assertEqual(p, "/srv/fandom-x/data/state/screens/fx-games-x-01_20261225T110000Z.png")

    def test_the_key_is_never_part_of_any_result_the_command_center_builds(self):
        src = (_KIT / "cc_projects.py").read_text()
        self.assertIn("from browser_farm.api_key import auth_headers", src)       # the in-memory key, not a file
        for forbidden in ("print(h", "return h['X-API-Key']", "\"X-API-Key\": kf"):
            self.assertNotIn(forbidden, src)


class LoaderTests(unittest.TestCase):
    def test_the_loader_is_thin_and_renders_with_the_kit_path(self):
        out = fb.render_loader("/srv/kit")
        self.assertIn('\nKIT_DIR = "/srv/kit"\n', out)
        self.assertLess(len(out), 2500)                    # no logic lives in the farm
        self.assertNotIn("provision", out)
        ast.parse(out)
        for bad in ("relative", "/x\n/y"):
            with self.assertRaises(ValueError):
                fb.render_loader(bad)

    def test_the_loader_blanks_the_startup_tab_before_anything_else(self):
        out = fb.render_loader("/srv/kit")
        self.assertIn("about:blank", out)
        self.assertLess(out.index("about:blank"), out.index("while True"))

    def test_cc_projects_exposes_the_step_the_loader_calls(self):
        self.assertTrue(hasattr(cc, "step") and hasattr(cc, "main"))


class RegistryMergeTests(unittest.TestCase):
    def test_project_json_is_validated_by_the_same_parser(self):
        prefix, entry = fb.entry_from_project_json(json.dumps({"prefix": "fx", "root": "/srv/fandom-x", "bootstrap": "scripts/fx_bootstrap.py", "root_var": "FX_ROOT", "max_workers": 6}))
        self.assertEqual((prefix, entry["root_var"]), ("fx", "FX_ROOT"))
        with self.assertRaises(ValueError):
            fb.entry_from_project_json(json.dumps({"prefix": "fx", "root": "relative", "bootstrap": "b.py", "root_var": "FX_ROOT"}))
        with self.assertRaises(ValueError):
            fb.entry_from_project_json(json.dumps({"root": "/srv/x"}))

    def test_merge_adds_replaces_and_keeps_other_projects(self):
        a = {"root": "/srv/a", "bootstrap": "boot.py", "root_var": "A_ROOT", "max_workers": 2}
        b = {"root": "/srv/b", "bootstrap": "boot.py", "root_var": "B_ROOT", "max_workers": 3}
        t1 = fb.merge_registry("", "aa", a)
        t2 = fb.merge_registry(t1, "bb", b)
        self.assertEqual(sorted(json.loads(t2)["projects"]), ["aa", "bb"])
        t3 = fb.merge_registry(t2, "aa", dict(a, max_workers=5))
        self.assertEqual(json.loads(t3)["projects"]["aa"]["max_workers"], 5)
        self.assertIn("bb", json.loads(t3)["projects"])
        with self.assertRaises(ValueError):
            fb.merge_registry(t3, "cc", {"root": "relative", "bootstrap": "boot.py", "root_var": "C_ROOT"})

    def test_non_loopback_is_refused_without_the_flag(self):
        with self.assertRaises(SystemExit):
            fb.main(["--url", "http://10.1.2.3:8080"])


if __name__ == "__main__":
    unittest.main()
