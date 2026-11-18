import json, math, os, sys, tempfile, unittest
sys.path.insert(0, os.path.dirname(__file__))
import pcb_study

BOARD = '''(kicad_pcb (version 20240108)
 (layers (0 "F.Cu" signal) (31 "B.Cu" signal) (44 "Edge.Cuts" user))
 (net 0 "") (net 1 "+3V3") (net 2 "GND")
 (footprint "Pkg" (layer "F.Cu") (at 100 100 0) (property "Reference" "U1" (at 0 0)) (property "Value" "MCU" (at 0 0))
   (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net 1 "+3V3")))
 (footprint "C" (layer "F.Cu") (at 102 100 0) (property "Reference" "C1" (at 0 0)) (property "Value" "100nF" (at 0 0))
   (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net 1 "+3V3")) (pad "2" smd rect (at 1 0) (size 1 1) (layers "F.Cu") (net 2 "GND")))
 (footprint "C" (layer "F.Cu") (at 115 100 0) (property "Reference" "C2" (at 0 0)) (property "Value" "0.1uF" (at 0 0))
   (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net 1 "+3V3")) (pad "2" smd rect (at 1 0) (size 1 1) (layers "F.Cu") (net 2 "GND")))
 (footprint "C" (layer "F.Cu") (at 103 105 0) (property "Reference" "C3" (at 0 0)) (property "Value" "10uF" (at 0 0))
   (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net 1 "+3V3")) (pad "2" smd rect (at 1 0) (size 1 1) (layers "F.Cu") (net 2 "GND")))
 (segment (start 0 0) (end 10 0) (width 0.25) (layer "F.Cu") (net 1))
 (segment (start 10 0) (end 10 10) (width 0.25) (layer "F.Cu") (net 1))
 (segment (start 10 10) (end 20 20) (width 0.5) (layer "F.Cu") (net 1))
 (via (at 10 10) (size 0.8) (drill 0.4) (layers "F.Cu" "B.Cu") (net 1))
 (zone (net 2) (net_name "GND") (layer "B.Cu") (polygon (pts (xy 0 0) (xy 1 0) (xy 1 1))))
)'''

class T(unittest.TestCase):
    def test_known_board(self):
        with tempfile.NamedTemporaryFile("w", suffix=".kicad_pcb", delete=False) as f:
            f.write(BOARD)
        r = pcb_study.study(f.name); os.unlink(f.name)
        self.assertEqual(r["copper_layers"], 2)
        self.assertEqual(r["footprints"], 4)
        self.assertEqual(r["tracks"], 3)
        self.assertEqual(r["vias"], 1)
        self.assertEqual(r["track_width_histogram_mm"], {0.25: 2, 0.5: 1})
        self.assertEqual(r["corners"]["right_angle"], 1)
        self.assertEqual(r["corners"]["forty_five"], 1)
        self.assertTrue(r["has_ground_plane"])
        d = r["decoupling_100n"]
        self.assertEqual(d["count"], 2, "the 10uF cap must not count as 100nF-class")
        self.assertEqual(d["within_3mm"], 1)
        self.assertEqual(d["farther_than_10mm"], 1)
        self.assertEqual(d["worst"]["cap"], "C2")
        self.assertAlmostEqual(d["worst"]["distance_mm"], 15.0, places=1)


class Review(unittest.TestCase):
    def test_ipc2221_and_3w_and_microstrip(self):
        self.assertAlmostEqual(pcb_study.ipc2221_max_current(10 * pcb_study.MIL, 35.0), 0.886, delta=0.01)     # 10 mil, 1 oz, 10 C external (formula; the quoted guide table says 0.5 A — more conservative)
        self.assertAlmostEqual(pcb_study.ipc2221_width_for_current(1.0), 0.30, delta=0.01)                       # 1 A at 10 C, 1 oz external ~ 12 mil = 0.30 mm
        i = pcb_study.ipc2221_max_current(0.5); self.assertAlmostEqual(pcb_study.ipc2221_width_for_current(i), 0.5, places=6)   # round trip
        self.assertGreater(pcb_study.ipc2221_max_current(0.5, external=True), pcb_study.ipc2221_max_current(0.5, external=False))
        close = [((0, 0), (10, 0), 0.2, "a"), ((0, 0.4), (10, 0.4), 0.2, "b")]       # centre-to-centre 0.4 < 3*0.2
        far = [((0, 0), (10, 0), 0.2, "a"), ((0, 0.8), (10, 0.8), 0.2, "b")]
        same = [((0, 0), (10, 0), 0.2, "a"), ((0, 0.4), (10, 0.4), 0.2, "a")]        # same net: allowed
        cross = [((0, 0), (10, 0), 0.2, "a"), ((5, -3), (5, 3), 0.2, "b")]           # not parallel
        self.assertEqual(len(pcb_study.spacing_3w(close)), 1); self.assertEqual(pcb_study.spacing_3w(far), []); self.assertEqual(pcb_study.spacing_3w(same), []); self.assertEqual(pcb_study.spacing_3w(cross), [])
        z = pcb_study.microstrip_z0(0.35, 0.2, 0.035, 4.5)
        self.assertAlmostEqual(z, 87 / math.sqrt(4.5 + 1.41) * math.log(5.98 * 0.2 / (0.8 * 0.35 + 0.035)), places=9)   # the IPC-2141 formula itself (no independent ground truth available)
        self.assertGreater(pcb_study.microstrip_z0(0.2, 0.2, 0.035, 4.5), pcb_study.microstrip_z0(0.4, 0.2, 0.035, 4.5))  # narrower trace = higher impedance
    def test_board_with_stackup(self):
        board = BOARD.replace(' (net 0 ""', ' (setup (stackup (layer "F.Cu" (type "copper") (thickness 0.035)) (layer "d1" (type "core") (thickness 0.2) (epsilon_r 4.5)) (layer "B.Cu" (type "copper") (thickness 0.035)))) (net 0 ""', 1)
        with tempfile.NamedTemporaryFile("w", suffix=".kicad_pcb", delete=False) as f: f.write(board)
        r = pcb_study.study(f.name); os.unlink(f.name)
        self.assertIn("0.25", r["ipc2221_by_track_width"]); self.assertEqual(r["microstrip_impedance"]["assumed"]["epsilon_r"], 4.5)
        self.assertEqual(r["spacing_3w"]["violating_pairs"], 0)

if __name__ == "__main__":
    unittest.main()
