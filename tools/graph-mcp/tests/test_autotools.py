import json, os, subprocess, sys, unittest
HERE = os.path.dirname(os.path.abspath(__file__)); RD = os.path.expanduser("~/ozone-data/real")
def run(tool, path): return json.loads(subprocess.run([sys.executable, os.path.join(HERE, "..", "autotool.py"), tool, path], capture_output=True, text=True, check=True).stdout.splitlines()[-1])
run1 = run
def run2(tool, a, b): return json.loads(subprocess.run([sys.executable, os.path.join(HERE, "..", "autotool.py"), tool, a, b], capture_output=True, text=True, check=True).stdout.splitlines()[-1])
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
def lab(rgb):
    c = [x / 255 for x in rgb]; c = [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c]
    X = 0.4124 * c[0] + 0.3576 * c[1] + 0.1805 * c[2]; Y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]; Z = 0.0193 * c[0] + 0.1192 * c[1] + 0.9505 * c[2]
    f = lambda t: t ** (1 / 3) if t > 216 / 24389 else (24389 / 27 * t + 16) / 116
    fx, fy, fz = f(X / 0.95047), f(Y), f(Z / 1.08883); return [116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)]

class V(unittest.TestCase):
    def _img(self, arr, name="x.png"):
        import cv2, tempfile; p = os.path.join(tempfile.mkdtemp(), name); cv2.imwrite(p, arr); return p
    def test_vfx_grain_ratio_tracks_the_added_noise(self):
        import numpy as np
        rng = np.random.default_rng(3); base = np.tile(np.linspace(80, 170, 320, dtype="float32"), (240, 1))
        mk = lambda sig: np.clip(np.stack([base + rng.normal(0, sig, base.shape)] * 3, axis=2), 0, 255).astype("uint8")
        a, b = self._img(mk(4), "a.png"), self._img(mk(8), "b.png")
        r = run2("vfx", b, a)["grain"]
        self.assertAlmostEqual(r["ratio_render_over_plate"], 2.0, delta=0.3, msg=r)
    def test_vfx_colour_difference_matches_an_independent_lab_computation(self):
        import numpy as np, math
        flat = lambda rgb: self._img(np.full((64, 64, 3), rgb[::-1], dtype="uint8"))      # cv2 writes BGR
        r = run2("vfx", flat((148, 120, 110)), flat((128, 128, 128)))["colour"]
        a, b = lab((148, 120, 110)), lab((128, 128, 128)); truth = math.dist(a, b)
        self.assertAlmostEqual(r["delta_e_of_means"], truth, delta=0.4, msg=(r, truth))
    @unittest.skipUnless(os.environ.get("OZONE_TEST_SCRATCH") and __import__("shutil").which("blender"), "Blender not available")
    def test_vfx_matte_edge_is_softer_with_a_wider_render_filter(self):
        import subprocess, tempfile
        d = tempfile.mkdtemp(); script = os.path.join(d, "r.py")
        open(script, "w").write("import bpy,sys\nout=sys.argv[sys.argv.index('--')+1]; fw=float(sys.argv[sys.argv.index('--')+2])\nbpy.ops.wm.read_factory_settings(use_empty=True)\nsc=bpy.context.scene; sc.render.engine='CYCLES'; sc.cycles.samples=16; sc.cycles.use_denoising=False; sc.cycles.filter_width=fw\nsc.render.film_transparent=True; sc.render.resolution_x=320; sc.render.resolution_y=240; sc.render.image_settings.color_mode='RGBA'; sc.render.filepath=out\nbpy.ops.mesh.primitive_uv_sphere_add(radius=1.5); \nl=bpy.data.lights.new('s','SUN'); l.energy=3; o=bpy.data.objects.new('s',l); sc.collection.objects.link(o)\ncam=bpy.data.cameras.new('c'); co=bpy.data.objects.new('c',cam); sc.collection.objects.link(co); sc.camera=co; co.location=(0,-6,0); co.rotation_euler=(1.5708,0,0)\nbpy.ops.render.render(write_still=True)\n")
        w = {}
        for fw in ("0.5", "4.0"):
            png = os.path.join(d, f"s{fw}.png"); subprocess.run(["blender", "-b", "--python", script, "--", png, fw], capture_output=True, timeout=300); w[fw] = run1("vfx", png)["matte"]["mean_edge_width_px"]
        self.assertGreater(w["4.0"], 1.5 * w["0.5"], w)

    def test_cinema_audio_visual_sync_distance_is_the_known_offset(self):
        import subprocess, tempfile
        d = tempfile.mkdtemp(); out = {}
        for tag, click in (("sync", 2.0), ("late", 1.5)):
            p = os.path.join(d, tag + ".mp4")
            subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=0x203060:s=160x90:r=25:d=2", "-f", "lavfi", "-i", "testsrc2=s=160x90:r=25:d=2", "-f", "lavfi", "-i", f"aevalsrc=if(between(t\\,{click}\\,{click + 0.03})\\,0.9*sin(2*PI*1000*t)\\,0):s=44100:d=4",
                            "-filter_complex", "[0:v][1:v]concat=n=2:v=1[v]", "-map", "[v]", "-map", "2:a", "-pix_fmt", "yuv420p", "-shortest", "-y", p], check=True)
            out[tag] = run1("cinema", p)["audio_visual_sync"]
        self.assertLess(out["sync"]["median_distance_to_nearest_onset_s"], 0.1, out); self.assertAlmostEqual(out["late"]["median_distance_to_nearest_onset_s"], 0.5, delta=0.12, msg=out)

if __name__ == "__main__": unittest.main()
