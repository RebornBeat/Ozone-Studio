import os, random, sys, tempfile, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import grn as G

REAL = os.path.expanduser("~/ozone-data/real/bio/alon_yeastinter_st.txt")

def study_edges(edges, **kw):
    f = tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False)
    f.write("\n".join(" ".join(str(x) for x in e) for e in edges) + "\n"); f.close()
    try: return G.study(f.name, **kw)
    finally: os.unlink(f.name)

class Known(unittest.TestCase):
    def test_one_ffl_and_its_coherence(self):
        r = study_edges([("X", "Y", 1), ("Y", "Z", 1), ("X", "Z", 1)], n_random=5)
        self.assertEqual(r["motifs"]["feed_forward_loop"]["real"], 1)
        s = study_edges([("X", "Y", 1), ("Y", "Z", -1), ("X", "Z", -1)], n_random=5)["motifs"]["feed_forward_loop"]      # direct (-) == indirect (+ * -) -> coherent
        self.assertEqual((s["coherent"], s["incoherent"]), (1, 0))
        t = study_edges([("X", "Y", 1), ("Y", "Z", 1), ("X", "Z", -1)], n_random=5)["motifs"]["feed_forward_loop"]      # direct (-) != indirect (+) -> incoherent
        self.assertEqual((t["coherent"], t["incoherent"]), (0, 1))

    def test_a_cycle_a_reverse_edge_and_a_chain_are_not_ffls(self):
        self.assertEqual(study_edges([("A", "B"), ("B", "C"), ("C", "A")], n_random=3)["motifs"]["feed_forward_loop"]["real"], 0)
        self.assertEqual(study_edges([("X", "Y"), ("Y", "Z"), ("X", "Z"), ("Z", "X")], n_random=3)["motifs"]["feed_forward_loop"]["real"], 0)      # induced: the reverse edge breaks it
        self.assertEqual(study_edges([("A", "B"), ("B", "C")], n_random=3)["motifs"]["feed_forward_loop"]["real"], 0)

    def test_one_bifan(self):
        r = study_edges([("X", "Z"), ("X", "W"), ("Y", "Z"), ("Y", "W")], n_random=3)
        self.assertEqual(r["motifs"]["bi_fan"]["real"], 1)
        self.assertEqual(study_edges([("X", "Z"), ("X", "W"), ("Y", "Z"), ("Y", "W"), ("X", "Y")], n_random=3)["motifs"]["bi_fan"]["real"], 0)        # an extra edge: not an induced bi-fan

    def test_randomisation_preserves_every_in_and_out_degree(self):
        rg = random.Random(4); edges = list({(rg.randrange(40), rg.randrange(40)) for _ in range(160) if True}); edges = [e for e in edges if e[0] != e[1]]
        e2 = G.randomise(edges, random.Random(7))
        o1, i1, _ = G.build([(a, b, 1) for a, b in edges]); o2, i2, _ = G.build([(a, b, 1) for a, b in e2])
        self.assertEqual({k: len(v) for k, v in o1.items()}, {k: len(v) for k, v in o2.items()}); self.assertEqual({k: len(v) for k, v in i1.items()}, {k: len(v) for k, v in i2.items()})
        self.assertEqual(len(set(e2)), len(e2)); self.assertTrue(all(a != b for a, b in e2)); self.assertNotEqual(set(edges), set(e2))

    def test_a_planted_motif_rich_network_beats_its_null(self):
        edges = [(f"x{k}", f"y{k}") for k in range(30)] + [(f"y{k}", f"z{k}") for k in range(30)] + [(f"x{k}", f"z{k}") for k in range(30)]
        rg = random.Random(2); edges += [(f"n{rg.randrange(60)}", f"n{rg.randrange(60)}") for _ in range(60)]
        edges = [e for e in edges if e[0] != e[1]]
        m = study_edges(edges, n_random=50)["motifs"]["feed_forward_loop"]
        self.assertGreaterEqual(m["real"], 30); self.assertGreater(m["z"] if isinstance(m["z"], float) else 99, 5)

    def test_junk_is_an_error(self):
        f = tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False); f.write("# nothing\n"); f.close()
        try:
            with self.assertRaises(Exception): G.study(f.name)
        finally: os.unlink(f.name)

@unittest.skipUnless(os.path.exists(REAL), "real Alon-lab yeast network not downloaded")
class RealYeast(unittest.TestCase):
    @classmethod
    def setUpClass(cls): cls.r = G.study(REAL, n_random=100)

    def test_matches_the_files_own_size(self):
        with open(REAL) as fh: n_lines = sum(1 for l in fh if l.strip())
        self.assertEqual(self.r["edges"], n_lines); self.assertEqual(self.r["nodes"], 688)

    def test_ffl_count_equals_the_published_table_1_value(self):
        # Milo et al. 2002 Table 1, S. cerevisiae transcription network: FFL Nreal = 70, Nrand = 11 +/- 4, Z = 14 (the paper's version has 685 nodes / 1,052 edges; this file has 688 / 1,079)
        m = self.r["motifs"]["feed_forward_loop"]
        self.assertEqual(m["real"], 70)
        self.assertLess(abs(m["random_mean"] - 11), 8); self.assertGreater(m["z"], 10)

    def test_bi_fan_is_close_to_the_published_value_and_far_above_random(self):
        b = self.r["motifs"]["bi_fan"]          # paper: Nreal 1812, Nrand 300 +/- 40, Z 41
        self.assertLess(abs(b["real"] - 1812) / 1812, 0.05); self.assertGreater(b["z"], 20)

    def test_the_hubs_are_pure_sources_and_the_tail_fit_is_reported_not_asserted(self):
        self.assertTrue(all(h["in"] == 0 for h in self.r["top_hubs_by_out_degree"]))
        self.assertIn("better_fit", self.r["out_degree_tail_fit"]); self.assertIn("NOT asserted", self.r["out_degree_tail_fit"]["note"])

if __name__ == "__main__":
    unittest.main()
