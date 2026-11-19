"""Tolerance stack-up checked against PUBLISHED worked examples (their stated answers are the truth) — found by web search 2026-11-19; none of these pages stated a nominal gap, so only the TOLERANCE results are compared.
1. PrimeCalcPro "tolerance stack": four parts, each +/-0.5 mm, requirement +/-1.5 mm -> worst-case stack = 2.0 mm (exceeds), statistical = 1.0 mm (passes).
2. Open Exam Prep (CSSBB, tolerance design and statistical tolerancing): four parts +/-0.10 mm -> RSS = sqrt(4 x 0.10^2) = +/-0.20 mm, half the worst case (+/-0.40).
3. Wevolver "tolerance stack up analysis: worst case vs RSS": five-part bearing stack, tolerances 0.20, 0.05, 0.10, 0.05, 0.05 mm -> RSS = sqrt(0.0575) = 0.240 mm, a 47% reduction against worst case."""
import math, os, sys, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import stackup as S

def dims(tols, nominal=10.0):
    return [{"name": f"p{i}", "nominal": nominal, "plus": t, "minus": t, "direction": 1 if i % 2 == 0 else -1} for i, t in enumerate(tols)]

class Published(unittest.TestCase):
    def tol(self, r, key): return (r[key][1] - r[key][0]) / 2          # half-width of the min/max band

    def test_primecalcpro_four_parts_0_5(self):
        r = S.stack(dims([0.5] * 4))
        wc, rss = self.tol(r, "worst_case"), self.tol(r, "rss")
        self.assertAlmostEqual(wc, 2.0, places=9); self.assertAlmostEqual(rss, 1.0, places=9)
        self.assertGreater(wc, 1.5); self.assertLess(rss, 1.5)          # worst case exceeds the +/-1.5 requirement, the statistical stack passes

    def test_open_exam_prep_four_parts_0_10(self):
        r = S.stack(dims([0.10] * 4)); self.assertAlmostEqual(self.tol(r, "rss"), 0.20, places=9); self.assertAlmostEqual(self.tol(r, "worst_case"), 0.40, places=9)

    def test_wevolver_five_part_bearing_stack(self):
        tols = [0.20, 0.05, 0.10, 0.05, 0.05]; r = S.stack(dims(tols))
        self.assertAlmostEqual(self.tol(r, "rss"), math.sqrt(0.0575), places=5)      # the tool rounds its output to 6 decimals; self.assertAlmostEqual(self.tol(r, "rss"), 0.240, places=3)
        self.assertAlmostEqual(1 - self.tol(r, "rss") / self.tol(r, "worst_case"), 0.47, places=2)       # "the stack shrank by 47% against worst case"

if __name__ == "__main__":
    unittest.main()
