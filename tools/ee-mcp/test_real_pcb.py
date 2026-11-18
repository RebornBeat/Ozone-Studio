import os, re, sys, unittest
sys.path.insert(0, os.path.dirname(__file__))
import pcb_study

R = os.path.expanduser("~/ozone-data/real/pcb/")

def raw(path, pat):
    return len(re.findall(pat, open(path).read(), re.M))

class T(unittest.TestCase):
    def test_counts_match_the_raw_file_text_on_real_kicad_demo_boards(self):
        for name, fp, seg, via in (("pic_programmer", 63, 370, 6), ("interf_u", 25, 731, 84), ("video", 189, 7932, 808)):
            f = R + name + ".kicad_pcb"
            if not os.path.exists(f): continue
            r = pcb_study.study(f)
            self.assertEqual((r["footprints"], r["tracks"], r["vias"]), (fp, seg, via), name)
            self.assertEqual(r["footprints"], raw(f, r"^\t\(footprint "))     # independent count straight from the text

    def test_kicad10_files_have_nets_and_a_real_ground_zone(self):
        f = R + "pic_programmer.kicad_pcb"           # version 20260206: no numbered top-level net list, one GND zone
        if not os.path.exists(f): return
        r = pcb_study.study(f)
        self.assertGreater(r["nets"], 20, "nets are named on pads / tracks in KiCad 10 files (was 0)")
        self.assertTrue(r["has_ground_plane"], "the file has a GND zone (was missed)")
        g = R + "interf_u.kicad_pcb"                 # version 20241229: numbered nets, zone refers to net 100
        if os.path.exists(g):
            rg = pcb_study.study(g)
            self.assertGreater(rg["nets"], 100); self.assertTrue(rg["has_ground_plane"])

if __name__ == "__main__":
    unittest.main()
