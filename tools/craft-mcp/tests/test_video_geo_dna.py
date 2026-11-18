import json, math, os, subprocess, sys, tempfile, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import video, geo, dna

def make_video(path):
    rng = np.random.default_rng(3)
    def smooth_tex(h, w):
        # real footage is spatially smooth; white noise decorrelates under ANY shift, so a cut into noise is indistinguishable from panning over noise (found by testing)
        n = rng.integers(0, 255, size=(h, w, 3)).astype(float)
        k = np.ones(15) / 15
        for ax in (0, 1):
            n = np.apply_along_axis(lambda v: np.convolve(v, k, mode="same"), ax, n)
        n = (n - n.min()) / (n.max() - n.min()) * 180 + 40
        return n.astype(np.uint8)
    tex = smooth_tex(108, 192 + 4 * 80)    # shot B texture
    tex2 = smooth_tex(108, 192 + 4 * 80)   # DIFFERENT texture for the panning shot
    frames = []
    for _ in range(50): frames.append(np.full((108, 192, 3), (200, 30, 30), np.uint8))           # shot A: flat red, 2 s
    for _ in range(25): frames.append(tex[:, 0:192].copy())                                      # shot B: static texture, 1 s
    for i in range(75): frames.append(tex2[:, 4 * i:4 * i + 192].copy())                          # shot C: pan 4 px/frame (2 px in the 96-wide analysis), 3 s
    raw = np.stack(frames).tobytes()
    codec = ["-c:v", "libx264", "-crf", "8", "-pix_fmt", "yuv420p"] if subprocess.run(["ffmpeg", "-hide_banner", "-encoders"], capture_output=True, text=True).stdout.find("libx264") >= 0 else ["-c:v", "mpeg4", "-q:v", "1"]
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "192x108", "-r", "25", "-i", "-", *codec, "-y", path], input=raw, check=True)

class Video(unittest.TestCase):
    def test_cuts_pacing_exposure_and_motion(self):
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "t.mp4"); make_video(p)
            r = video.study(p)
        self.assertEqual(r["cuts"], [50, 75], r["cuts"])
        self.assertEqual(r["shot_count"], 3)
        self.assertAlmostEqual(r["pacing"]["average_shot_length_s"], 2.0, places=2)
        self.assertEqual(r["stream"]["fps"], 25.0); self.assertAlmostEqual(r["stream"]["aspect"], 1.778, places=2)
        a, b, c = r["shots"]
        self.assertEqual(a["motion"]["kind"], "no texture to track")
        self.assertEqual(b["motion"]["kind"], "static")
        self.assertEqual(c["motion"]["kind"], "pan/tilt-like drift", c["motion"])
        self.assertAlmostEqual(abs(c["motion"]["mean_dx"]), 2.0, delta=0.5)   # 4 px/frame at 192 wide = 2 px at 96 wide
        self.assertGreater(a["warm_minus_cool"], 0.3)                         # red shot is warm
        self.assertGreater(r["cut_consistency"][0]["luma_jump"], 10)

class Geo(unittest.TestCase):
    def test_square_area_and_distances(self):
        sq = {"type": "Polygon", "coordinates": [[[0, 0], [1, 0], [1, 1], [0, 1], [0, 0]]]}   # counter-clockwise
        r = geo.study_geojson(sq)
        want = geo.R ** 2 * math.radians(1) * math.sin(math.radians(1))                         # a lune strip's exact area for one parallel at 0 deg
        # the square spans lat 0..1, so use the closed form (sin(1deg) - sin(0))
        self.assertAlmostEqual(r["polygon_area_km2"], want, delta=want * 0.001)
        self.assertEqual(r["ring_issues_rfc7946"], {"unclosed": 0, "exterior_clockwise": 0, "interior_counter_clockwise": 0})
        cw = {"type": "Polygon", "coordinates": [[[0, 0], [0, 1], [1, 1], [1, 0], [0, 0]]]}
        self.assertEqual(geo.study_geojson(cw)["ring_issues_rfc7946"]["exterior_clockwise"], 1)
        un = {"type": "Polygon", "coordinates": [[[0, 0], [1, 0], [1, 1], [0, 1]]]}
        self.assertEqual(geo.study_geojson(un)["ring_issues_rfc7946"]["unclosed"], 1)
        lp = {"type": "LineString", "coordinates": [[-0.1276, 51.5072], [2.3522, 48.8566]]}
        self.assertAlmostEqual(geo.study_geojson(lp)["line_length_km"], 343.5, delta=2.0)      # London-Paris great circle
        proj = {"type": "Point", "coordinates": [500000, 4649776]}
        self.assertTrue(geo.study_geojson(proj)["coordinate_range"]["looks_projected"])
    def test_gpx(self):
        import xml.etree.ElementTree as ET
        x = '''<gpx xmlns="http://www.topografix.com/GPX/1/1"><trk><trkseg>
        <trkpt lat="0" lon="0.00"><ele>100</ele><time>2026-01-01T00:00:00Z</time></trkpt>
        <trkpt lat="0" lon="0.01"><ele>110</ele><time>2026-01-01T00:00:10Z</time></trkpt>
        <trkpt lat="0" lon="0.02"><ele>105</ele><time>2026-01-01T00:02:10Z</time></trkpt></trkseg></trk></gpx>'''
        r = geo.study_gpx(ET.fromstring(x))
        self.assertAlmostEqual(r["distance_km"], geo.R * math.radians(0.02), delta=0.01)
        self.assertEqual((r["elevation_gain_m"], r["elevation_loss_m"]), (10.0, 5.0))
        self.assertEqual(r["time_gaps_over_60s"], 1)

class Dna(unittest.TestCase):
    def test_orfs_gc_and_wallace(self):
        orf = "ATG" + "GCT" * 40 + "TAA"                                   # 41 codons incl. ATG
        rev = orf.translate(dna.COMP)[::-1]
        seq = "GGG" + orf + "CCC" + "TT" + rev + "AA"
        fa = ">test seq\n" + seq + "\n>short\nATGC\n"
        with tempfile.NamedTemporaryFile("w", suffix=".fa", delete=False) as f: f.write(fa)
        r = dna.study(f.name); os.unlink(f.name)
        self.assertEqual(r["record_count"], 2)
        a, s = r["records"]
        self.assertEqual(a["length"], len(seq))
        self.assertEqual(a["orfs"]["count"], 2, a["orfs"])
        self.assertEqual(a["orfs"]["longest_codons"], 41)
        self.assertEqual({o["strand"] for o in [a["orfs"]["longest"]]} <= {"+", "-"}, True)
        gc = (seq.count("G") + seq.count("C")) / len(seq) * 100
        self.assertAlmostEqual(a["gc_percent"], round(gc, 2), places=2)
        self.assertEqual(s["tm_wallace_c"], 12)                              # 4*2 + 2*2

if __name__ == "__main__":
    unittest.main()
