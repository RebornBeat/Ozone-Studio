import json, math, os, sys, tempfile, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import phylo as P

REAL = os.path.expanduser("~/ozone-data/real/bio/otl_primates.nwk")

def study_text(t, dates=None):
    f = tempfile.NamedTemporaryFile("w", suffix=".nwk", delete=False); f.write(t); f.close()
    if dates is not None:
        with open(f.name + ".dates.json", "w") as fh: json.dump(dates, fh)
    try: return P.study(f.name)
    finally:
        os.unlink(f.name)
        if dates is not None: os.unlink(f.name + ".dates.json")

class KnownAnswers(unittest.TestCase):
    def test_ultrametric_phylogram(self):
        r = study_text("((A:1,B:1):1,(C:1,D:1):1);")
        self.assertEqual((r["tips"], r["internal_nodes"], r["cherries"], r["unary_nodes"], r["polytomies"]), (4, 3, 2, 0, 0))
        self.assertEqual(r["branch_lengths"]["kind"], "phylogram (branch lengths)")
        self.assertTrue(r["tip_to_root"]["ultrametric"]); self.assertAlmostEqual(r["tip_to_root"]["mean"], 2.0)
        self.assertTrue(r["root_looks"].startswith("rooted"))

    def test_not_ultrametric_and_cladogram_detection(self):
        self.assertFalse(study_text("((A:1,B:3):1,(C:1,D:1):1);")["tip_to_root"]["ultrametric"])
        self.assertEqual(study_text("((A,B),(C,D));")["branch_lengths"]["kind"], "cladogram (topology only)")

    def test_quoted_labels_unary_nodes_polytomy_comments_and_trifurcating_root(self):
        r = study_text("[comment]((('Homo sapiens','Pan x'),(Gorilla_a))Hominidae,Pongo_b,Hylobates_c,'it''s');")
        self.assertEqual(r["tips"], 6)      # Homo sapiens, Pan x, Gorilla_a, Pongo_b, Hylobates_c, it's
        self.assertEqual(r["unary_nodes"], 1); self.assertEqual(r["root_children"], 4); self.assertTrue("multifurcating" in r["root_looks"] or "trifurcating" in r["root_looks"])
        self.assertEqual(r["polytomies"], 1)

    def test_monophyly_by_genus_one_cut_rule(self):
        mono = study_text("((Homo_a,Homo_b),(Pan_a,Pan_b));")["genus_monophyly"]
        self.assertEqual((mono["monophyletic"], mono["not_monophyletic"]), (2, 0))
        non = study_text("((Homo_a,Pan_a),(Homo_b,Pan_b));")["genus_monophyly"]
        self.assertEqual((non["monophyletic"], non["not_monophyletic"]), (0, 2))

    def test_root_to_tip_recovers_a_planted_rate_and_root_time_and_rejects_noise(self):
        rate, t0 = 0.002, 1990.0
        dates = {f"t{i}": 2000.0 + i for i in range(12)}
        nw = "(" + ",".join(f"t{i}:{rate * (dates[f't{i}'] - t0):.8f}" for i in range(12)) + ");"
        r = study_text(nw, dates)["root_to_tip"]
        self.assertAlmostEqual(r["rate_per_year"], rate, places=8); self.assertAlmostEqual(r["root_time_x_intercept"], t0, places=4); self.assertAlmostEqual(r["r_squared"], 1.0, places=9)
        self.assertLess(r["date_randomisation_p"], 0.01)
        import random; rg = random.Random(3); noisy = "(" + ",".join(f"t{i}:{rg.uniform(0.01, 0.05):.6f}" for i in range(12)) + ");"
        self.assertGreater(study_text(noisy, dates)["root_to_tip"]["date_randomisation_p"], 0.05)

    def test_bad_newick_is_an_error_not_a_guess(self):
        with self.assertRaises(Exception): study_text("((A,B),(C,D)")

@unittest.skipUnless(os.path.exists(REAL), "real Open Tree of Life Primates subtree not downloaded")
class RealTree(unittest.TestCase):
    def test_counts_and_per_genus_monophyly_equal_an_independent_biopython_parse(self):
        from Bio import Phylo
        t = Phylo.read(REAL, "newick")
        terms = t.get_terminals(); internals = t.get_nonterminals()
        r = P.study(REAL)
        self.assertEqual(r["tips"], len(terms)); self.assertEqual(r["internal_nodes"], len(internals))
        self.assertEqual(r["unary_nodes"], sum(1 for n in internals if len(n.clades) == 1))
        by = {}
        for x in terms:
            g = P.genus(x.name)
            if g: by.setdefault(g, []).append(x)
        mono = sum(1 for g, ts in by.items() if len(ts) >= 2 and t.is_monophyletic(ts) is not False)
        multi = sum(1 for ts in by.values() if len(ts) >= 2)
        self.assertEqual(r["genus_monophyly"]["genera_with_2plus_tips"], multi)
        self.assertEqual(r["genus_monophyly"]["monophyletic"], mono, (r["genus_monophyly"]["monophyletic"], mono))
        self.assertEqual(r["branch_lengths"]["kind"], "cladogram (topology only)")

if __name__ == "__main__":
    unittest.main()
