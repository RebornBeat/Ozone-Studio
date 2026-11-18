"""Real-data CAD test (slow: runs the FreeCAD AppImage, ~1-2 min per file). Skips when the real files or FreeCAD are absent. Run: python3 tools/cad-mcp/tests_real_cad.py"""
import json, os, subprocess, sys, tempfile, unittest
HERE = os.path.dirname(os.path.abspath(__file__))
APP = os.path.expanduser("~/Apps/FreeCAD_1.1.1-Linux-x86_64-py311.AppImage")
FC = os.path.expanduser("~/ozone-data/real/cad/608ZZ_Ball_Bearing.fcstd")
STEP = os.path.expanduser("~/ozone-data/real/cad/608ZZ_Ball_Bearing.step")

def run(path):
    with tempfile.TemporaryDirectory() as d:
        out = os.path.join(d, "o.json")
        subprocess.run([APP, "--console", os.path.join(HERE, "freecad_study.py")], env={**os.environ, "OZONE_CAD_FILE": path, "OZONE_CAD_OUT": out}, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=900)
        return json.load(open(out))

@unittest.skipUnless(os.path.exists(APP) and os.path.exists(FC) and os.path.exists(STEP), "FreeCAD or the real 608ZZ files absent")
class T(unittest.TestCase):
    def test_608zz_matches_the_standard_dimensions_and_the_step_export(self):
        r = run(FC)["output"]
        finals = [s for s in r["solids"] if s["is_final_part"]]
        self.assertEqual(len(finals), 1, r["solids"])
        f = finals[0]
        self.assertEqual(sorted(f["bbox"]), [7.0, 22.0, 22.0], "608ZZ is 22 x 22 x 7 mm")
        self.assertIn(4.0, f["cylinder_radii_mm"], "bore 8 mm")
        self.assertIn(11.0, f["cylinder_radii_mm"], "outer 22 mm")
        self.assertTrue(any(not s["is_final_part"] for s in r["solids"]), "the Revolution feature is consumed by the Chamfer")
        st = run(STEP)["output"]["solids"][0]
        self.assertAlmostEqual(st["volume"], f["volume"], delta=0.01, msg="the STEP export is the final feature")
        sk = r["sketches"][0]
        self.assertFalse(sk["fully_constrained"]); self.assertGreater(sk["constraints"]["geometric"], 20)

if __name__ == "__main__":
    unittest.main()
