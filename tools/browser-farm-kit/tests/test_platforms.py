"""Tests for the per-platform rules and the publish gate (farmkit_platforms.py). Pure: no network, no browser.
    python3 -B -I -m unittest discover -s tools/browser-farm-kit/tests -p 'test_*.py'
Focus: the safety properties (children, personal data, disclosure, manipulation) and that the gate can only be passed by the operator's own approval fields.
"""
import datetime
import importlib.util
import unittest
from pathlib import Path

_KIT = Path(__file__).resolve().parents[1]
_spec = importlib.util.spec_from_file_location("farmkit_platforms", str(_KIT / "farmkit_platforms.py"))
pf = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pf)


def codes(findings, level=None):
    return {f["code"] for f in findings if level is None or f["level"] == level}


class LengthTests(unittest.TestCase):
    def test_x_counts_a_link_as_23_and_wide_characters_double(self):
        self.assertEqual(pf.x_weighted_length("hi " + "https://example.org/a/very/long/path/that/goes/on/and/on"), 3 + 23)
        self.assertEqual(pf.x_weighted_length("日本"), 4)
        self.assertEqual(pf.x_weighted_length("abc"), 3)

    def test_a_link_that_starts_another_link_does_not_cut_it(self):
        t = "https://a.example/x and https://a.example/x/y"
        self.assertEqual(pf.x_weighted_length(t), 23 + len(" and ") + 23)

    def test_limits_come_from_the_table_and_can_be_overridden(self):
        self.assertTrue(codes(pf.lint("x", "a" * 281), "error") & {"TOO_LONG"})
        self.assertFalse(codes(pf.lint("x", "a" * 281, limits={"text_max": 4000}), "error") & {"TOO_LONG"})
        self.assertEqual(pf.limit_for("roblox", "description"), 1000)
        self.assertEqual(pf.limit_for("roblox", "shout"), 255)

    def test_every_platform_row_admits_it_is_unverified(self):
        for name, row in pf.PLATFORMS.items():
            self.assertIs(row["verified"], False, name)
            self.assertTrue(row["check_at"], name)

    def test_unknown_platform_is_refused(self):
        with self.assertRaises(ValueError):
            pf.lint("myspace", "hello")


class TitleTests(unittest.TestCase):
    def test_reddit_and_youtube_need_a_title_within_their_limit(self):
        self.assertIn("TITLE_REQUIRED", codes(pf.lint("reddit", "body"), "error"))
        self.assertIn("TITLE_TOO_LONG", codes(pf.lint("reddit", "body", title="t" * 301), "error"))
        self.assertIn("TITLE_TOO_LONG", codes(pf.lint("youtube", "d", title="t" * 101), "error"))
        self.assertEqual(codes(pf.lint("reddit", "body", title="A real title"), "error"), set())

    def test_empty_is_an_error_and_stops_there(self):
        self.assertEqual(codes(pf.lint("x", "   ")), {"EMPTY"})


class DisclosureTests(unittest.TestCase):
    def test_a_whole_token_counts_and_a_lookalike_does_not(self):
        self.assertTrue(pf.has_disclosure("new skin #ad"))
        self.assertTrue(pf.has_disclosure("Sponsored by a friend"))
        self.assertFalse(pf.has_disclosure("#addons are here"))
        self.assertFalse(pf.has_disclosure("a bad idea"))

    def test_sponsored_without_a_label_is_an_error_with_one_it_passes(self):
        self.assertIn("DISCLOSURE_MISSING", codes(pf.lint("x", "try this game", sponsored=True), "error"))
        self.assertNotIn("DISCLOSURE_MISSING", codes(pf.lint("x", "try this game #ad", sponsored=True), "error"))
        self.assertIn("DISCLOSURE_MISSING", codes(pf.lint("x", "buy here", affiliate=True), "error"))

    def test_a_label_without_the_flag_is_noticed(self):
        self.assertIn("DISCLOSURE_UNMARKED", codes(pf.lint("x", "this is #sponsored"), "warn"))

    def test_the_platforms_own_setting_is_reminded(self):
        self.assertIn("PLATFORM_DISCLOSURE_SETTING", codes(pf.lint("tiktok", "x #ad", sponsored=True), "warn"))


class ChildSafetyTests(unittest.TestCase):
    PRIVATE = ["dm me for the code", "add me on snapchat", "message me privately: private message me", "join my whatsapp group", "find us on Telegram"]
    ASKS = ["how old are you?", "what is your real name", "what's your school", "send me a pic of your build", "where do you live"]

    def test_inviting_children_into_private_contact_is_an_error_for_a_mixed_audience(self):
        for t in self.PRIVATE:
            self.assertIn("PRIVATE_CONTACT", codes(pf.lint("x", t, audience="mixed"), "error"), t)
            self.assertIn("PRIVATE_CONTACT", codes(pf.lint("x", t, audience="general"), "warn"), t)

    def test_asking_for_personal_data_is_an_error_for_a_mixed_audience(self):
        for t in self.ASKS:
            self.assertIn("PERSONAL_DATA_ASK", codes(pf.lint("discord", t, audience="mixed"), "error"), t)

    def test_gambling_wording_is_for_review_not_silent(self):
        self.assertIn("GAMBLING_LANGUAGE", codes(pf.lint("x", "open the loot box and win", audience="mixed"), "error"))
        self.assertNotIn("GAMBLING_LANGUAGE", codes(pf.lint("x", "a new area with a tower to climb", audience="mixed")))

    def test_snap_building_in_a_devlog_is_not_a_chat_app(self):
        self.assertEqual(codes(pf.lint("x", "parts now snap to the grid", audience="mixed"), "error"), set())

    def test_mixed_audience_reminds_that_the_platform_is_13_plus(self):
        self.assertIn("MIN_AGE", codes(pf.lint("discord", "new update", audience="mixed"), "warn"))
        self.assertNotIn("MIN_AGE", codes(pf.lint("roblox", "new update", audience="mixed")))

    def test_youtube_for_a_mixed_audience_reminds_about_made_for_kids(self):
        self.assertIn("YOUTUBE_MADE_FOR_KIDS", codes(pf.lint("youtube", "d", title="t", audience="mixed"), "warn"))


class ScamAndManipulationTests(unittest.TestCase):
    def test_free_robux_is_always_an_error_and_never_overridable(self):
        for t in ["FREE ROBUX here", "robux generator", "get robux free now", "gift card giveaway code"]:
            f = pf.lint("x", t)
            self.assertIn("FREE_ROBUX", codes(f, "error"), t)
            self.assertIn("FREE_ROBUX", codes(pf.blocking(f, acked=["FREE_ROBUX"])), t)

    def test_engagement_trading_is_an_error(self):
        for t in ["f4f", "follow for follow!", "sub 4 sub", "like for like", "retweet to win a prize"]:
            self.assertIn("ENGAGEMENT_TRADE", codes(pf.lint("x", t), "error"), t)

    def test_personal_contact_details_never_go_in_a_post(self):
        self.assertIn("EMAIL_IN_TEXT", codes(pf.lint("x", "write to someone@example.org"), "error"))
        self.assertIn("PHONE_IN_TEXT", codes(pf.lint("x", "call +1 (555) 123-4567 now"), "error"))

    def test_a_games_address_is_not_a_phone_number_or_a_mention_or_a_tag(self):
        t = "Play: https://www.roblox.com/games/1234567890/Cool-Obby and https://www.youtube.com/@name#top"
        self.assertEqual(codes(pf.lint("x", t, audience="mixed"), "error"), set())
        self.assertNotIn("MANY_MENTIONS", codes(pf.lint("x", t + " https://a.example/@a https://a.example/@b https://a.example/@c https://a.example/@d")))
        self.assertIn("PHONE_IN_TEXT", codes(pf.lint("x", "call 555 123 4567 or see https://e.example/1234567890"), "error"))

    def test_dates_and_big_counts_are_not_phone_numbers(self):
        self.assertFalse(pf.has_phone_number("update on 2026-12-29 at noon"))
        self.assertFalse(pf.has_phone_number("1 000 000 000 visits"))
        self.assertFalse(pf.has_phone_number("1.2.3.4"))

    def test_discord_mass_ping_is_an_error(self):
        self.assertIn("DISCORD_MASS_PING", codes(pf.lint("discord", "@everyone new update"), "error"))
        self.assertIn("DISCORD_MASS_PING", codes(pf.lint("discord", "@here now"), "error"))

    def test_shouting_and_shorteners_and_mentions_are_warnings(self):
        self.assertIn("SHOUTING", codes(pf.lint("x", "THIS IS THE BEST UPDATE EVER MADE IN THE WORLD"), "warn"))
        self.assertIn("LINK_SHORTENER", codes(pf.lint("x", "see https://bit.ly/abc"), "warn"))
        self.assertIn("MANY_MENTIONS", codes(pf.lint("x", "@a @b @c @d hello"), "warn"))
        self.assertIn("MANY_HASHTAGS", codes(pf.lint("x", "#a #b #c go"), "warn"))
        self.assertIn("HASHTAGS_UNUSED", codes(pf.lint("reddit", "b #tag", title="T"), "warn"))


class RobloxTextTests(unittest.TestCase):
    def test_links_to_other_sites_do_not_belong_in_roblox_text(self):
        f = pf.lint("roblox", "join us https://discord.gg/abcdef")
        self.assertIn("ROBLOX_OFF_PLATFORM_LINK", codes(f, "error"))
        self.assertIn("ROBLOX_OFF_PLATFORM_LINK", pf.OVERRIDABLE)

    def test_the_word_discord_is_noticed(self):
        self.assertIn("ROBLOX_DISCORD_WORD", codes(pf.lint("roblox", "find us on discord"), "warn"))

    def test_a_plain_update_passes(self):
        self.assertEqual(codes(pf.lint("roblox", "Update 1.2: a new tower and two new pets!", audience="mixed")), set())


class OverrideTests(unittest.TestCase):
    def test_only_the_listed_codes_can_be_acknowledged(self):
        f = pf.lint("x", "a" * 300 + " free robux")
        left = codes(pf.blocking(f, acked=["TOO_LONG", "FREE_ROBUX", "NOT_A_CODE"]))
        self.assertEqual(left, {"FREE_ROBUX"})


class GateTests(unittest.TestCase):
    def good(self, **kw):
        d = {"id": "d1", "platform": "x", "profile": "fx-a", "kind": "post", "text": "A new update is live", "approved": True, "approved_by": "operator", "approved_at": "2026-12-29T10:00:00Z"}
        d.update(kw)
        return d

    def test_an_approved_clean_draft_passes(self):
        self.assertEqual(pf.draft_problems(self.good(), profile="fx-a"), [])

    def test_an_unapproved_or_wrongly_approved_draft_never_passes(self):
        for bad in ({"approved": False}, {"approved_by": "script"}, {"approved_at": ""}, {"approved_by": ""}):
            self.assertTrue(any("not approved" in p for p in pf.draft_problems(self.good(**bad))), bad)

    def test_posted_attempted_and_scheduled_drafts_are_held_back(self):
        self.assertTrue(any("already posted" in p for p in pf.draft_problems(self.good(posted_at="2026-12-29T11:00:00Z"))))
        self.assertTrue(any("cut off" in p for p in pf.draft_problems(self.good(attempted_at="2026-12-29T11:00:00Z"))))
        now = datetime.datetime(2026, 12, 29, 9, 0)
        self.assertTrue(any("scheduled" in p for p in pf.draft_problems(self.good(not_before="2026-12-29T12:00:00Z"), now=now)))
        self.assertEqual(pf.draft_problems(self.good(not_before="2026-12-29T08:00:00Z"), now=now), [])

    def test_a_draft_for_another_profile_is_refused(self):
        self.assertTrue(any("assigned to profile" in p for p in pf.draft_problems(self.good(), profile="fx-b")))

    def test_lint_errors_block_and_an_overridable_one_can_be_acknowledged(self):
        long = self.good(text="a" * 300)
        self.assertTrue(any(p.startswith("TOO_LONG") for p in pf.draft_problems(long)))
        self.assertEqual(pf.draft_problems({**long, "acked": ["TOO_LONG"]}), [])
        scam = self.good(text="free robux inside", acked=["FREE_ROBUX"])
        self.assertTrue(any(p.startswith("FREE_ROBUX") for p in pf.draft_problems(scam)))

    def test_a_duplicate_of_a_recent_text_is_refused(self):
        self.assertTrue(any("same text" in p for p in pf.draft_problems(self.good(), recent_texts=["  a NEW update is live "])))

    def test_a_duplicate_is_also_found_by_fingerprint_alone(self):
        h = pf.text_hash("A new update is live")
        self.assertTrue(any("same text" in p for p in pf.draft_problems(self.good(), recent_hashes=[h])))
        self.assertEqual(pf.draft_problems(self.good(), recent_hashes=["0123456789abcdef"]), [])

    def test_replies_need_their_target_and_media_must_exist(self):
        self.assertTrue(any("reply_to" in p for p in pf.draft_problems(self.good(kind="reply"))))
        self.assertTrue(any("media file" in p for p in pf.draft_problems(self.good(media=["/nope/a.png"]), media_exists=lambda p: False)))

    def test_a_video_post_may_have_no_caption_but_other_posts_may_not(self):
        v = self.good(platform="tiktok", text="", media=["/v.mp4"])
        self.assertEqual(pf.draft_problems(v, media_exists=lambda p: True), [])
        self.assertTrue(any("no text" in p for p in pf.draft_problems(self.good(text=""))))

    def test_audience_comes_from_the_draft(self):
        self.assertTrue(any(p.startswith("PRIVATE_CONTACT") for p in pf.draft_problems(self.good(text="dm me", audience="mixed"))))


class FlowParamTests(unittest.TestCase):
    FLOW = {"steps": [{"type": "goto", "url": "https://x.example/"},
                      {"type": "type", "source": {"param": "post_title"}}, {"type": "type", "source": {"param": "body_text"}},
                      {"type": "type", "source": {"param": "Link"}}, {"type": "click"}]}

    def test_parameters_are_found_in_order(self):
        self.assertEqual(pf.flow_params(self.FLOW), ["post_title", "body_text", "Link"])

    def test_words_decide_which_draft_field_a_parameter_takes(self):
        self.assertEqual(pf.draft_field_for("post_title"), "title")
        self.assertEqual(pf.draft_field_for("body_text"), "text")
        self.assertEqual(pf.draft_field_for("Link"), "link")
        self.assertEqual(pf.draft_field_for("subreddit"), "community")
        self.assertIsNone(pf.draft_field_for("zzz"))
        self.assertEqual(pf.draft_field_for("zzz", {"zzz": "text"}), "text")

    def test_values_come_only_from_the_draft_and_a_gap_stops_everything(self):
        d = {"title": "T", "text": "body", "link": "https://e.example/"}
        self.assertEqual(pf.map_draft_params(self.FLOW, d), {"post_title": "T", "body_text": "body", "Link": "https://e.example/"})
        with self.assertRaises(ValueError) as cm:
            pf.map_draft_params(self.FLOW, {"title": "T", "text": "body"})
        self.assertIn("link", str(cm.exception))
        with self.assertRaises(ValueError) as cm:
            pf.map_draft_params({"steps": [{"type": "type", "source": {"param": "zzz"}}]}, d)
        self.assertIn("no draft field", str(cm.exception))


class RecordTests(unittest.TestCase):
    def test_a_record_carries_a_stable_hash_and_whether_the_address_looks_like_the_post(self):
        d = {"id": "d9", "platform": "reddit", "title": "T", "text": "Hello  World", "community": "r/example", "sponsored": False}
        r = pf.post_record(d, "farm_flow", url="https://www.reddit.com/r/example/comments/abc123/t/", now=datetime.datetime(2026, 12, 29, 10, 0, 5, 77))
        self.assertEqual((r["platform"], r["how"], r["confirmed"], r["posted_at"]), ("reddit", "farm_flow", 1, "2026-12-29T10:00:05Z"))
        self.assertEqual(r["text_hash"], pf.text_hash("hello world"))
        self.assertEqual(pf.post_record(d, "by_hand", url="https://www.reddit.com/r/example/")["confirmed"], 0)
        with self.assertRaises(ValueError):
            pf.post_record(d, "magic")

    def test_hand_post_block_names_the_command_that_records_it(self):
        b = pf.hand_post_block("reddit", {"id": "d9", "title": "T", "text": "body", "community": "r/example", "link": "https://e.example/"})
        for part in ("TITLE:", "TEXT:", "r/example", "fxi.py draft posted d9"):
            self.assertIn(part, b)


if __name__ == "__main__":
    unittest.main()
