"""Tests for the rhythm governor (farmkit_rhythm.py): every human-pattern rule, the urgent / deadline paths and what can NEVER be bypassed. Pure: fixed epochs, UTC, no clock.
    python3 -B -I -m unittest discover -s tools/browser-farm-kit/tests -p 'test_*.py'
UNRUN until the operator allows tests (2026-12-25).
"""
import datetime
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

_KIT = Path(__file__).resolve().parents[1]
_spec = importlib.util.spec_from_file_location("farmkit_rhythm", str(_KIT / "farmkit_rhythm.py"))
rh = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(rh)

UTC = datetime.timezone.utc


def at(day, hh, mm=0):
    return datetime.datetime(*map(int, day.split("-")), hh, mm, tzinfo=UTC).timestamp()


def cfg(**kw):
    base = {"active_jitter_h": 0, "rest_day_prob": 0, "sessions_per_day": 5}   # deterministic window, no rest day unless a test asks
    base.update(kw)
    return rh.cfg_with(base)


def ev(eid, profile, t0, t1=None, klass="read", group="home", loads=0, override=False, ctype="observe"):
    return {"id": eid, "profile": profile, "group": group, "type": ctype, "klass": klass, "t0": t0, "t1": t1, "loads": loads, "override": override}


DAY = "2026-12-23"    # a Wednesday
NOON = at(DAY, 12)


class ClassTests(unittest.TestCase):
    def test_classes(self):
        self.assertEqual(rh.classify_command("observe"), "read")
        self.assertEqual(rh.classify_command("publish_draft"), "write")
        self.assertEqual(rh.classify_command("status"), "exempt")
        self.assertEqual(rh.classify_command("record_session"), "setup")
        self.assertEqual(rh.classify_command("something_new"), "read")           # unknown = the conservative middle
        self.assertEqual(rh.classify_command("x", {"x": "write"}), "write")

    def test_exempt_and_setup_are_never_delayed(self):
        for c in ("status", "identify_page", "selftest", "session_open", "record_session", "setup_account"):
            self.assertEqual(rh.decide("p", c, at(DAY, 3), [], cfg())["action"], "allow", c)


class ActiveHoursTests(unittest.TestCase):
    def test_inside_the_window_a_read_is_allowed(self):
        self.assertEqual(rh.decide("p", "observe", NOON, [], cfg())["action"], "allow")

    def test_at_night_a_read_is_deferred_to_the_morning(self):
        d = rh.decide("p", "observe", at(DAY, 3), [], cfg())
        self.assertEqual(d["action"], "defer")
        self.assertTrue(at(DAY, 8) <= d["until"] <= at(DAY, 9), d)
        self.assertIn("active_hours", d["reasons"][0])

    def test_late_evening_defers_to_tomorrow(self):
        d = rh.decide("p", "observe", at(DAY, 23, 40), [], cfg())
        self.assertEqual(d["action"], "defer")
        self.assertGreater(d["until"], at("2026-12-24", 8))

    def test_the_window_differs_a_little_each_day_but_is_stable_for_one_day(self):
        c = cfg(active_jitter_h=0.75)
        w1, w2 = rh.active_window("p", "2026-12-23", c), rh.active_window("p", "2026-12-24", c)
        self.assertEqual(w1, rh.active_window("p", "2026-12-23", c))
        self.assertNotEqual(w1, w2)
        self.assertNotEqual(rh.active_window("q", "2026-12-23", c), w1)


class QuietHoursTests(unittest.TestCase):
    def test_writes_never_happen_in_the_dead_of_night_even_if_urgent(self):
        d = rh.decide("p", "publish_draft", at(DAY, 3), [], cfg(), urgent=True, urgent_reason="launch")
        self.assertEqual(d["action"], "defer")
        self.assertFalse(d["override"])
        self.assertIn("quiet_hours", " ".join(d["reasons"]))
        self.assertTrue(at(DAY, 8) <= d["until"] <= at(DAY, 9), d)   # waits for the later of: quiet hours end (~06:30) and the active window (08:00 + jitter)

    def test_a_deadline_does_not_break_the_quiet_hours_either(self):
        d = rh.decide("p", "publish_draft", at(DAY, 3), [], cfg(), deadline_epoch=at(DAY, 4))
        self.assertEqual(d["action"], "defer")   # hard rule: not bypassed, not skipped


class RestDayTests(unittest.TestCase):
    def test_rest_day_defers_to_tomorrow_and_urgent_can_bypass(self):
        c = cfg(rest_day_prob=1)
        wd = datetime.date.fromisoformat(DAY).weekday()
        iso = datetime.date.fromisoformat(DAY).isocalendar()
        day = DAY
        if rh.rest_day("p", iso[0], iso[1], c) != wd:   # find a day that IS this profile's rest day
            for k in range(1, 8):
                dd = datetime.date.fromisoformat(DAY) + datetime.timedelta(days=k)
                if rh.rest_day("p", dd.isocalendar()[0], dd.isocalendar()[1], c) == dd.weekday():
                    day = dd.isoformat()
                    break
        d = rh.decide("p", "observe", at(day, 12), [], c)
        self.assertEqual(d["action"], "defer")
        self.assertIn("rest_day", d["reasons"][0])
        u = rh.decide("p", "observe", at(day, 12), [], c, urgent=True, urgent_reason="x")
        self.assertEqual((u["action"], u["override"], u["bypassed"]), ("allow", True, ["rest_day"]))

    def test_most_weeks_have_a_rest_day_and_it_is_deterministic(self):
        c = cfg(rest_day_prob=6 / 7)
        days = [rh.rest_day("p", 2026, w, c) for w in range(1, 53)]
        self.assertGreater(sum(d is not None for d in days), 40)
        self.assertEqual(days, [rh.rest_day("p", 2026, w, c) for w in range(1, 53)])


class SessionTests(unittest.TestCase):
    def test_a_long_session_is_followed_by_a_rest(self):
        events = [ev(f"e{i}", "p", NOON - 50 * 60 + i * 400, NOON - 50 * 60 + i * 400 + 60) for i in range(7)]  # continuous activity for ~47 min up to just now
        events.append(ev("last", "p", NOON - 120, NOON - 60))
        d = rh.decide("p", "observe", NOON, events, cfg())
        self.assertEqual(d["action"], "defer")
        self.assertIn("session_length", d["reasons"][0])
        self.assertGreater(d["until"], NOON + 14 * 60)

    def test_a_new_session_too_soon_after_the_last_is_deferred(self):
        d = rh.decide("p", "observe", NOON, [ev("a", "p", NOON - 1800, NOON - 1500)], cfg(session_gap_s=300, min_gap_min=60))
        self.assertEqual(d["action"], "defer")
        self.assertIn("session_gap", d["reasons"][0])

    def test_after_a_proper_gap_it_is_allowed(self):
        self.assertEqual(rh.decide("p", "observe", NOON, [ev("a", "p", NOON - 7200, NOON - 6900)], cfg())["action"], "allow")

    def test_a_session_count_cap_per_day(self):
        c = cfg(sessions_per_day=2)
        n = rh.sessions_per_day("p", DAY, c)
        evs = [ev(f"s{i}", "p", at(DAY, 8 + i * 2), at(DAY, 8 + i * 2, 10)) for i in range(n)]
        d = rh.decide("p", "observe", at(DAY, 8 + n * 2 + 1), evs, c)
        self.assertEqual(d["action"], "defer")
        self.assertIn("sessions_today", " ".join(d["reasons"]))
        self.assertGreater(d["until"], at("2026-12-24", 7))

    def test_sessions_group_by_gap(self):
        evs = [ev("1", "p", 0, 60), ev("2", "p", 400, 460), ev("3", "p", 5000, 5100)]
        self.assertEqual(rh.sessions(evs, 720), [(0, 460), (5000, 5100)])


class PatternTests(unittest.TestCase):
    def test_bursts_of_page_loads_are_pushed_apart(self):
        d = rh.decide("p", "observe", NOON, [ev("a", "p", NOON - 20, NOON - 5, loads=9)], cfg())
        self.assertEqual(d["action"], "defer")
        self.assertIn("burst", d["reasons"][0])

    def test_a_metronome_is_broken_up_and_an_irregular_rhythm_is_left_alone(self):
        regular = [ev(f"r{i}", "p", NOON - 3 * 3600 + i * 300, NOON - 3 * 3600 + i * 300 + 30) for i in range(8)]
        now = NOON - 3 * 3600 + 8 * 300 + 400
        d = rh.decide("p", "observe", now, regular, cfg(session_gap_s=10_000, max_session_min=600))
        self.assertEqual(d["action"], "defer")
        self.assertIn("metronome", " ".join(d["reasons"]))
        gaps = [0, 130, 700, 240, 1100, 380, 900, 210]
        t, irregular = NOON - 5 * 3600, []
        for i, g in enumerate(gaps):
            t += g
            irregular.append(ev(f"i{i}", "p", t, t + 20))
        self.assertEqual(rh.decide("p", "observe", t + 900, irregular, cfg(session_gap_s=10_000, max_session_min=600))["action"], "allow")

    def test_workers_on_the_same_ip_never_act_together(self):
        running = ev("o", "other", NOON - 30, None)
        d = rh.decide("p", "observe", NOON, [running], cfg())
        self.assertEqual(d["action"], "defer")
        self.assertIn("same_ip", d["reasons"][0])
        self.assertEqual(rh.decide("p", "observe", NOON, [dict(running, group="proxy-7")], cfg(), group="home")["action"], "allow")   # another exit IP: fine
        just_done = ev("o", "other", NOON - 100, NOON - 20)
        d2 = rh.decide("p", "observe", NOON, [just_done], cfg(stagger_s=300))
        self.assertEqual(d2["action"], "defer")
        self.assertGreater(d2["until"], NOON + 200)
        self.assertEqual(rh.decide("p", "observe", NOON, [ev("o", "other", NOON - 4000, NOON - 3900)], cfg())["action"], "allow")


class UrgentTests(unittest.TestCase):
    NIGHT = at(DAY, 3)

    def test_urgent_with_a_reason_bypasses_soft_rules_and_names_them(self):
        d = rh.decide("p", "observe", self.NIGHT, [], cfg(), urgent=True, urgent_reason="live event")
        self.assertEqual((d["action"], d["override"]), ("allow", True))
        self.assertEqual(d["bypassed"], ["active_hours"])

    def test_urgent_without_a_reason_is_not_honoured(self):
        d = rh.decide("p", "observe", self.NIGHT, [], cfg(), urgent=True, urgent_reason="  ")
        self.assertEqual(d["action"], "defer")
        self.assertTrue(any("urgent_reason is required" in r for r in d["reasons"]))

    def test_the_daily_override_cap_holds(self):
        d = rh.decide("p", "observe", self.NIGHT, [], cfg(overrides_per_day=3), urgent=True, urgent_reason="x", overrides_today=3)
        self.assertEqual(d["action"], "defer")
        self.assertTrue(any("override cap" in r for r in d["reasons"]))

    def test_a_deadline_the_pattern_would_miss_bypasses_while_the_cap_lasts_then_skips(self):
        deadline = at(DAY, 5)
        d = rh.decide("p", "observe", self.NIGHT, [], cfg(), deadline_epoch=deadline)
        self.assertEqual((d["action"], d["override"]), ("allow", True))
        s = rh.decide("p", "observe", self.NIGHT, [], cfg(), deadline_epoch=deadline, overrides_today=3)
        self.assertEqual(s["action"], "skip")
        self.assertTrue(any("deadline" in r for r in s["reasons"]))
        late = rh.decide("p", "observe", self.NIGHT, [], cfg(), deadline_epoch=at(DAY, 20))
        self.assertEqual(late["action"], "defer")   # the pattern still finishes in time: no need to bypass

    def test_overrides_are_counted_per_local_day(self):
        evs = [ev("a", "p", at(DAY, 3), at(DAY, 3, 5), override=True), ev("b", "p", at(DAY, 9), None, override=True), ev("c", "p", at("2026-12-22", 9), None, override=True), ev("d", "q", at(DAY, 9), None, override=True)]
        self.assertEqual(rh.overrides_today(evs, "p", at(DAY, 15), "UTC"), 2)


class PlanTests(unittest.TestCase):
    def test_a_day_plan_is_inside_the_window_spaced_and_deterministic(self):
        c = cfg(active_jitter_h=0.5)
        p = rh.plan_day("p", DAY, c)
        self.assertEqual(p, rh.plan_day("p", DAY, c))
        self.assertFalse(p["rest_day"])
        mins = [int(s["start"][:2]) * 60 + int(s["start"][3:]) for s in p["sessions"]]
        self.assertEqual(mins, sorted(mins))
        self.assertGreaterEqual(min(mins), p["window"][0] * 60 - 1)
        for a, b in zip(mins, mins[1:]):
            self.assertGreaterEqual(b - a, c["min_gap_min"])
        self.assertNotEqual(p["sessions"], rh.plan_day("p", "2026-12-24", c)["sessions"])

    def test_a_rest_day_plans_nothing(self):
        c = cfg(rest_day_prob=1)
        for k in range(7):
            d = (datetime.date(2026, 12, 21) + datetime.timedelta(days=k)).isoformat()
            if rh.plan_day("p", d, c)["rest_day"]:
                self.assertEqual(rh.plan_day("p", d, c)["sessions"], [])
                return
        self.fail("no rest day found in a week with rest_day_prob=1")


class ConfigAndStatusTests(unittest.TestCase):
    def test_cfg_from_layers_defaults_project_then_plan(self):
        c, g = rh.cfg_from({"active_start": 9, "sessions_per_day": 3}, {"timezone": "Europe/Berlin", "rhythm": {"active_end": 21}, "proxy_id": "p7"}, "UTC")
        self.assertEqual((c["timezone"], c["active_start"], c["active_end"], c["sessions_per_day"], g), ("Europe/Berlin", 9, 21, 3, "proxy:p7"))
        c2, g2 = rh.cfg_from(None, None, "Asia/Tokyo")
        self.assertEqual((c2["timezone"], g2, c2["active_start"]), ("Asia/Tokyo", "home", rh.DEFAULTS["active_start"]))
        c3, g3 = rh.cfg_from({"bogus": 1}, {"ip_group": "lab", "proxy_id": "p7"}, "UTC")
        self.assertNotIn("bogus", c3)                      # unknown keys never enter the settings
        self.assertEqual(g3, "lab")                        # an explicit group beats the proxy id

    def test_describe_says_whether_a_read_may_start_and_why_not(self):
        c = cfg()
        ok = rh.describe("p", NOON, [], c)
        self.assertTrue(ok["a_read_may_start"])
        self.assertIsNone(ok["next_read_at"])
        night = rh.describe("p", at(DAY, 3), [], c)
        self.assertFalse(night["a_read_may_start"])
        self.assertTrue(night["next_read_at"] and "active_hours" in night["why_not"][0])
        evs = [ev("a", "p", NOON - 7200, NOON - 7000, override=True)]
        d = rh.describe("p", NOON, evs, c)
        self.assertEqual((d["sessions_today"], d["overrides_today"], d["override_cap"]), (1, 1, 3))
        self.assertEqual(d["last_activity"], rh.iso(NOON - 7000))


class FileTests(unittest.TestCase):
    def test_events_round_trip_and_merge(self):
        with tempfile.TemporaryDirectory() as d:
            p = str(Path(d) / "s" / "activity.jsonl")
            rh.append_event(p, {"k": "start", "id": "a", "profile": "p", "group": "home", "type": "observe", "klass": "read", "t0": 100.0, "override": False})
            rh.append_event(p, {"k": "start", "id": "b", "profile": "q", "group": "home", "type": "observe", "klass": "read", "t0": 150.0, "override": True})
            rh.append_event(p, {"k": "end", "id": "a", "t1": 130.0, "loads": 4})
            with open(p, "a") as fh:
                fh.write("{broken json\n")
            evs = {e["id"]: e for e in rh.load_events(p, 0)}
            self.assertEqual((evs["a"]["t1"], evs["a"]["loads"]), (130.0, 4))
            self.assertIsNone(evs["b"]["t1"])
            self.assertTrue(evs["b"]["override"])
            self.assertEqual(rh.load_events(str(Path(d) / "nope.jsonl"), 0), [])

    def test_prune_only_acts_on_big_files_and_drops_old_lines(self):
        with tempfile.TemporaryDirectory() as d:
            p = str(Path(d) / "a.jsonl")
            for i in range(50):
                rh.append_event(p, {"k": "start", "id": str(i), "profile": "p", "klass": "read", "t0": 10.0 if i < 25 else 1_000_000.0})
            self.assertIsNone(rh.prune(p, keep_s=1000, now=1_000_100.0))                # small file: left alone
            self.assertEqual(rh.prune(p, keep_s=1000, now=1_000_100.0, max_bytes=10), 25)


class NewCommandClassTests(unittest.TestCase):
    def test_publishing_is_a_write_and_the_readings_are_reads(self):
        for c in ("publish_flow", "publish_draft", "run_flow"):
            self.assertEqual(rh.classify_command(c), "write", c)
        for c in ("roblox_observe", "community_snapshot", "youtube_observe"):
            self.assertEqual(rh.classify_command(c), "read", c)

    def test_a_write_waits_through_the_quiet_hours(self):
        import datetime
        cfg, group = rh.cfg_from({}, {}, "UTC")
        night = datetime.datetime(2026, 12, 29, 3, 0, tzinfo=datetime.timezone.utc).timestamp()
        d = rh.decide("p1", "publish_flow", night, [], cfg, group=group)
        self.assertNotEqual(d["action"], "allow")
        self.assertEqual(rh.decide("p1", "roblox_observe", night, [], cfg, group=group)["action"] in ("allow", "defer"), True)


if __name__ == "__main__":
    unittest.main()
