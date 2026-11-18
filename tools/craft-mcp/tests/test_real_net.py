import os, sys, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import net

GML = os.path.expanduser("~/ozone-data/real/network/karate.gml")
README = os.path.expanduser("~/ozone-data/real/network/karate.txt")

class T(unittest.TestCase):
    @unittest.skipUnless(os.path.exists(GML), "real karate-club GML not present")
    def test_zachary_karate_club_matches_published_statistics(self):
        r = net.study(GML)
        self.assertEqual((r["nodes"], r["edges"], r["components"], r["diameter"]), (34, 78, 1, 5))
        self.assertAlmostEqual(r["density"], 0.139, places=3)
        self.assertAlmostEqual(r["average_path_length"], 2.4082, places=3)
        self.assertAlmostEqual(r["average_clustering"], 0.5706, places=3)
        self.assertEqual(r["degree"]["max"], 17)
        self.assertEqual(r["articulation_points"], ["1"])
        self.assertEqual(r["bridges"], [["1", "12"]])
        self.assertEqual(r["top_betweenness"][0][0], "1"); self.assertAlmostEqual(r["top_betweenness"][0][1], 231.071, places=1)

    @unittest.skipUnless(os.path.exists(README), "real README not present")
    def test_prose_is_not_an_edge_list(self):
        with self.assertRaises(ValueError): net.load(README)

if __name__ == "__main__":
    unittest.main()
