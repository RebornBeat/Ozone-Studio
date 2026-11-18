import math, os, sys, tempfile, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import kin, ctrl, net, thermal

class Kin(unittest.TestCase):
    def arm(self):
        return kin.Chain([{"type": "revolute", "dh": [1, 0, 0, 0], "limits": [-math.pi, math.pi]}, {"type": "revolute", "dh": [1, 0, 0, 0], "limits": [-math.pi, math.pi]}])
    def test_planar_2r_truths(self):
        c = self.arm()
        np.testing.assert_allclose(c.fk([0, 0])[:3, 3], [2, 0, 0], atol=1e-9)
        np.testing.assert_allclose(c.fk([math.pi / 2, math.pi / 2])[:3, 3], [-1, 1, 0], atol=1e-9)
        m0 = kin.metrics(c, [0, 0]); self.assertEqual(m0["rank"], 1); self.assertAlmostEqual(m0["manipulability"], 0.0, places=4)   # stretched out = singular
        m1 = kin.metrics(c, [0, math.pi / 2]); self.assertEqual(m1["rank"], 2); self.assertAlmostEqual(m1["manipulability"], 1.0, places=3)  # l1*l2*|sin q2| = 1
        r = kin.study_chain(c, samples=2000)
        self.assertEqual(r["dof"], 2); self.assertLessEqual(r["reach_max_from_origin"], 2.0 + 1e-6); self.assertGreater(r["reach_max_from_origin"], 1.95)
        self.assertGreater(r["singular_share"], 0.0); self.assertLess(r["singular_share"], 0.08)
    def test_urdf(self):
        u = '''<robot name="t"><link name="a"/><link name="b"/><link name="c"/><link name="d"/>
        <joint name="j1" type="revolute"><parent link="a"/><child link="b"/><origin xyz="0 0 0"/><axis xyz="0 0 1"/><limit lower="-1.5" upper="1.5"/></joint>
        <joint name="j2" type="revolute"><parent link="b"/><child link="c"/><origin xyz="1 0 0"/><axis xyz="0 0 1"/><limit lower="-2" upper="2"/></joint>
        <joint name="tool" type="fixed"><parent link="c"/><child link="d"/><origin xyz="1 0 0"/></joint></robot>'''
        with tempfile.NamedTemporaryFile("w", suffix=".urdf", delete=False) as f: f.write(u)
        r = kin.study(f.name); os.unlink(f.name)
        self.assertEqual(r["dof"], 2); self.assertEqual(r["joint_types"], {"revolute": 2, "fixed": 1})
        self.assertEqual(r["fk_zero_pose"], [2.0, 0.0, 0.0]); self.assertEqual(r["joint_limits"], [[-1.5, 1.5], [-2.0, 2.0]])

class Ctrl(unittest.TestCase):
    def test_first_order_step(self):
        r = ctrl.study_tf([1], [1, 1], loop="open")
        self.assertAlmostEqual(r["step"]["rise_time_10_90"], math.log(9), delta=0.01)
        self.assertAlmostEqual(r["step"]["settling_time_2pct"], math.log(50), delta=0.02)
        self.assertAlmostEqual(r["step"]["steady_state_error"], 0.0, places=3)
    def test_second_order_overshoot(self):
        z = 0.5; want = 100 * math.exp(-math.pi * z / math.sqrt(1 - z * z))        # 16.3033 %
        r = ctrl.study_tf([1], [1, 1, 1], loop="open")
        self.assertAlmostEqual(r["step"]["overshoot_percent"], want, delta=0.1)
    def test_margins_and_closed_loop_of_integrator_plus_lag(self):
        r = ctrl.study_tf([1], [1, 1, 0])        # L = 1/(s(s+1)): phase margin 51.83 deg at 0.786 rad/s, gain margin infinite
        self.assertAlmostEqual(r["margins"]["phase_margin_deg"], 51.83, delta=0.1)
        self.assertAlmostEqual(r["margins"]["gain_crossover_rad_s"], 0.786, delta=0.005)
        self.assertIn("infinite", str(r["margins"]["gain_margin_db"]))
        self.assertTrue(r["closed_loop_stable"])
        self.assertAlmostEqual(r["step_closed_loop"]["overshoot_percent"], 16.30, delta=0.15)   # T = 1/(s^2+s+1)
    def test_unstable_pole_flagged(self):
        self.assertFalse(ctrl.study_tf([1], [1, -1], loop="open")["open_loop_stable"])

class Net(unittest.TestCase):
    def test_known_graphs(self):
        p = net.study_edges([("a", "b"), ("b", "c"), ("c", "d"), ("d", "e")])
        self.assertEqual((p["nodes"], p["edges"], p["diameter"]), (5, 4, 4)); self.assertEqual(p["articulation_points"], ["b", "c", "d"]); self.assertEqual(len(p["bridges"]), 4); self.assertEqual(p["average_clustering"], 0.0)
        c = net.study_edges([(i, (i + 1) % 6) for i in range(6)])
        self.assertEqual(c["diameter"], 3); self.assertEqual(c["articulation_points"], []); self.assertEqual(c["bridges"], [])
        k = net.study_edges([(a, b) for a in range(4) for b in range(a + 1, 4)])
        self.assertEqual(k["density"], 1.0); self.assertEqual(k["average_clustering"], 1.0)
        s = net.study_edges([("c", x) for x in "wxyz"])
        self.assertEqual(s["diameter"], 2); self.assertEqual(s["articulation_points"], ["c"]); self.assertEqual(s["top_betweenness"][0], ["c", 6.0])
        t = net.study_edges([("a", "b"), ("b", "c"), ("a", "c"), ("c", "d")])
        self.assertEqual(t["articulation_points"], ["c"]); self.assertEqual(len(t["bridges"]), 1); self.assertAlmostEqual(t["average_clustering"], (1 + 1 + 1 / 3 + 0) / 4, places=3)

class Thermal(unittest.TestCase):
    def test_hot_square_and_emissivity_round_trip(self):
        T = np.full((40, 40), 60.0) + 0.1 * np.sin(np.arange(1600).reshape(40, 40))
        T[10:18, 20:28] = 80.0
        r = thermal.study_matrix(T)
        self.assertEqual(r["hot_spots"]["count"], 1); self.assertEqual(r["hot_spots"]["regions"][0]["area_px"], 64)
        self.assertAlmostEqual(r["hot_spots"]["regions"][0]["delta_t_vs_median_c"], 20.0, delta=0.3)
        self.assertAlmostEqual(r["span_c"], 20.2, delta=0.3)
        K = 273.15; e, tr, to = 0.5, 20.0, 60.0
        app = ((e * (to + K) ** 4 + (1 - e) * (tr + K) ** 4)) ** 0.25 - K
        self.assertAlmostEqual(thermal.correct(app, e, tr), to, places=9)
        self.assertGreater(app, 20.0); self.assertLess(app, to)      # a low-emissivity surface reads cooler than it is

if __name__ == "__main__":
    unittest.main()
