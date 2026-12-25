"""Tests for the generic challenge identifier (tools/browser-farm-kit/farmkit_challenge.py). Pure: a page snapshot in, a finding out; no browser, no network, nothing is ever answered or solved.
    python3 -B -I -m unittest discover -s tools/browser-farm-kit/tests -p 'test_*.py'
UNRUN until the operator allows tests (2026-12-24).
"""
import importlib.util
import unittest
from pathlib import Path

_KIT = Path(__file__).resolve().parents[1]
_spec = importlib.util.spec_from_file_location("farmkit_challenge", str(_KIT / "farmkit_challenge.py"))
fxc = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(fxc)
LONG = "x" * 3000


def snap(**kw):
    base = {"url": "https://x.com/home", "title": "Home / X", "body_len": 3000, "body_head": "", "dialogs": [], "headings": [], "inputs": [], "frames": [], "markers": [],
            "has_timeline": True, "login_button": False, "logged_in_nav": True}
    base.update(kw)
    return base


def kind(s, **kw):
    f = fxc.classify(s, **kw)
    return f["kind"] if f else None


class IdentifyTests(unittest.TestCase):
    def test_normal_pages_are_nothing(self):
        self.assertIsNone(kind(snap()))
        self.assertIsNone(kind(snap(url="https://old.reddit.com/r/games", title="games", has_timeline=False, logged_in_nav=False)))

    def test_content_that_mentions_challenges_is_not_a_challenge(self):
        s = snap(body_head="press and hold, verify you are human, select all images, rate limit exceeded, account suspended, sign in to confirm you're not a bot")
        self.assertIsNone(kind(s))  # a long page: only dialogs, headings and the title count

    def test_widgets(self):
        f = lambda src, w=300, h=300, vis=True: snap(has_timeline=False, body_len=300, frames=[{"src": src, "w": w, "h": h, "visible": vis}])
        self.assertEqual(kind(f("https://www.google.com/recaptcha/api2/bframe?k=1", 400, 580)), "captcha_image")
        self.assertEqual(kind(f("https://www.google.com/recaptcha/api2/anchor?k=1&size=normal", 304, 78)), "captcha_checkbox")
        self.assertEqual(kind(f("https://www.google.com/recaptcha/api2/anchor?k=1&size=invisible", 256, 60)), "invisible_captcha_badge")
        self.assertFalse(fxc.classify(f("https://www.google.com/recaptcha/api2/anchor?size=invisible", 256, 60))["blocking"])
        self.assertEqual(kind(f("https://newassets.hcaptcha.com/captcha/v1/abc/hcaptcha-challenge.html")), "captcha_image")
        self.assertEqual(kind(f("https://challenges.cloudflare.com/cdn-cgi/challenge-platform/turnstile/if/ov2", 300, 65)), "captcha_turnstile")
        self.assertEqual(kind(f("https://client-api.arkoselabs.com/fc/gc/?token=1")), "arkose_puzzle")
        self.assertEqual(kind(f("https://geo.captcha-delivery.com/captcha/?initialCid=1")), "captcha_slider")
        self.assertIsNone(kind(f("https://www.google.com/recaptcha/api2/bframe", 400, 580, vis=False)))  # a hidden frame is not a challenge on screen
        self.assertEqual(kind(f("https://example.net/captcha/widget")), "unknown_challenge")

    def test_widgetless_wording_only_in_the_right_places(self):
        short = lambda text: snap(has_timeline=False, body_len=400, body_head=text, title="")
        self.assertEqual(kind(short("Press & hold the button")), "captcha_press_hold")
        self.assertEqual(kind(short("Drag the slider to complete the puzzle")), "captcha_slider")
        self.assertEqual(kind(short("Select 2 objects that are the same shape")), "captcha_image")
        self.assertEqual(kind(short("Verify you are human")), "captcha_checkbox")
        self.assertEqual(kind(snap(dialogs=[{"text": "Select all images with traffic lights", "area": 0.3, "buttons": ["Verify"]}])), "captcha_image")

    def test_cloudflare_interstitial_and_status_codes(self):
        self.assertEqual(kind(snap(title="Just a moment...", has_timeline=False, body_len=200, body_head="Checking your browser")), "interstitial_cloudflare")
        self.assertEqual(kind(snap(has_timeline=False, body_len=100, body_head=""), status=429), "rate_limited")
        self.assertEqual(kind(snap(has_timeline=False, body_len=100, body_head="Access denied"), status=403), "network_blocked")
        self.assertEqual(kind(snap(has_timeline=False, body_len=100, body_head="", url="https://www.google.com/sorry/index"), status=429), "rate_limited")
        self.assertEqual(kind(snap(has_timeline=False, body_len=100, body_head="Our systems have detected unusual traffic from your computer network")), "unusual_traffic")
        self.assertEqual(kind(snap(has_timeline=False, body_len=100, body_head="Sign in to confirm you\u2019re not a bot")), "bot_check_signin")

    def test_verification_kinds(self):
        inp = lambda **k: snap(has_timeline=False, logged_in_nav=False, body_len=300, inputs=[k])
        self.assertEqual(kind(inp(type="text", ac="one-time-code", name="code", ph="")), "verify_code")
        self.assertEqual(kind(snap(has_timeline=False, body_len=300, body_head="Enter the code from your authentication app", inputs=[{"type": "text", "ac": "one-time-code", "name": "", "ph": ""}])), "verify_2fa")
        self.assertEqual(kind(inp(type="tel", ac="tel", name="phone", ph="")), "verify_phone")
        self.assertEqual(kind(snap(has_timeline=True, body_len=3000, dialogs=[{"text": "Enter your password to continue", "area": 0.2, "buttons": []}], inputs=[{"type": "password", "ac": "", "name": "", "ph": ""}])), "reauth_password")
        self.assertEqual(kind(snap(has_timeline=False, logged_in_nav=False, body_len=300, inputs=[{"type": "password", "ac": "", "name": "", "ph": ""}])), "account_login_required")
        self.assertEqual(kind(snap(has_timeline=False, body_len=300, body_head="Help us keep your account safe. Confirm it's you.")), "account_unusual_activity")
        self.assertEqual(kind(snap(has_timeline=False, body_len=300, body_head="Confirm your age to continue")), "age_gate")

    def test_login_states(self):
        self.assertEqual(kind(snap(url="https://x.com/i/flow/login", has_timeline=False, logged_in_nav=False, body_len=800)), "account_login_required")
        self.assertEqual(kind(snap(login_button=True, dialogs=[{"text": "Sign in to X. Log in. Create account", "area": 0.4, "buttons": ["Log in"]}])), "login_wall_overlay")
        self.assertIsNone(kind(snap(login_button=True)))  # a login button beside a normal timeline is not a wall

    def test_a_login_url_is_a_whole_path_segment_not_a_substring(self):
        base = dict(has_timeline=False, logged_in_nav=False, body_len=800)
        for ok in ("https://x.com/login", "https://x.com/login/", "https://x.com/i/flow/login", "https://x.com/login?redirect=1", "https://reddit.com/account/login/"):
            self.assertEqual(kind(snap(url=ok, **base)), "account_login_required", ok)
        for notlogin in ("https://example.org/c/loginwall", "https://example.org/loginhelp", "https://example.org/blog/login-tips", "https://example.org/mylogin"):
            self.assertIsNone(kind(snap(url=notlogin, **base)), notlogin)

    def test_account_stops_and_the_viewed_profile_exception(self):
        self.assertEqual(kind(snap(has_timeline=False, body_len=200, body_head="Your account has been locked")), "account_locked")
        self.assertEqual(kind(snap(has_timeline=False, body_len=200, body_head="Your account is suspended")), "account_suspended")
        self.assertEqual(kind(snap(has_timeline=False, body_len=200, body_head="Your account is temporarily restricted")), "account_restricted")
        self.assertEqual(kind(snap(url="https://x.com/account/access", has_timeline=False, body_len=200)), "account_locked")
        other = snap(url="https://x.com/somebody", has_timeline=False, body_len=300, body_head="Account suspended. X suspends accounts which violate the X Rules.")
        self.assertEqual(kind(other, own_handle="ourhandle"), "viewed_profile_unavailable")
        self.assertFalse(fxc.classify(other, own_handle="ourhandle")["blocking"])
        own = dict(other, url="https://x.com/ourhandle")
        self.assertEqual(kind(own, own_handle="ourhandle"), "account_suspended")

    def test_unknown_own_handle_never_turns_a_viewed_profile_into_a_block(self):
        other = snap(url="https://x.com/somebody", has_timeline=False, body_len=300, body_head="Account suspended")
        self.assertEqual(kind(other, own_handle=""), "viewed_profile_unavailable")
        self.assertEqual(kind(snap(url="https://x.com/home", has_timeline=False, body_len=200, body_head="Your account is suspended"), own_handle=""), "account_suspended")

    def test_login_dialog_on_other_sites(self):
        self.assertEqual(kind(snap(url="https://www.tiktok.com/tag/x", dialogs=[{"text": "Log in to TikTok. Use phone / email / username", "area": 0.5, "buttons": []}], login_button=False)), "login_wall_overlay")

    def test_notes_and_errors(self):
        self.assertEqual(kind(snap(dialogs=[{"text": "Before you continue to YouTube. Reject all. Accept all", "area": 0.5, "buttons": []}])), "consent_wall")
        self.assertEqual(kind(snap(dialogs=[{"text": "This post may contain potentially sensitive content", "area": 0.3, "buttons": []}])), "sensitive_content_gate")
        self.assertEqual(kind(snap(has_timeline=False, body_len=200, body_head="Something went wrong. Try reloading.")), "error_generic")
        self.assertEqual(kind(snap(has_timeline=False, body_len=300, body_head="Security check required. Your request looks automated.")), "unknown_challenge")

    def test_every_finding_has_policy_steps_and_evidence(self):
        self.assertEqual(set(fxc.SEVERITY), set(fxc.CATALOG))
        for k, c in fxc.CATALOG.items():
            self.assertIn(c["policy"]["action"], ("hold", "auto_wait", "cooldown", "stop", "retry", "note"), k)
            self.assertTrue(c["human"] and c["clears_when"] and c["label"], k)
        f = fxc.classify(snap(has_timeline=False, body_len=200, body_head="Press and hold"))
        self.assertTrue(f["evidence"] and f["human"] and f["policy"]["action"] == "hold" and f["blocking"])
        self.assertIn("captcha_press_hold", fxc.catalog_markdown())

    def test_the_most_severe_kind_wins_and_the_rest_are_listed(self):
        s = snap(has_timeline=False, body_len=300, body_head="Your account has been locked. Verify you are human.")
        f = fxc.classify(s)
        self.assertEqual(f["kind"], "account_locked")
        self.assertIn("captcha_checkbox", f["others"])


if __name__ == "__main__":
    unittest.main()
