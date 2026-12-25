"""Tests for the browsing-session limits (farmkit_browse.py): what it may and may never do. Pure.
    python3 -B -I -m unittest discover -s tools/browser-farm-kit/tests -p 'test_*.py'
UNRUN until the operator allows tests (2026-12-25).
"""
import importlib.util
import random
import unittest
from pathlib import Path

_KIT = Path(__file__).resolve().parents[1]
_spec = importlib.util.spec_from_file_location("farmkit_browse", str(_KIT / "farmkit_browse.py"))
br = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(br)

SITES = [{"url": f"https://site{i}.example.org/"} for i in range(8)]


class SiteListTests(unittest.TestCase):
    def test_a_good_list_passes(self):
        self.assertEqual(br.validate_sites(SITES), [])

    def test_a_list_aimed_at_a_few_sites_is_refused(self):
        self.assertTrue(any("different sites" in p for p in br.validate_sites(SITES[:3])))
        self.assertTrue(any("listed twice" in p for p in br.validate_sites(SITES + [{"url": "https://site1.example.org/other"}])))
        self.assertTrue(br.validate_sites([]))
        self.assertTrue(br.validate_sites([{"url": "http://site.example.org/"}] + SITES))   # plain http is only for loopback tests
        self.assertTrue(br.validate_sites([{"nope": 1}] + SITES))
        self.assertEqual(br.validate_sites([{"url": "http://127.0.0.1:8765/list"}, {"url": "http://localhost:8765/like"}], min_hosts=2), [])


class PlanTests(unittest.TestCase):
    def test_each_site_at_most_once_a_day_and_the_session_is_small(self):
        rng = random.Random(1)
        done = set()
        for day_session in range(6):
            plan = br.plan_session(SITES, done, rng)
            hosts = [s["host"] for s in plan]
            self.assertEqual(len(hosts), len(set(hosts)))
            self.assertFalse(set(hosts) & done, "a site already visited today was planned again")
            self.assertLessEqual(len(plan), br.MAX_SITES_PER_SESSION)
            for s in plan:
                self.assertTrue(25 <= s["read_s"] <= 110 and 2 <= s["scrolls"] <= 6 and 0 <= s["follow"] <= 2)
            done |= set(hosts)
        self.assertEqual(br.plan_session(SITES, {br.host_of(s["url"]) for s in SITES}, rng), [])   # everything visited today: nothing to do

    def test_plans_vary_between_seeds(self):
        self.assertNotEqual(br.plan_session(SITES, set(), random.Random(1)), br.plan_session(SITES, set(), random.Random(2)))


class LinkTests(unittest.TestCase):
    BASE = "https://news.example.org/world/story-1"

    def test_a_same_site_headline_is_followable(self):
        self.assertEqual(br.safe_link("/world/story-2", "Scientists find a new way to read old maps", self.BASE), "https://news.example.org/world/story-2")

    def test_everything_unsafe_is_refused(self):
        T = "A long enough headline text here"
        for href in ("https://other.example.com/x", "/login", "/account/settings", "/cart", "/checkout", "/subscribe", "/download/file", "/files/report.pdf", "/files/app.exe", "/out?redirect=ad",
                     "/ads/offer", "/affiliate/42", "/share?u=1", "javascript:void(0)", "mailto:a@b.c", "#top", "", None, "/tracking/click"):
            self.assertIsNone(br.safe_link(href, T, self.BASE), href)
        for text in ("Log in", "Subscribe now to our newsletter and get deals", "Buy it now at a great price today", "short"):
            self.assertIsNone(br.safe_link("/world/story-3", text, self.BASE), text)
        self.assertIsNone(br.safe_link("/world/story-1", T, self.BASE))       # the same page

    def test_the_runner_never_leaves_the_site_or_clicks_more_than_two_links(self):
        self.assertEqual(br.MAX_FOLLOW_PER_SITE, 2)
        self.assertEqual(br.MAX_SITES_PER_SESSION, 4)
        self.assertEqual(br.MIN_SITES_FOR_USE, 6)


if __name__ == "__main__":
    unittest.main()
