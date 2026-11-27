import math, os, sys, tempfile, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import expr as E

REAL = os.path.expanduser("~/ozone-data/real/bio/geo_GSE1297_series_matrix.txt")

def write_geo(path, X, samples, groups, extra=None):
    ids = [f"g{i}" for i in range(X.shape[0])]
    with open(path, "w") as f:
        f.write('!Series_title\t"synthetic"\n!Sample_title\t' + "\t".join(f'"{s}"' for s in samples) + "\n")
        f.write("!Sample_characteristics_ch1\t" + "\t".join(f'"group: {g}"' for g in groups) + "\n")
        for k, vals in (extra or {}).items(): f.write("!Sample_characteristics_ch1\t" + "\t".join(f'"{k}: {v}"' for v in vals) + "\n")
        f.write("!series_matrix_table_begin\n\"ID_REF\"\t" + "\t".join(f'"{s}"' for s in samples) + "\n")
        for i, r in enumerate(X): f.write(f'"{ids[i]}"\t' + "\t".join(f"{v:.5f}" for v in r) + "\n")
        f.write("!series_matrix_table_end\n")

class Known(unittest.TestCase):
    def setUp(self):
        rg = np.random.default_rng(5); self.G, self.n = 600, 12
        self.groups = ["control"] * 6 + ["treated"] * 6
        base = rg.normal(8, 2.0, (self.G, 1))                                  # gene-specific baselines (real expression: samples correlate through them)
        L = base + rg.normal(0, 0.5, (self.G, self.n)); L[:30, 6:] += 3.0       # 30 planted up-regulated genes
        self.X = 2 ** L - 1; self.samples = [f"s{i}" for i in range(self.n)]
        self.path = tempfile.mktemp(suffix="_series_matrix.txt"); write_geo(self.path, self.X, self.samples, self.groups, {"batch": ["A", "B"] * 6})
    def tearDown(self): os.unlink(self.path)

    def test_scale_detection_shape_and_group_found(self):
        r = E.study(self.path, n_perm=60)
        self.assertEqual((r["genes_or_probes"], r["samples"]), (600, 12)); self.assertTrue(r["scale"]["detected"].startswith("linear"))
        self.assertEqual(r["differential_expression"]["comparison"].split(" ")[0], "control")

    def test_planted_genes_are_the_top_hits_and_beat_the_permutation_null(self):
        de = E.study(self.path, n_perm=100)["differential_expression"]
        top = {g["id"] for g in de["top_genes"]}; self.assertTrue(top <= {f"g{i}" for i in range(30)}, top)
        self.assertGreater(de["by_threshold"]["|t|>5"]["observed"], 20)
        self.assertLess(de["by_threshold"]["|t|>5"]["empirical_fdr_estimate"], 0.2)
        self.assertGreater(abs(de["top_genes"][0]["log2_difference"]), 2.0)

    def test_pc1_is_associated_with_the_planted_group_and_batch_is_not_confounded(self):
        r = E.study(self.path, n_perm=20)
        g = next(a for a in r["pca"]["association_with_metadata"] if a["variable"] == "group")
        self.assertGreater(g["eta2_per_pc"][0], 0.5)
        self.assertLess(r["confounding_cramers_v"]["batch x group"], 0.3)

    def test_a_confounded_batch_is_flagged(self):
        p = tempfile.mktemp(suffix="_series_matrix.txt"); write_geo(p, self.X, self.samples, self.groups, {"batch": ["A"] * 6 + ["B"] * 6})
        try: v = E.study(p, n_perm=10)["confounding_cramers_v"]["batch x group"]
        finally: os.unlink(p)
        self.assertGreater(v, 0.95)

    def test_a_planted_outlier_array_is_flagged(self):
        X = self.X.copy(); rg = np.random.default_rng(9); X[:, 3] = 2 ** rg.normal(8, 3.0, self.G) - 1       # array 3 is unrelated noise (breaks the baseline structure)
        p = tempfile.mktemp(suffix="_series_matrix.txt"); write_geo(p, X, self.samples, self.groups)
        try: out = E.study(p, n_perm=10)["outlier_arrays"]
        finally: os.unlink(p)
        self.assertIn("s3", [o["sample"] for o in out])

    def test_a_non_matrix_is_an_error(self):
        p = tempfile.mktemp(suffix=".txt"); open(p, "w").write("hello\n")
        try:
            with self.assertRaises(Exception): E.study(p)
        finally: os.unlink(p)

@unittest.skipUnless(os.path.exists(REAL), "real GEO series not downloaded")
class RealGSE1297(unittest.TestCase):
    @classmethod
    def setUpClass(cls): cls.r = E.study(REAL, n_perm=60); cls.parsed = E.parse_geo_matrix(REAL)

    def test_counts_equal_the_series_header(self):
        ids, samples, X, meta, cat = self.parsed
        self.assertEqual(len(samples), 31); self.assertEqual(self.r["samples"], 31)
        self.assertEqual(sorted(set(cat["group"])), ["Control", "Incipient", "Moderate", "Severe"]); self.assertEqual(cat["group"].count("Control"), 9)       # "nine control and 22 AD subjects" (series summary)
        self.assertEqual(X.shape, (len(ids), 31))

    def test_pca_variance_equals_an_independent_eigendecomposition(self):
        ids, samples, X, meta, cat = self.parsed
        # 2026-11-27: mirrors the study — probes measured in every sample (no median fill), EVERY probe (no 2000 cut)
        Xc = X[~np.isnan(X).any(axis=1)]; L = np.log2(Xc + 1); Z = L - L.mean(1, keepdims=True)
        ev = np.sort(np.linalg.eigvalsh(Z.T @ Z))[::-1]; frac = ev[:5] / ev.sum()
        for a, b in zip(self.r["pca"]["variance_explained_first5"], frac): self.assertAlmostEqual(a, float(b), places=3)

    def test_welch_t_equals_a_per_gene_loop(self):
        ids, samples, X, meta, cat = self.parsed
        L = np.log2(X + 1); g1 = [i for i, v in enumerate(cat["group"]) if v == "Control"]; g2 = [i for i, v in enumerate(cat["group"]) if v != "Control"]
        _, t = E.welch_t(L, g1, g2)
        for gi in (0, 100, 5000, 20000):
            a, b = L[gi, g1], L[gi, g2]; ref = (a.mean() - b.mean()) / math.sqrt(a.var(ddof=1) / len(a) + b.var(ddof=1) / len(b))
            self.assertAlmostEqual(float(t[gi]), ref, places=6)

    def test_linear_scale_is_detected_and_the_honest_findings_are_reported(self):
        self.assertTrue(self.r["scale"]["detected"].startswith("linear"))
        pa = {a["variable"]: a for a in self.r["pca"]["association_with_metadata"]}
        self.assertIn("ref #", pa); self.assertIn("Sex x group", self.r["confounding_cramers_v"])
        thr = self.r["differential_expression"]["by_threshold"]["|t|>3"]
        self.assertGreater(thr["observed"], 0); self.assertIsNotNone(thr["empirical_fdr_estimate"])        # a number, not a claim of significance

if __name__ == "__main__":
    unittest.main()
