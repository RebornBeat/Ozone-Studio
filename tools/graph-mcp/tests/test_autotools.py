import json, os, subprocess, sys, unittest
HERE = os.path.dirname(os.path.abspath(__file__)); RD = os.path.expanduser("~/ozone-data/real")
def run(tool, path): return json.loads(subprocess.run([sys.executable, os.path.join(HERE, "..", "autotool.py"), tool, path], capture_output=True, text=True, check=True).stdout.splitlines()[-1])
class T(unittest.TestCase):
    @unittest.skipUnless(os.path.exists(f"{RD}/mesh/spot.obj"), "real Spot mesh not available")
    def test_spot_is_a_closed_genus_zero_surface(self):
        r = run("mesh_check", f"{RD}/mesh/spot.obj")
        self.assertTrue(r["watertight"]); self.assertEqual(r["euler_number"], 2, "V - E + F = 2 for a sphere-like closed surface"); self.assertEqual(r["genus"], 0); self.assertEqual(r["bodies"], 1)
    @unittest.skipUnless(os.path.exists(f"{RD}/geo/ne_110m_countries.geojson"), "real Natural Earth not available")
    def test_germany_geodesic_area_matches_the_published_figure(self):
        r = run("geo", f"{RD}/geo/ne_110m_countries.geojson"); de = [f for f in r["features"] if f["name"] == "Germany"][0]
        self.assertTrue(de["valid"]); self.assertAlmostEqual(de["geodesic_area_km2"] / 357114, 1.0, delta=0.03)     # 357,114 km2 (Destatis / CIA); 110m generalisation costs a little
    @unittest.skipUnless(os.path.exists(f"{RD}/bio/hba_human_P69905.fasta"), "real hemoglobin not available")
    def test_hemoglobin_alpha_mass_and_isoelectric_point(self):
        p = run("protein", f"{RD}/bio/hba_human_P69905.fasta")["proteins"][0]
        self.assertEqual(p["length"], 142); self.assertAlmostEqual(p["molecular_weight"], 15258, delta=3)   # UniProt P69905: 15,258 Da (initiator Met included)
        self.assertTrue(8.3 < p["isoelectric_point"] < 9.0, p)
    @unittest.skipUnless(os.path.exists(f"{RD}/chem/caffeine_cid2519.sdf"), "real caffeine not available")
    def test_caffeine_identity_formula_and_rings(self):
        m = run("chem", f"{RD}/chem/caffeine_cid2519.sdf")["molecules"][0]
        from rdkit import Chem
        self.assertEqual(m["canonical_smiles"], Chem.MolToSmiles(Chem.MolFromSmiles("CN1C=NC2=C1C(=O)N(C(=O)N2C)C")), "same molecule as the PubChem isomeric SMILES")
        self.assertEqual(m["formula"], "C8H10N4O2"); self.assertAlmostEqual(m["molecular_weight"], 194.19, delta=0.02); self.assertEqual(m["rings"], 2)
    @unittest.skipUnless(os.path.exists(f"{RD}/video/sintel_trailer-480p.mp4"), "real Sintel trailer not available")
    def test_scenes_returns_independent_cut_lists(self):
        r = run("scenes", f"{RD}/video/sintel_trailer-480p.mp4"); self.assertEqual(r["fps"], 24.0); self.assertGreater(r["content"]["scene_count"], 5); self.assertGreater(r["adaptive"]["scene_count"], 5)
if __name__ == "__main__": unittest.main()
