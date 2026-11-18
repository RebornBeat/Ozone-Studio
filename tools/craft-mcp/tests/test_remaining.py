import math, os, sys, tempfile, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import chem, prot, depth, hyper, antenna, stackup

def xyz(atoms): return f"{len(atoms)}\ntest\n" + "\n".join(f"{e} {x} {y} {z}" for e, x, y, z in atoms)

class Chem(unittest.TestCase):
    def test_water_benzene_and_valence(self):
        a = math.radians(104.5)
        w = chem.study_atoms(chem.parse(xyz([("O", 0, 0, 0), ("H", 0.9572, 0, 0), ("H", 0.9572 * math.cos(a), 0.9572 * math.sin(a), 0)])))
        self.assertEqual((w["formula_hill"], w["inferred_bonds"], w["rings_cyclomatic"], w["valence_violations"]), ("H2O", 2, 0, []))
        self.assertAlmostEqual(w["molecular_weight"], 18.015, places=3); self.assertAlmostEqual(w["mean_bond_length_angstrom"]["H-O"], 0.957, places=3)
        at = []
        for k in range(6):
            t = math.radians(60 * k); at += [("C", 1.397 * math.cos(t), 1.397 * math.sin(t), 0), ("H", 2.484 * math.cos(t), 2.484 * math.sin(t), 0)]
        b = chem.study_atoms(chem.parse(xyz(at)))
        self.assertEqual((b["formula_hill"], b["inferred_bonds"], b["rings_cyclomatic"], b["components"]), ("C6H6", 12, 1, 1))
        self.assertAlmostEqual(b["molecular_weight"], 78.114, places=3)
        self.assertAlmostEqual(b["mean_bond_length_angstrom"]["C-C"], 1.397, places=3); self.assertAlmostEqual(b["mean_bond_length_angstrom"]["C-H"], 1.087, places=3)
        ch5 = chem.study_atoms(chem.parse(xyz([("C", 0, 0, 0), ("H", 1.09, 0, 0), ("H", -1.09, 0, 0), ("H", 0, 1.09, 0), ("H", 0, -1.09, 0), ("H", 0, 0, 1.09)])))
        self.assertEqual(ch5["valence_violations"][0]["bonds"], 5)

class Prot(unittest.TestCase):
    def test_masses_ions_gravy_trypsin(self):
        self.assertAlmostEqual(prot.mass("GG"), 132.053493, places=5); self.assertAlmostEqual(prot.mass("GG") + prot.PROTON, 133.060769, places=5)
        b, y = prot.by_ions("GA"); self.assertAlmostEqual(b[0], 58.02874, places=4); self.assertAlmostEqual(y[0], 90.054955, places=4)
        self.assertAlmostEqual(prot.gravy("A"), 1.8); self.assertAlmostEqual(prot.gravy("AIR"), 0.6)
        self.assertEqual(prot.tryptic("AKPRGGK"), ["AKPR", "GGK"])            # K before P is not cleaved
        r = prot.study_seq("t", "AAAAAAKGGGGGGR"); self.assertEqual(r["tryptic_peptides"], 2); self.assertIn("first_peptide_ions", r)
        self.assertEqual(r["first_peptide_ions"]["peptide"], "AAAAAAK")

class Depth(unittest.TestCase):
    def test_plane_invalid_discontinuity_noise_and_baseline(self):
        v, u = np.mgrid[0:60, 0:80]; Z = 2 + 0.01 * u + 0.02 * v
        Z[:6, :] = 0                                                         # 480 of 4800 pixels invalid = 10 %
        r = depth.study_depth(Z)
        self.assertAlmostEqual(r["invalid_share"], 0.10, places=3)
        self.assertAlmostEqual(r["plane_fit"]["slope_u_m_per_px"], 0.01, delta=1e-4); self.assertAlmostEqual(r["plane_fit"]["slope_v_m_per_px"], 0.02, delta=1e-4)
        S = np.full((60, 80), 2.0); S[:, 40:] += 1.0
        self.assertGreater(depth.study_depth(S)["discontinuity_share"], 0.005); self.assertEqual(depth.study_depth(np.full((20, 20), 2.0))["discontinuity_share"], 0.0)
        rng = np.random.default_rng(5); N = Z + rng.standard_normal(Z.shape) * 0.002 * Z ** 2; N[:6, :] = 0
        n = depth.study_depth(N)["noise_vs_distance_residual_std_m"]; self.assertGreater(n["far"], 1.5 * n["near"], n)
        e1 = depth.depth_error_from_disparity(600, 0.1, 3.0, 0.25); self.assertAlmostEqual(e1, 0.0375, places=6)
        self.assertAlmostEqual(depth.depth_error_from_disparity(600, 0.2, 3.0, 0.25), e1 / 2, places=9)    # doubling the baseline halves the error

class Hyper(unittest.TestCase):
    def test_mixture_cube(self):
        wl = np.linspace(400, 1000, 50); soil = 0.1 + 0.0003 * (wl - 400); veg = np.where(wl < 700, 0.05, np.where(wl < 800, 0.05 + 0.45 * (wl - 700) / 100, 0.5))
        R = C = 20; f = np.linspace(0.1, 0.9, R * C).reshape(R, C); rng = np.random.default_rng(6)
        cube = f[..., None] * veg + (1 - f[..., None]) * soil + 0.0005 * rng.standard_normal((R, C, 50)); cube[:, :, 10] = 0.3 + 0.1 * rng.standard_normal((R, C))
        r = hyper.study_cube(cube, wl)
        self.assertEqual(r["noisy_band_indices"], [10], r["noisy_band_indices"])
        self.assertLessEqual(r["pca_components_for_99pct_variance"], 2)
        ir, inn = int(np.argmin(abs(wl - 670))), int(np.argmin(abs(wl - 800)))
        nd = lambda ff: ((ff * veg[inn] + (1 - ff) * soil[inn]) - (ff * veg[ir] + (1 - ff) * soil[ir])) / ((ff * veg[inn] + (1 - ff) * soil[inn]) + (ff * veg[ir] + (1 - ff) * soil[ir]))
        self.assertAlmostEqual(r["ndvi"]["min"], nd(0.1), delta=0.01); self.assertAlmostEqual(r["ndvi"]["max"], nd(0.9), delta=0.01)
        self.assertAlmostEqual(hyper.sam(veg, 3 * veg), 0.0, places=6)         # brightness-insensitive
        self.assertGreater(hyper.sam(veg, soil), 10.0)
        self.assertAlmostEqual(r["median_band_spacing_nm"], 600 / 49, places=2)

class Antenna(unittest.TestCase):
    def test_sinc2_pattern(self):
        th = np.arange(-180, 180, 0.05); x = th / 10.0
        P = np.where(np.abs(x) < 1e-12, 1.0, (np.sin(np.pi * x) / (np.pi * np.where(x == 0, 1, x))) ** 2); g = 10 * np.log10(np.maximum(P, 1e-6))
        r = antenna.study_pattern(th, g)
        self.assertAlmostEqual(r["half_power_beamwidth_deg"], 8.859, delta=0.05)                   # sinc^2 half-power width = 0.8859 in x-units (x = theta / 10)
        self.assertAlmostEqual(r["largest_sidelobe_db_below_peak"], 13.26, delta=0.1)              # first sidelobe of a uniform aperture
        self.assertGreater(r["front_to_back_db"], 30.0)
    def test_cos_n_pattern_and_vswr(self):
        n = 10; th = np.arange(-180, 180, 0.1); c = np.cos(np.radians(th)); g = np.where(np.abs(th) < 90, 10 * np.log10(np.maximum(c, 1e-9) ** n), -30.0); g = np.maximum(g, -30.0)
        r = antenna.study_pattern(th, g)
        self.assertAlmostEqual(r["half_power_beamwidth_deg"], 2 * math.degrees(math.acos(0.5 ** (1 / n))), delta=0.1)
        self.assertAlmostEqual(r["front_to_back_db"], 30.0, delta=0.5)
        self.assertAlmostEqual(antenna.vswr_to_return_loss_db(2.0), 9.5424, places=3)

class Stackup(unittest.TestCase):
    def test_worst_case_and_rss(self):
        r = stackup.stack([{"name": "A", "nominal": 20, "plus": .1, "minus": .1, "direction": 1}, {"name": "B", "nominal": 8, "plus": .2, "minus": .2, "direction": -1}, {"name": "C", "nominal": 5, "plus": .2, "minus": .2, "direction": -1}])
        self.assertEqual(r["nominal_gap"], 7.0); self.assertEqual(r["worst_case"], [6.5, 7.5]); self.assertAlmostEqual(r["rss_plus_minus"], 0.3, places=6)
        self.assertAlmostEqual(r["largest_contributor"]["share_of_squared_budget"], 0.04 / 0.09, places=3)

if __name__ == "__main__":
    unittest.main()
