"""Tests for the public-counter readers (farmkit_metrics.py). Pure: they read text a script already captured. The page texts here are ASSUMED layouts (written from how these sites are
believed to read), so these tests prove the readers do what they say, not that a real page reads this way: the first real run prints each counter with its evidence for that reason.
    python3 -B -I -m unittest discover -s tools/browser-farm-kit/tests -p 'test_*.py'
"""
import importlib.util
import unittest
from pathlib import Path

_KIT = Path(__file__).resolve().parents[1]
_spec = importlib.util.spec_from_file_location("farmkit_metrics", str(_KIT / "farmkit_metrics.py"))
mt = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(mt)


class NumberTests(unittest.TestCase):
    def test_the_ways_a_count_is_written(self):
        for s, n in (("1,234", 1234), ("1.234.567", 1234567), ("1,234,567", 1234567), ("1.2K", 1200), ("3.4M", 3400000), ("12K+", 12000), ("2B", 2000000000),
                     ("5", 5), ("12 345", 12345), ("1,2K", 1200), ("0", 0)):
            self.assertEqual(mt.parse_number(s), n, s)

    def test_words_and_junk_are_none_not_zero(self):
        for s in ("", None, "abc", "K", "1.2.3K", "12 apples"):
            self.assertIsNone(mt.parse_number(s), s)


class OrderTests(unittest.TestCase):
    def test_label_then_number_and_number_then_label(self):
        self.assertEqual(mt._find("Visits: 3.4M", ["Visits"], "after")[0], 3400000)
        self.assertEqual(mt._find("Visits\n3.4M", ["Visits"], "after")[0], 3400000)
        self.assertEqual(mt._find("3.4M Visits", ["Visits"], "before")[0], 3400000)
        self.assertIsNone(mt._find("3.4M Visits", ["Visits"], "after")[0])
        self.assertEqual(mt._find("3.4M Visits", ["Visits"], "either")[0], 3400000)

    def test_a_number_that_belongs_to_the_next_label_is_not_taken(self):
        # TikTok-style: the number comes BEFORE its label; asking for 'before' must not pick the following label's number
        c = mt.read_counters("tiktok_profile", "12 Following\n1.2K Followers\n3.4M Likes")
        self.assertEqual(c, {"followers": 1200, "following": 12, "likes": 3400000})

    def test_labels_are_whole_words(self):
        self.assertIsNone(mt._find("5 Dislikes", ["Likes"], "before")[0])
        self.assertIsNone(mt._find("Displaying 5", ["Playing"], "after")[0])
        self.assertEqual(mt._find("1.2K Followers 30 Following", ["Following"], "before")[0], 30)

    def test_evidence_is_the_text_the_number_came_from(self):
        v, ev = mt._find("blah 3.4M Visits blah", ["Visits"], "before")
        self.assertEqual(v, 3400000)
        self.assertIn("3.4M", ev)
        self.assertEqual(mt._find("nothing here", ["Visits"], "after"), (None, ""))


class PageTests(unittest.TestCase):
    def test_roblox_game(self):
        c = mt.read_counters("roblox_game", "Cool Obby\nActive\n1,234\nFavorites\n12K\nVisits\n3.4M\nServer Size\n12\n92%")
        self.assertEqual((c["active"], c["favorites"], c["visits"], c["like_pct"]), (1234, 12000, 3400000, 92))

    def test_a_page_with_two_percentages_gives_no_like_percentage(self):
        self.assertIsNone(mt.read_counters("roblox_game", "92% liked and 50% of players")["like_pct"])

    def test_roblox_community_either_order(self):
        self.assertEqual(mt.read_counters("roblox_community", "Members 456")["members"], 456)
        self.assertEqual(mt.read_counters("roblox_community", "456 Members")["members"], 456)

    def test_youtube_reddit_x(self):
        self.assertEqual(mt.read_counters("youtube_channel", "@chan 1.23K subscribers 45 videos"), {"subscribers": 1230, "videos": 45})
        r = mt.read_counters("reddit_sub", "12K members 3.4K weekly visitors 56 online")
        self.assertEqual((r["members"], r["weekly_visitors"], r["online"]), (12000, 3400, 56))
        self.assertEqual(mt.read_counters("x_profile", "1,234 Followers 56 Following 789 posts"), {"followers": 1234, "following": 56, "posts": 789})

    def test_discord_invite_json(self):
        self.assertEqual(mt.read_counters("discord_invite", {"approximate_member_count": 321, "approximate_presence_count": 45}), {"members": 321, "online": 45})
        self.assertEqual(mt.read_counters("discord_invite", {"approximate_member_count": True, "approximate_presence_count": -3}), {"members": None, "online": None})
        self.assertEqual(mt.read_counters("discord_invite", "not json"), {"members": None, "online": None})

    def test_an_empty_page_finds_nothing_and_says_so(self):
        for kind in ("roblox_game", "youtube_channel", "tiktok_profile", "reddit_sub", "x_profile"):
            self.assertTrue(all(v is None for v in mt.read_counters(kind, "").values()), kind)

    def test_unknown_kind_is_refused(self):
        with self.assertRaises(ValueError):
            mt.read_counters("myspace", "x")


class RowTests(unittest.TestCase):
    def test_a_missing_counter_becomes_a_visible_gap_not_a_zero(self):
        rows = mt.metric_rows("youtube_channel", "https://youtube.com/@c", mt.read_counters_ex("youtube_channel", "1.2K subscribers"))
        by = {r["metric"]: r for r in rows}
        self.assertEqual(by["subscribers"]["value"], 1200)
        self.assertIn("1.2K", by["subscribers"]["evidence"])
        self.assertEqual(by["videos"]["value"], "")
        self.assertIn("not found", by["videos"]["note"])
        self.assertEqual((by["subscribers"]["platform"], by["subscribers"]["kind"]), ("youtube", "channel"))


if __name__ == "__main__":
    unittest.main()
