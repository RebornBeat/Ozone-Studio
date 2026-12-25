"""Tests for the demonstration recorder (farmkit_record.py) and the replay engine (farmkit_flow.py): the pure parts. Focus: the safety properties.
    python3 -B -I -m unittest discover -s tools/browser-farm-kit/tests -p 'test_*.py'
UNRUN until the operator allows tests (2026-12-25).
"""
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


rec = _load("farmkit_record")
flow = _load("farmkit_flow")


def D(**kw):
    base = {"tag": "button", "text": "Next"}
    base.update(kw)
    return base


class RedactionTests(unittest.TestCase):
    def test_typed_text_cannot_survive(self):
        e = rec.redact_event({"k": "input", "d": {"tag": "input", "type": "text", "label": "Search"}, "len": 5, "value": "hunter2", "text": "hunter2", "typed": "hunter2", "chars": "hunter2", "nested": {"value": "x", "ok": 1}})
        self.assertNotIn("hunter2", json.dumps(e))
        self.assertEqual(e["len"], 5)
        self.assertEqual(e["nested"], {"ok": 1})

    def test_only_special_keys_may_be_recorded(self):
        self.assertEqual(rec.redact_event({"k": "key", "key": "Enter"})["key"], "Enter")
        for k in ("a", "1", "p", " ", "Control"):
            with self.assertRaises(ValueError, msg=k):
                rec.redact_event({"k": "key", "key": k})
        with self.assertRaises(ValueError):
            rec.redact_event("not a dict")

    def test_a_page_script_cannot_lower_a_field_class(self):
        for d in ({"tag": "input", "type": "password", "cls": "plain"}, {"tag": "input", "name": "otp_code", "cls": "plain"}, {"tag": "input", "ph": "Phone number", "cls": "plain"},
                  {"tag": "input", "type": "tel"}, {"tag": "input", "autocomplete": "x", "label": "Card number", "cls": "plain"}):
            self.assertEqual(rec.redact_event({"k": "input", "d": dict(d)})["d"]["cls"], "human_only", d)
        self.assertEqual(rec.redact_event({"k": "input", "d": {"tag": "input", "type": "email", "cls": "plain"}})["d"]["cls"], "pii")
        self.assertEqual(rec.redact_event({"k": "input", "d": {"tag": "input", "label": "Search", "cls": "plain"}})["d"]["cls"], "plain")

    def test_an_option_chosen_in_a_personal_field_is_dropped(self):
        e = rec.redact_event({"k": "change", "d": {"tag": "select", "label": "Birthday month", "cls": "plain"}, "opt": "March"})
        self.assertNotIn("opt", e)
        e2 = rec.redact_event({"k": "change", "d": {"tag": "select", "label": "Region", "cls": "plain"}, "opt": "Europe"})
        self.assertEqual(e2["opt"], "Europe")

    def test_long_strings_are_clipped(self):
        e = rec.redact_event({"k": "click", "d": {"tag": "a", "text": "x" * 500}})
        self.assertLessEqual(len(e["d"]["text"]), 120)


class SelectorTests(unittest.TestCase):
    def test_order_is_most_stable_first(self):
        c = rec.selector_candidates(D(testid="like", aria="Like", id="btn", text="Like", href=None))
        self.assertEqual([x["by"] for x in c][:3], ["testid", "role", "id"])
        self.assertIn("text", [x["by"] for x in c])

    def test_inputs_use_label_and_css_and_never_text(self):
        c = rec.selector_candidates({"tag": "input", "type": "text", "label": "Display name", "name": "display_name", "ph": "Your name"})
        kinds = [x["by"] for x in c]
        self.assertIn("label", kinds)
        self.assertIn("css", kinds)
        self.assertNotIn("text", kinds)
        self.assertEqual(c[0]["by"] if c[0]["by"] != "role" else "role", c[0]["by"])

    def test_dialog_scope_and_nth_are_carried(self):
        c = rec.selector_candidates(D(testid="confirm", inDialog=True, nth=2))
        self.assertTrue(all(x.get("scope") == "dialog" for x in c))
        self.assertEqual(c[0]["nth"], 2)

    def test_links_get_a_path_only_href(self):
        c = rec.selector_candidates({"tag": "a", "href": "/home", "text": "Home"})
        self.assertIn({"by": "href", "value": "/home"}, c)


def ev(k, at, **kw):
    e = {"k": k, "at": at, "t": at}
    e.update(kw)
    return e


class CondenseTests(unittest.TestCase):
    def test_startup_navigation_is_marked_and_dropped_from_the_flow(self):
        events = [ev("nav", 100, url="https://www.amazon.com/"), ev("click", 5000, d=D(testid="next")), ev("nav", 5300, url="https://x.com/home")]
        steps = rec.condense(events)
        self.assertTrue(steps[0]["startup"])
        flow_ = rec.synthesize_flow(steps, "t")
        self.assertEqual([s["type"] for s in flow_["steps"]], ["click"])
        self.assertEqual(flow_["steps"][0]["expect"]["url"], "https://x.com/home")  # a navigation right after a click is that click's expectation

    def test_typing_bursts_merge_and_hold_no_text(self):
        d = {"tag": "input", "type": "text", "label": "Search"}
        steps = rec.condense([ev("click", 1000, d=D(testid="go")), ev("input", 2000, d=d, len=3, keys=3, ms=900), ev("input", 3500, d=d, len=8, keys=5, ms=1500)])
        typ = [s for s in steps if s["type"] == "type"]
        self.assertEqual(len(typ), 1)
        self.assertEqual((typ[0]["len"], typ[0]["keys"], typ[0]["ms"]), (8, 8, 2400))
        self.assertEqual(typ[0]["ms_per_char"], 300)

    def test_hover_dwell_attaches_to_the_click_that_follows(self):
        d = D(testid="follow")
        steps = rec.condense([ev("hover", 1000, d=d, dwell=1400), ev("click", 1500, d=d)])
        self.assertEqual(steps[0]["dwell_before_ms"], 1400)

    def test_a_challenge_window_becomes_one_human_step_and_its_events_are_dropped(self):
        ch = {"kind": "captcha_image", "label": "CAPTCHA, picture selection", "provider": "recaptcha"}
        events = [ev("click", 1000, d=D(testid="signup")), ev("state", 1800, challenge=ch, url="u"), ev("click", 2500, d=D(text="tile 3")), ev("click", 2600, d=D(text="tile 7")),
                  ev("click", 3000, d=D(text="Verify")), ev("state", 3900, challenge=None, url="u"), ev("click", 4500, d=D(testid="after"))]
        steps = rec.condense(events)
        self.assertEqual([s["type"] for s in steps], ["click", "human", "click"])
        self.assertEqual(steps[1]["kind"], "captcha_image")
        self.assertNotIn("tile 3", json.dumps(steps))  # what the person clicked to solve it is NOT kept

    def test_a_verification_page_does_not_swallow_the_plain_steps_around_its_fields(self):
        d_plain = {"tag": "input", "type": "text", "label": "Search term"}
        d_code = {"tag": "input", "name": "code", "autocomplete": "one-time-code", "label": "Verification code"}
        events = [ev("click", 1000, d=D(testid="focus1")), ev("state", 1800, challenge={"kind": "verify_code", "label": "Verification code", "provider": ""}, url="u"),
                  ev("input", 2500, d=d_plain, len=5, keys=5, ms=1200), ev("input", 4000, d=d_code, len=6, keys=6, ms=1500), ev("click", 5200, d=D(testid="continue")),
                  ev("state", 6000, challenge=None, url="u")]
        steps = rec.condense(events)
        self.assertEqual([s["type"] for s in steps], ["click", "type", "type", "click"])
        flow_ = rec.synthesize_flow(steps, "t")
        self.assertEqual([s["type"] for s in flow_["steps"]], ["click", "type", "human", "click"])
        self.assertEqual(flow_["steps"][2]["kind"], "sensitive_input")  # the code field itself is still a person's

    def test_phantom_events_are_ignored_and_a_focus_click_folds_into_the_type_step(self):
        txt = {"tag": "input", "type": "text", "label": "Search term", "name": "q"}
        sel = {"tag": "select", "label": "Region", "cls": "plain"}
        chk = {"tag": "input", "type": "checkbox", "label": "I agree"}
        events = [ev("click", 1000, d=txt), ev("input", 1500, d=txt, len=4, keys=4, ms=800), ev("change", 2600, d=txt),            # text box: click folds into the type; its change event is only blur
                  ev("click", 3000, d=sel), ev("input", 3200, d=sel, len=0, keys=1, ms=0), ev("change", 3250, d=sel, opt="Americas"),  # select: its input event is not typing
                  ev("click", 4000, d=chk), ev("input", 4010, d=chk, len=0, keys=1, ms=0), ev("change", 4020, d=chk, checked=True)]
        steps = rec.condense(events)
        self.assertEqual([s["type"] for s in steps], ["type", "choose", "choose"])
        self.assertEqual(steps[0]["think_ms"], None)       # the folded click's think time (first event: none)
        self.assertEqual((steps[1]["opt"], steps[2]["checked"]), ("Americas", True))

    def test_typing_is_ordered_by_when_it_started_and_the_next_think_time_runs_from_its_end(self):
        a = {"tag": "input", "type": "text", "label": "A"}
        events = [ev("input", 1000, d=a, len=5, keys=5, ms=2000), ev("click", 3500, d=D(testid="go"))]   # typing 1.0s-3.0s, click at 3.5s
        steps = rec.condense(events)
        self.assertEqual([s["type"] for s in steps], ["type", "click"])
        self.assertEqual(steps[1]["think_ms"], 500)

    def test_scroll_bursts_merge(self):
        steps = rec.condense([ev("scroll", 1000, y=500, dy=500), ev("scroll", 1600, y=900, dy=400)])
        self.assertEqual((steps[0]["dy"], steps[0]["bursts"]), (900, 2))


class SynthesisTests(unittest.TestCase):
    def _session(self):
        return rec.condense([
            ev("nav", 50, url="https://example.net/start"),
            ev("click", 3000, d=D(testid="join", text="Join")),
            ev("input", 5000, d={"tag": "input", "type": "text", "label": "Search term", "name": "q"}, len=6, keys=6, ms=1800),
            ev("input", 7000, d={"tag": "input", "type": "email", "label": "Email", "name": "email"}, len=20, keys=20, ms=4000),
            ev("input", 9000, d={"tag": "input", "type": "password", "label": "Password", "name": "pw"}, len=12, keys=12, ms=3000),
            ev("input", 11000, d={"tag": "input", "name": "code", "autocomplete": "one-time-code", "label": "Verification code"}, len=6, keys=6, ms=1500),
            ev("click", 12500, d=D(testid="continue", text="Continue"))])

    def test_the_four_kinds_of_field_become_param_plan_human_human(self):
        f = rec.synthesize_flow(self._session(), "demo", "x")
        kinds = [(s["type"], s.get("source"), s.get("kind")) for s in f["steps"] if s["type"] in ("type", "human")]
        self.assertEqual(kinds[0], ("type", {"param": "search_term"}, None))
        self.assertEqual(kinds[1], ("type", {"plan": None, "field": "email"}, None))
        self.assertEqual([k[2] for k in kinds[2:]], ["sensitive_input", "sensitive_input"])
        self.assertEqual([u["needs"] for u in f["unbound"]], ["param", "plan key"])

    def test_nothing_typed_is_in_the_draft_and_it_is_never_approved(self):
        f = rec.synthesize_flow(self._session(), "demo", "x")
        for s in f["steps"]:
            self.assertNotIn("text", s) if s["type"] == "type" else None
            self.assertNotIn("value", s)
        self.assertFalse(f["approved"])

    def test_action_class_guess(self):
        mk = lambda **t: [{"type": "click", "target": t}]
        self.assertEqual(rec.guess_action_class(mk(testid="tweetButton")), "post")
        self.assertEqual(rec.guess_action_class(mk(testid="12345-follow")), "follow")
        self.assertEqual(rec.guess_action_class(mk(testid="like")), "like")
        self.assertEqual(rec.guess_action_class(mk(text="Create account")), "signup")
        self.assertEqual(rec.guess_action_class(mk(text="Sign in")), "login")
        self.assertEqual(rec.guess_action_class(mk(text="Home")), "browse")


APPROVED = {"approved": True, "approved_by": "operator", "approved_at": "2026-12-25T00:00:00Z"}


def F(steps, **kw):
    f = {"name": "t", "action_class": "like", "steps": steps, "unbound": []}
    f.update(kw)
    return f


class ExpectedKindsTests(unittest.TestCase):
    def test_only_expectable_kinds_seen_while_teaching_are_kept(self):
        evs = [ev("state", 1, challenge={"kind": "account_login_required"}), ev("state", 2, challenge={"kind": "verify_code"}), ev("state", 3, challenge={"kind": "captcha_image"}),
               ev("state", 4, challenge={"kind": "account_locked"}), ev("state", 5, challenge=None), ev("click", 6, d=D(testid="x"))]
        self.assertEqual(rec.seen_kinds(evs), ["account_login_required", "verify_code"])  # a captcha or a lock is never "expected"
        f = rec.synthesize_flow([], "t", expected_kinds=["verify_code", "captcha_image", "account_locked"])
        self.assertEqual(f["expected_kinds"], ["verify_code"])

    def test_a_flow_cannot_expect_a_challenge_or_a_lock(self):
        s = [{"type": "click", "selectors": [{"by": "testid", "value": "x"}]}]
        self.assertEqual(flow.validate_flow(F(s, expected_kinds=["verify_code", "account_login_required"])), [])
        for bad in ("captcha_image", "account_locked", "rate_limited", "arkose_puzzle", "network_blocked"):
            self.assertTrue(any("may not be expected" in p for p in flow.validate_flow(F(s, expected_kinds=[bad]))), bad)


class FlowSafetyTests(unittest.TestCase):
    def test_only_an_operator_approved_flow_counts(self):
        self.assertTrue(flow.is_approved(F([], **APPROVED)))
        for bad in ({}, {"approved": True}, {"approved": True, "approved_by": "assistant", "approved_at": "x"}, {"approved": True, "approved_by": "operator"}):
            self.assertFalse(flow.is_approved(F([], **bad)), bad)

    def test_signup_and_login_flows_are_never_replayable(self):
        for cls in ("signup", "login"):
            self.assertTrue(any("never replayed" in p for p in flow.validate_flow(F([{"type": "click", "selectors": [{"by": "testid", "value": "x"}]}], action_class=cls))))
        self.assertEqual(flow.validate_flow(F([{"type": "click", "selectors": [{"by": "testid", "value": "x"}]}])), [])

    def test_a_type_step_may_not_carry_literal_text(self):
        step = {"type": "type", "selectors": [{"by": "label", "value": "Q"}], "source": {"param": "q"}, "text": "hunter2"}
        self.assertTrue(any("literal text" in p for p in flow.validate_flow(F([step]))))
        self.assertTrue(any("no source" in p for p in flow.validate_flow(F([{"type": "type", "selectors": [{"by": "label", "value": "Q"}]}]))))

    def test_goto_must_pass_the_allowlist_and_keys_are_limited(self):
        allow = lambda u: u.startswith("https://x.com/")
        self.assertTrue(any("allowlist" in p for p in flow.validate_flow(F([{"type": "goto", "url": "https://evil.example/"}]), allow)))
        self.assertEqual(flow.validate_flow(F([{"type": "goto", "url": "https://x.com/home"}]), allow), [])
        self.assertTrue(any("not allowed" in p for p in flow.validate_flow(F([{"type": "press", "key": "a"}]))))

    def test_every_missing_binding_is_reported_and_nothing_partial_is_allowed(self):
        steps = [{"type": "type", "selectors": [{"by": "label", "value": "Q"}], "source": {"param": "q"}},
                 {"type": "type", "selectors": [{"by": "label", "value": "E"}], "source": {"plan": None, "field": "email"}},
                 {"type": "type", "selectors": [{"by": "label", "value": "N"}], "source": {"plan": "name", "field": "name"}}]
        with self.assertRaises(ValueError) as cm:
            flow.bind_values(F(steps), params={}, plan={})
        msg = str(cm.exception)
        self.assertIn("param 'q'", msg)
        self.assertIn("UNMAPPED plan field 'email'", msg)
        self.assertIn("plan key 'name'", msg)
        self.assertEqual(flow.bind_values(F(steps[:1] + steps[2:]), params={"q": "maple"}, plan={"name": "Demo"}), {0: "maple", 1: "Demo"})

    def test_locator_specs_and_quoting(self):
        self.assertEqual(flow.locator_spec({"by": "testid", "value": 'a"b'}), ("locator", ('[data-testid="a\\"b"]',), {}))
        self.assertEqual(flow.locator_spec({"by": "role", "role": "button", "name": "Like"}), ("get_by_role", ("button",), {"name": "Like"}))
        self.assertEqual(flow.locator_spec({"by": "href", "value": "/home"})[1], ('a[href="/home"]',))
        with self.assertRaises(ValueError):
            flow.locator_spec({"by": "xpath", "value": "//a"})

    def test_a_sensitive_input_step_holds_only_while_its_field_is_there_and_empty(self):
        self.assertTrue(flow.field_needs_person(True, 0))
        self.assertTrue(flow.field_needs_person(True, None))   # cannot tell: ask the person
        self.assertFalse(flow.field_needs_person(True, 6))     # already filled
        self.assertFalse(flow.field_needs_person(False, None)) # the page moved on

    def test_a_click_right_after_a_human_step_is_marked_skippable(self):
        pw = {"tag": "input", "type": "password", "label": "Password", "name": "pw"}
        steps = rec.condense([ev("input", 1000, d=pw, len=8, keys=8, ms=1500), ev("click", 4000, d=D(testid="submit")), ev("click", 6000, d=D(testid="later"))])
        fl = rec.synthesize_flow(steps, "t")["steps"]
        self.assertEqual([(s["type"], bool(s.get("after_human"))) for s in fl], [("human", False), ("click", True), ("click", False)])

    def test_a_learned_human_field_step_carries_its_selectors(self):
        steps = rec.condense([ev("input", 1000, d={"tag": "input", "type": "password", "label": "Password", "name": "pw"}, len=9, keys=9, ms=2000)])
        h = rec.synthesize_flow(steps, "t")["steps"][0]
        self.assertEqual((h["type"], h["kind"]), ("human", "sensitive_input"))
        self.assertTrue(h["selectors"])
        self.assertNotIn("source", h)

    def test_pace_is_never_faster_than_a_person(self):
        for _ in range(200):
            p = flow.pace({"think_ms": 2000})
            self.assertTrue(0.4 <= p <= 8.0)
            self.assertGreaterEqual(flow.pace({"think_ms": 50}), 0.4)
            self.assertLessEqual(flow.pace({"think_ms": 90000}), 8.0)


if __name__ == "__main__":
    unittest.main()
