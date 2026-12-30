"""Tests for the Discord webhook sender (farmkit_discord.py). The only server it ever talks to here is a loopback one started by the test: Discord itself is never contacted.
    python3 -B -I -m unittest discover -s tools/browser-farm-kit/tests -p 'test_*.py'
Focus: the webhook address is a secret (never in an error, a result or a log line), nothing can ping the whole server, and rate limits are honoured, not fought.
"""
import importlib.util
import json
import os
import stat
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

_KIT = Path(__file__).resolve().parents[1]
_spec = importlib.util.spec_from_file_location("farmkit_discord", str(_KIT / "farmkit_discord.py"))
dc = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(dc)

TOKEN = "SECRETtokenSECRETtokenSECRETtoken_-"  # secret-scan: allow a made-up value; the test proves redact() hides it
HOOK_ID = "123456789012345678"


class FakeDiscord:
    """A loopback webhook receiver that answers from a script of (status, body, headers) and records what it was sent."""

    def __init__(self, script):
        self.script, self.seen = list(script), []
        outer = self

        class H(BaseHTTPRequestHandler):
            def do_POST(self):
                n = int(self.headers.get("Content-Length", 0))
                outer.seen.append({"path": self.path, "body": json.loads(self.rfile.read(n) or b"{}"), "ua": self.headers.get("User-Agent", ""), "ctype": self.headers.get("Content-Type", "")})
                status, body, headers = outer.script.pop(0) if outer.script else (200, {"id": "1", "channel_id": "2"}, {})
                data = json.dumps(body).encode()
                self.send_response(status)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                for k, v in headers.items():
                    self.send_header(k, v)
                self.end_headers()
                self.wfile.write(data)

            def log_message(self, *a):
                pass

        self.srv = HTTPServer(("127.0.0.1", 0), H)
        self.url = f"http://127.0.0.1:{self.srv.server_address[1]}/api/webhooks/{HOOK_ID}/{TOKEN}"
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()

    def close(self):
        self.srv.shutdown()
        self.srv.server_close()


class AddressTests(unittest.TestCase):
    def test_only_real_discord_webhook_addresses_pass(self):
        ok = f"https://discord.com/api/webhooks/{HOOK_ID}/{TOKEN}"
        self.assertEqual(dc.parse_webhook(ok), ("discord", HOOK_ID))
        self.assertEqual(dc.parse_webhook(f"https://discordapp.com/api/webhooks/{HOOK_ID}/{TOKEN}")[0], "discord")
        for bad in ("", "https://evil.example/api/webhooks/%s/%s" % (HOOK_ID, TOKEN), f"http://discord.com/api/webhooks/{HOOK_ID}/{TOKEN}",
                    f"https://discord.com/api/webhooks/{HOOK_ID}", f"https://discord.com.evil.example/api/webhooks/{HOOK_ID}/{TOKEN}", "https://discord.com/api/webhooks/abc/def"):
            with self.assertRaises(dc.WebhookError, msg=bad):
                dc.parse_webhook(bad)

    def test_loopback_is_refused_unless_a_test_allows_it(self):
        u = f"http://127.0.0.1:19/api/webhooks/{HOOK_ID}/{TOKEN}"
        with self.assertRaises(dc.WebhookError):
            dc.parse_webhook(u)
        self.assertEqual(dc.parse_webhook(u, allow_loopback=True)[0], "loopback")

    def test_redact_shows_the_id_and_never_the_token(self):
        r = dc.redact(f"https://discord.com/api/webhooks/{HOOK_ID}/{TOKEN}")
        self.assertIn(HOOK_ID, r)
        self.assertNotIn(TOKEN, r)
        self.assertNotIn("SECRET", dc.redact("garbage SECRET"))


class LoadTests(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.TemporaryDirectory()
        self.f = os.path.join(self.d.name, "hook")
        self.url = f"https://discord.com/api/webhooks/{HOOK_ID}/{TOKEN}"
        os.environ.pop("FK_TEST_HOOK", None)

    def tearDown(self):
        os.environ.pop("FK_TEST_HOOK", None)
        self.d.cleanup()

    def write(self, mode):
        with open(self.f, "w") as fh:
            fh.write(self.url + "\n")
        os.chmod(self.f, mode)

    def test_a_private_file_is_read(self):
        self.write(0o600)
        self.assertEqual(dc.load_webhook(self.f, env_name="FK_TEST_HOOK"), self.url)

    def test_a_file_other_users_can_read_is_refused_without_printing_it(self):
        for mode in (0o644, 0o640, 0o604):
            self.write(mode)
            with self.assertRaises(dc.WebhookError) as cm:
                dc.load_webhook(self.f, env_name="FK_TEST_HOOK")
            self.assertIn("chmod 600", str(cm.exception))
            self.assertNotIn(TOKEN, str(cm.exception))

    def test_the_environment_wins_and_is_checked(self):
        os.environ["FK_TEST_HOOK"] = self.url
        self.assertEqual(dc.load_webhook(None, env_name="FK_TEST_HOOK"), self.url)
        os.environ["FK_TEST_HOOK"] = "https://evil.example/x"
        with self.assertRaises(dc.WebhookError):
            dc.load_webhook(None, env_name="FK_TEST_HOOK")

    def test_nothing_configured_says_how(self):
        with self.assertRaises(dc.WebhookError) as cm:
            dc.load_webhook(os.path.join(self.d.name, "absent"), env_name="FK_TEST_HOOK")
        self.assertIn("no webhook configured", str(cm.exception))
        self.assertTrue(stat.S_ISREG(os.stat(os.path.join(self.d.name)).st_mode) is False)


class PayloadTests(unittest.TestCase):
    def test_nothing_can_be_pinged(self):
        p = dc.build_payload("@everyone @here <@123> <@&456> hello")
        self.assertEqual(p["allowed_mentions"], {"parse": []})

    def test_empty_oversized_and_non_text_are_refused(self):
        for bad in ("", "   ", None, 5, ["a"], "x" * 2001):
            with self.assertRaises(dc.WebhookError, msg=repr(bad)[:30]):
                dc.build_payload(bad)
        self.assertEqual(len(dc.build_payload("x" * 2000)["content"]), 2000)

    def test_a_display_name_is_trimmed(self):
        self.assertEqual(len(dc.build_payload("hi", username="n" * 200)["username"]), 80)


class PostTests(unittest.TestCase):
    def run_post(self, script, **kw):
        srv = FakeDiscord(script)
        self.addCleanup(srv.close)
        sleeps = []
        try:
            res = dc.post(srv.url, kw.pop("content", "Update 1.2 is live"), allow_loopback=True, sleep=sleeps.append, **kw)
            return srv, sleeps, res, None
        except dc.WebhookError as e:
            return srv, sleeps, None, e

    def test_a_post_sends_text_only_with_no_pings_and_an_honest_agent(self):
        srv, _, res, err = self.run_post([(200, {"id": "999", "channel_id": "888"}, {})])
        self.assertIsNone(err)
        self.assertEqual((res["id"], res["channel_id"]), ("999", "888"))
        self.assertNotIn(TOKEN, json.dumps(res))
        req = srv.seen[0]
        self.assertIn("wait=true", req["path"])
        self.assertEqual(req["body"]["content"], "Update 1.2 is live")
        self.assertEqual(req["body"]["allowed_mentions"], {"parse": []})
        self.assertTrue(req["ua"].startswith("farmkit-discord/"))
        self.assertEqual(req["ctype"], "application/json")

    def test_a_rate_limit_is_waited_out_then_retried(self):
        srv, sleeps, res, err = self.run_post([(429, {"retry_after": 1.5}, {}), (200, {"id": "7", "channel_id": "8"}, {})])
        self.assertIsNone(err)
        self.assertEqual(len(srv.seen), 2)
        self.assertEqual(len(sleeps), 1)
        self.assertGreaterEqual(sleeps[0], 1.5)

    def test_a_rate_limit_longer_than_we_will_wait_stops_and_says_so(self):
        srv, sleeps, res, err = self.run_post([(429, {"retry_after": 120}, {})])
        self.assertIsNotNone(err)
        self.assertIn("rate limited", str(err))
        self.assertEqual(sleeps, [])
        self.assertEqual(len(srv.seen), 1)

    def test_repeated_rate_limits_give_up_after_the_retry_limit(self):
        srv, sleeps, res, err = self.run_post([(429, {"retry_after": 0.1}, {})] * 5, retries=2)
        self.assertIsNotNone(err)
        self.assertEqual(len(srv.seen), 3)

    def test_a_deleted_webhook_and_a_server_error_are_reported_plainly(self):
        _, _, _, err = self.run_post([(404, {"message": "Unknown Webhook"}, {})])
        self.assertIn("does not exist", str(err))
        _, _, _, err = self.run_post([(500, {}, {})])
        self.assertIn("refused", str(err))

    def test_no_error_message_ever_contains_the_token(self):
        for script in ([(404, {}, {})], [(500, {}, {})], [(429, {"retry_after": 999}, {})]):
            _, _, _, err = self.run_post(script)
            self.assertNotIn(TOKEN, str(err))

    def test_an_unreachable_server_is_an_error_not_a_crash(self):
        url = f"http://127.0.0.1:19/api/webhooks/{HOOK_ID}/{TOKEN}"
        with self.assertRaises(dc.WebhookError) as cm:
            dc.post(url, "hi", allow_loopback=True, timeout=1, sleep=lambda s: None)
        self.assertIn("could not reach", str(cm.exception))
        self.assertNotIn(TOKEN, str(cm.exception))

    def test_a_bad_address_never_reaches_the_network(self):
        with self.assertRaises(dc.WebhookError):
            dc.post("https://evil.example/api/webhooks/%s/%s" % (HOOK_ID, TOKEN), "hi", sleep=lambda s: None)


if __name__ == "__main__":
    unittest.main()
