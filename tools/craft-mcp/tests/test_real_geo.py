import json, os, sys, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import geo

REAL = os.path.expanduser("~/ozone-data/real/geo/ne_110m_countries.geojson")

class T(unittest.TestCase):
    def test_hole_is_subtracted_and_winding_reported(self):
        outer = [[0, 0], [0, 10], [10, 10], [10, 0], [0, 0]]            # clockwise exterior
        hole = [[3, 3], [7, 3], [7, 7], [3, 7], [3, 3]]
        fc = {"type": "FeatureCollection", "features": [{"type": "Feature", "properties": {"NAME": "square"}, "geometry": {"type": "Polygon", "coordinates": [outer, hole]}}]}
        r = geo.study_geojson(fc)
        full = abs(geo.ring_area_km2(outer)); h = abs(geo.ring_area_km2(hole))
        self.assertAlmostEqual(r["largest_features"][0]["area_km2"], full - h, delta=1.0)
        self.assertTrue(r["dominant_exterior_winding"].startswith("clockwise"))

    @unittest.skipUnless(os.path.exists(REAL), "real Natural Earth file not present")
    def test_real_countries_match_published_areas(self):
        r = geo.study(REAL)
        rows = {f["name"]: f["area_km2"] for f in geo.feature_table(json.load(open(REAL)), top=200)}
        for name, published, tol in (("France", 643801, 0.01), ("Australia", 7692024, 0.01), ("Brazil", 8515767, 0.01), ("Egypt", 1002450, 0.01)):
            self.assertAlmostEqual(rows[name] / published, 1.0, delta=tol, msg=f"{name} {rows[name]} vs {published}")
        self.assertGreater(rows["Switzerland"] / 41285, 1.05, "at 1:110m small countries are coarse (real-data insight: +11.5 % measured)")

if __name__ == "__main__":
    unittest.main()
