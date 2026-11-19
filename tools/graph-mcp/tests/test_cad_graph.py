"""Runs FreeCAD (slow, 1-3 minutes through the AppImage): builds a part with KNOWN structure (BaseSketch -> BasePad, HoleSketch -> HolePocket, BasePad -> HolePocket; both sketches fully constrained) and
checks the graph the extractor reads back. Set OZONE_RUN_FREECAD=1 to run."""
import json, os, subprocess, tempfile, unittest
APP = os.path.expanduser("~/Apps/FreeCAD_1.1.1-Linux-x86_64-py311.AppImage"); SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "cad-mcp", "freecad_graph.py")
@unittest.skipUnless(os.environ.get("OZONE_RUN_FREECAD") == "1" and os.path.exists(APP), "FreeCAD graph self-test is opt-in (OZONE_RUN_FREECAD=1)")
class T(unittest.TestCase):
    def test_known_part_graph(self):
        d = tempfile.mkdtemp(); out = os.path.join(d, "out.json")
        subprocess.run([APP, "--console", SCRIPT], env={**os.environ, "OZONE_CAD_SELFTEST": "1", "OZONE_CAD_OUT": out}, stdin=subprocess.DEVNULL, capture_output=True, timeout=900)
        r = json.load(open(out)); self.assertNotIn("error", r, r.get("trace")); self.assertTrue(r["ok"], r["drives"])
        self.assertTrue(all(v["fully_constrained"] for v in r["sketches"].values()))
        self.assertEqual(sorted(map(tuple, r["drives"])), [("BasePad", "HolePocket"), ("BaseSketch", "BasePad"), ("HoleSketch", "HolePocket")])
if __name__ == "__main__": unittest.main()
