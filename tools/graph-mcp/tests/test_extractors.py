import json, math, os, sys, tempfile, unittest
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..")); sys.path.insert(0, os.path.join(HERE, "..", "extractors"))
from collections import Counter
REAL = os.path.expanduser("~/ozone-data/real/graphfork")
SCRATCH = os.environ.get("OZONE_TEST_SCRATCH", "")

def types(r): return Counter(n["node_type"] for n in r["nodes"])
def etypes(r): return Counter(e["edge_type"] for e in r["edges"])
def valid(r):
    ids = {n["node_id"] for n in r["nodes"]}
    assert len(ids) == len(r["nodes"]), "unique node ids"
    assert all(e["from_node"] in ids and e["to_node"] in ids for e in r["edges"]), "edges point at real nodes"

class T(unittest.TestCase):
    @unittest.skipUnless(os.path.exists(f"{REAL}/phix174.fasta"), "real phiX174 genome not downloaded")
    def test_phix174_real_genome_genes_are_found_at_their_annotated_coordinates(self):
        import dna
        r = dna.extract(f"{REAL}/phix174.fasta"); valid(r)
        orfs = {(n["properties"]["start"], n["properties"]["end"], n["properties"]["strand"]) for n in r["nodes"] if n["node_type"] == "ORF"}
        # NC_001422.1 annotation (NCBI): F 1001..2284, G 2395..2922, H 2931..3917, D 390..848, E 568..843, J 848..964 (+ strand, ATG start, stop included)
        for gene, span in {"F": (1001, 2284), "G": (2395, 2922), "H": (2931, 3917), "D": (390, 848), "E": (568, 843)}.items():
            self.assertIn((span[0], span[1], "+"), orfs, f"gene {gene} {span} not found; ORFs: {sorted(orfs)[:12]}")
        self.assertGreater(etypes(r)["Overlaps"], 0, "E is nested inside D: overlapping ORFs are related")
        self.assertEqual(types(r)["Sequence"], 1)
        self.assertEqual(r["nodes"][0]["properties"]["length"], 5386)
        self.assertEqual(sum(1 for e in r["edges"] if e["edge_type"] == "TranslatesTo"), types(r)["ORF"])

    @unittest.skipUnless(os.path.exists(f"{REAL}/ubiquitin.fasta"), "real ubiquitin sequence not downloaded")
    def test_ubiquitin_real_sequence_tryptic_peptides_and_masses(self):
        import protein
        r = protein.extract(f"{REAL}/ubiquitin.fasta"); valid(r)
        pep = {n["name"]: n["properties"]["monoisotopic_mass"] for n in r["nodes"] if n["node_type"] == "Peptide"}
        lif = [n for n in r["nodes"] if n["node_type"] == "Peptide" and n["content"] == "LIFAGK"][0]
        tls = [n for n in r["nodes"] if n["node_type"] == "Peptide" and n["content"] == "TLSDYNIQK"][0]
        self.assertAlmostEqual(lif["properties"]["monoisotopic_mass"], 647.4006, 3)    # [M+H]+ 648.408, the textbook ubiquitin tryptic peptide
        self.assertAlmostEqual(tls["properties"]["monoisotopic_mass"], 1080.5451, 3)   # residue sum + water; [M+H]+ = 1081.5524
        self.assertEqual(etypes(r)["PartOf"], types(r)["Peptide"])
        self.assertEqual(etypes(r)["Follows"], types(r)["Chunk"] - 1 + types(r)["Peptide"] - 1)

    def test_benzene_has_twelve_atoms_twelve_bonds_and_one_six_ring(self):
        import chem
        lines = ["12", "benzene"]
        for k in range(6):
            a = math.radians(60 * k); lines.append(f"C {1.39 * math.cos(a):.5f} {1.39 * math.sin(a):.5f} 0.0")
        for k in range(6):
            a = math.radians(60 * k); lines.append(f"H {2.48 * math.cos(a):.5f} {2.48 * math.sin(a):.5f} 0.0")
        p = tempfile.mktemp(suffix=".xyz"); open(p, "w").write("\n".join(lines))
        r = chem.extract(p); valid(r)
        self.assertEqual(types(r)["Atom"], 12); self.assertEqual(etypes(r)["BondedTo"], 12)
        rings = [n for n in r["nodes"] if n["node_type"] == "Ring"]
        self.assertEqual(len(rings), 1); self.assertEqual(rings[0]["properties"]["size"], 6)

    def test_petersen_graph(self):
        import net
        edges = [(i, (i + 1) % 5) for i in range(5)] + [(i, i + 5) for i in range(5)] + [(5 + i, 5 + (i + 2) % 5) for i in range(5)]
        p = tempfile.mktemp(suffix=".csv"); open(p, "w").write("\n".join(f"{a},{b}" for a, b in edges))
        r = net.extract(p); valid(r)
        self.assertEqual(types(r)["Node"], 10); self.assertEqual(etypes(r)["ConnectedTo"], 15); self.assertEqual(types(r)["Component"], 1)
        self.assertTrue(all(n["properties"]["degree"] == 3 for n in r["nodes"] if n["node_type"] == "Node"))

    def test_urdf_two_link_arm(self):
        import kin
        u = '<robot name="arm"><link name="base"/><link name="l1"/><link name="l2"/><joint name="j1" type="revolute"><parent link="base"/><child link="l1"/><axis xyz="0 0 1"/><limit lower="-1.5" upper="1.5"/></joint><joint name="j2" type="revolute"><parent link="l1"/><child link="l2"/><axis xyz="0 0 1"/><limit lower="-2" upper="2"/></joint></robot>'
        p = tempfile.mktemp(suffix=".urdf"); open(p, "w").write(u)
        r = kin.extract(p); valid(r)
        self.assertEqual(types(r)["Link"], 3); self.assertEqual(types(r)["Joint"], 2); self.assertEqual(etypes(r)["FollowedByJoint"], 1); self.assertEqual(etypes(r)["JointConstrains"], 2)

    def test_geojson_containment_and_nearest(self):
        import geo
        gj = {"type": "FeatureCollection", "features": [
            {"type": "Feature", "properties": {"name": "square"}, "geometry": {"type": "Polygon", "coordinates": [[[0, 0], [10, 0], [10, 10], [0, 10], [0, 0]]]}},
            {"type": "Feature", "properties": {"name": "inside"}, "geometry": {"type": "Point", "coordinates": [5, 5]}},
            {"type": "Feature", "properties": {"name": "outside"}, "geometry": {"type": "Point", "coordinates": [20, 20]}}]}
        p = tempfile.mktemp(suffix=".geojson"); json.dump(gj, open(p, "w"))
        r = geo.extract(p); valid(r)
        name = {n["node_id"]: n["name"] for n in r["nodes"]}
        within = [(name[e["from_node"]], name[e["to_node"]]) for e in r["edges"] if e["edge_type"] == "Within"]
        self.assertEqual(within, [("inside", "square")], within)
        self.assertEqual(etypes(r)["NearTo"], 3)

    def test_mesh_poles_regions_and_symmetry_on_a_cube(self):
        import mesh
        v = [[0,0,0],[1,0,0],[1,1,0],[0,1,0],[0,0,1],[1,0,1],[1,1,1],[0,1,1]]
        f = [[0,3,2,1],[4,5,6,7],[0,1,5,4],[2,3,7,6],[1,2,6,5],[3,0,4,7]]
        p = tempfile.mktemp(suffix=".obj")
        open(p, "w").write("\n".join([f"v {a} {b} {c}" for a, b, c in v] + ["f " + " ".join(str(i + 1) for i in q) for q in f]))
        r = mesh.extract(p); valid(r)
        self.assertEqual(types(r)["Region"], 6, "six planar faces"); self.assertEqual(types(r)["Pole"], 8, "eight valence-3 corners"); self.assertGreaterEqual(etypes(r)["AdjacentTo"], 12)
        self.assertGreater(etypes(r)["SimilarTo"], 0, "opposite faces mirror each other")

    @unittest.skipUnless(SCRATCH and os.path.exists(f"{SCRATCH}/m3d/sphere.obj"), "Blender sphere not available")
    def test_blender_uv_sphere_has_exactly_its_two_poles(self):
        import mesh
        r = mesh.extract(f"{SCRATCH}/m3d/sphere.obj"); valid(r)
        poles = [n for n in r["nodes"] if n["node_type"] == "Pole"]
        self.assertEqual(sorted(p["properties"]["valence"] for p in poles), [32, 32])

    def test_pcb_known_board(self):
        import pcb
        sys.path.insert(0, os.path.join(HERE, "..", "..", "ee-mcp"))
        import test_pcb_study
        p = tempfile.mktemp(suffix=".kicad_pcb"); open(p, "w").write(test_pcb_study.BOARD)
        r = pcb.extract(p); valid(r)
        self.assertEqual(types(r)["Component"], 4); self.assertEqual(types(r)["Net"], 2)
        dec = [e for e in r["edges"] if e["edge_type"] == "Supports"]
        self.assertEqual(sorted(e["properties"]["distance_mm"] for e in dec), [2.0, 15.0], "C1 pad (102,100) is 2 mm from U1 pad (100,100); C2 pad (115,100) is 15 mm")
        self.assertGreaterEqual(etypes(r)["ConnectedTo"], 6)

    def test_planted_alpha_in_channel_two_is_the_alpha_peak_in_every_window(self):
        import numpy as np, sigseries as sg
        fs = 250; t = np.arange(fs * 6) / fs; rng = np.random.default_rng(1)
        data = 0.1 * rng.standard_normal((3, len(t))); data[1] += 5 * np.sin(2 * np.pi * 10 * t)
        p = tempfile.mktemp(suffix=".npz"); np.savez(p, data=data, fs=fs, names=np.array(["Fz", "Cz", "Pz"]))
        r = sg.extract(p); valid(r)
        name = {n["node_id"]: n["name"] for n in r["nodes"]}
        alpha = [name[e["to_node"]] for e in r["edges"] if e["edge_type"] == "DetectedAt" and e["properties"]["band"] == "alpha"]
        self.assertEqual(alpha, ["Cz"] * 6, alpha)
        self.assertEqual(types(r)["Window"], 6); self.assertEqual(etypes(r)["Precedes"], 5)

    @unittest.skipUnless(os.path.exists(os.path.expanduser("~/ozone-data/real/eeg/karaone_mm05_start_120s.npz")), "real KaraOne EEG not available")
    def test_real_karaone_eeg_62_channels_120_windows(self):
        import sigseries as sg
        r = sg.extract(os.path.expanduser("~/ozone-data/real/eeg/karaone_mm05_start_120s.npz")); valid(r)
        self.assertEqual(types(r)["Channel"], 62); self.assertEqual(types(r)["Window"], 120); self.assertEqual(types(r)["Band"], 5)
        self.assertGreater(etypes(r)["DetectedAt"], 300); self.assertGreater(etypes(r)["CorrelatesWith"], 0)

    @unittest.skipUnless(os.path.exists(os.path.expanduser("~/Projects/Ozone-Studio/tools/cerebrix-mcp/data/sentdex_extracted/model_data/data/none")), "real Sentdex BCI data not available")
    def test_real_sentdex_bci_spectral_frames(self):
        import glob, sigseries as sg
        f = sorted(glob.glob(os.path.expanduser("~/Projects/Ozone-Studio/tools/cerebrix-mcp/data/sentdex_extracted/model_data/data/none/*.npy")))[0]
        import numpy as np
        frames = np.load(f, mmap_mode="r").shape[0]      # real files vary: 250, 375, 500 or 750 frames (the Cerebrix docs say 250) — found with this test
        r = sg.extract(f); valid(r)
        self.assertEqual(types(r)["Channel"], 16); self.assertEqual(types(r)["Window"], frames // 25, "one window per second at 25 frames/s"); self.assertEqual(types(r)["Band"], 0, "spectral frames carry no time-domain band analysis")

    def test_grid_two_plateaus_make_two_zones_with_the_right_relation(self):
        import numpy as np, grid
        a = np.zeros((64, 64)); a[:, 32:] = 10.0
        p = tempfile.mktemp(suffix=".npy"); np.save(p, a)
        r = grid.extract(p); valid(r)
        zs = [n for n in r["nodes"] if n["node_type"] == "Zone"]
        self.assertEqual(len(zs), 2, [z["content"] for z in zs]); self.assertTrue(all(abs(z["properties"]["area_share"] - 0.5) < 0.02 for z in zs))
        self.assertEqual(etypes(r)["AdjacentTo"], 1); self.assertTrue(etypes(r)["LeftOf"] + etypes(r)["RightOf"] == 1)
        self.assertEqual(len(r["analysis"]["tile_classes"]), 32 * 32, "the raw tile class map is kept")

    def test_audio_a_major_arpeggio_chords_and_timeline(self):
        import numpy as np, wave, audio
        sr = 22050; f = [440.0, 554.37, 659.25]; x = []
        for rep in range(8):
            for fr in f:
                t = np.arange(int(0.5 * sr)) / sr; x.append(0.3 * np.sin(2 * np.pi * fr * t) * np.exp(-2 * t))
        x = np.concatenate(x); p = tempfile.mktemp(suffix=".wav")
        w = wave.open(p, "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(sr); w.writeframes((x * 32767).astype("<i2").tobytes()); w.close()
        r = audio.extract(p); valid(r)
        chords = [n["properties"]["chord"] for n in r["nodes"] if n["node_type"] == "Chord"]
        self.assertIn("A", chords, chords); self.assertEqual(types(r)["Track"], 1); self.assertGreater(etypes(r)["Precedes"], 2)

    def test_video_two_scenes_cut_at_the_known_frame(self):
        import subprocess, video
        p = tempfile.mktemp(suffix=".mp4")
        subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=0x203060:s=160x90:r=25:d=2", "-f", "lavfi", "-i", "testsrc2=s=160x90:r=25:d=2", "-filter_complex", "[0:v][1:v]concat=n=2:v=1[v]", "-map", "[v]", "-pix_fmt", "yuv420p", "-y", p], check=True)
        r = video.extract(p); valid(r)
        self.assertEqual(types(r)["Shot"], 2, types(r)); self.assertEqual(types(r)["Transition"], 1); self.assertEqual(etypes(r)["Precedes"], 2)
        tr = [n for n in r["nodes"] if n["node_type"] == "Transition"][0]
        self.assertEqual(tr["properties"]["kind"], "hard cut"); self.assertAlmostEqual(tr["properties"]["start_s"], 2.0, 1, "the scenes join at 2 s (frame 50 at 25 fps)")

    @unittest.skipUnless(os.path.exists(os.path.expanduser("~/ozone-data/real/video/sintel_trailer-480p.mp4")), "real Sintel trailer not available")
    def test_real_sintel_trailer_transitions_agree_with_pyscenedetect(self):
        import video
        f = os.path.expanduser("~/ozone-data/real/video/sintel_trailer-480p.mp4"); r = video.extract(f); valid(r)
        self.assertEqual(types(r)["Shot"], types(r)["Transition"] + 1)
        self.assertLess(types(r)["Transition"], 30, "the raw detector's 166 flashes are grouped into a handful of transitions")
        try:
            from scenedetect import detect, ContentDetector
        except ImportError:
            self.skipTest("scenedetect not installed")
        theirs = [s[0].frame_num / 24.0 for s in detect(f, ContentDetector(threshold=27.0))[1:]]
        mine = [n["properties"]["start_s"] for n in r["nodes"] if n["node_type"] == "Transition"]
        hit = sum(1 for t in theirs if any(abs(t - m) <= 0.25 for m in mine))
        # NO ground truth exists for this trailer: two independent detectors agreeing on part of the cuts is the honest measurement (measured 2026-11-18: 5 of PySceneDetect's 11 cuts within 0.25 s);
        # the assertion is a sanity floor, not a claim of accuracy
        self.assertGreaterEqual(hit, 4, f"PySceneDetect cuts {theirs} vs mine {mine}")

    def test_text_flesch_discourse_definition_and_citations_on_known_sentences(self):
        import text
        p = tempfile.mktemp(suffix=".txt")
        open(p, "w").write("The cat sat on the mat.")
        r = text.extract(p); valid(r); d = r["nodes"][0]["properties"]
        self.assertAlmostEqual(d["flesch_reading_ease"], 206.835 - 1.015 * 6 - 84.6 * 1, 2)      # 6 words, 6 syllables, 1 sentence = 116.145
        self.assertAlmostEqual(d["flesch_kincaid_grade"], 0.39 * 6 + 11.8 * 1 - 15.59, 2)
        open(p, "w").write("It rained all day. However, we went out. Therefore, we got wet. A noun is a word that names something, as argued by (Smith et al., 2019) and in [3].")
        r = text.extract(p); valid(r)
        name = {n["node_id"]: n["name"] for n in r["nodes"]}
        rel = [(e["edge_type"], name[e["from_node"]][:12], name[e["to_node"]][:12]) for e in r["edges"] if e["edge_type"] in ("Contrasts", "Causes")]
        self.assertEqual(rel, [("Contrasts", "However, we ", "It rained al"), ("Causes", "Therefore, w", "However, we ")], rel)
        self.assertEqual(types(r)["Definition"], 1); self.assertEqual(types(r)["Citation"], 2)

    @unittest.skipUnless(os.path.exists(f"{REAL}/alice.txt"), "real Gutenberg text not downloaded")
    def test_real_alice_in_wonderland_has_its_twelve_chapters_and_alice_is_the_top_entity(self):
        import re, text
        r = text.extract(f"{REAL}/alice.txt"); valid(r)
        truth = len(re.findall(r"^CHAPTER [IVX]+\.", open(f"{REAL}/alice.txt", encoding="utf8").read(), re.M))
        chapters = [n for n in r["nodes"] if n["node_type"] == "Section" and n["name"].upper().startswith("CHAPTER")]
        self.assertEqual(len(chapters), truth, (truth, [c["name"] for c in chapters][:14]))
        ent = sorted((n for n in r["nodes"] if n["node_type"] == "Entity"), key=lambda n: -n["properties"]["mentions"])
        self.assertEqual(ent[0]["name"], "Alice", [(e["name"], e["properties"]["mentions"]) for e in ent[:5]])
        self.assertGreater(ent[0]["properties"]["mentions"], 100)
        fre = r["nodes"][0]["properties"]["flesch_reading_ease"]; self.assertTrue(60 < fre < 100, fre)   # a children's book reads easy

    def test_code_complexity_calls_tests_and_dead_candidates(self):
        import codegraph
        d = tempfile.mkdtemp(); src = os.path.join(d, "m.py")
        open(src, "w").write("def helper(x):\n    return x + 1\n\ndef f(a, b):\n    if a and b:\n        return helper(a)\n    elif a:\n        return 2\n    for i in range(3):\n        pass\n    return 0\n\ndef never_called():\n    return 1\n\ndef test_f():\n    assert f(1, 2) == 2\n")
        r = codegraph.extract(d); valid(r)
        fn = {n["name"]: n["properties"] for n in r["nodes"] if n["node_type"] == "Function"}
        self.assertEqual(fn["f"]["cyclomatic_complexity"], 5, "1 + if + and + elif + for")
        self.assertEqual(fn["helper"]["cyclomatic_complexity"], 1)
        self.assertTrue(fn["never_called"].get("dead_candidate")); self.assertFalse(fn["helper"].get("dead_candidate")); self.assertFalse(fn["test_f"].get("dead_candidate"))
        name = {n["node_id"]: n["name"] for n in r["nodes"]}
        self.assertIn(("f", "helper"), [(name[e["from_node"]], name[e["to_node"]]) for e in r["edges"] if e["edge_type"] == "Calls"])
        self.assertIn(("test_f", "f"), [(name[e["from_node"]], name[e["to_node"]]) for e in r["edges"] if e["edge_type"] == "Tests"])

    def test_code_on_this_repos_own_extractors_finds_real_structure(self):
        import codegraph
        r = codegraph.extract(os.path.join(HERE, "..", "extractors")); valid(r)
        fn = {n["name"] for n in r["nodes"] if n["node_type"] == "Function"}
        self.assertTrue({"extract", "orfs", "syll", "readability"} <= fn)
        self.assertGreater(types(r)["Module"], 10)

    def test_math_equations_derivatives_and_theorem_dependencies(self):
        import mathdoc
        p = tempfile.mktemp(suffix=".math")
        open(p, "w").write("x**2 - 1 = 0\nsin(x)**2 + cos(x)**2\ndiff: x**3 wrt x\nDefinition 1: a prime is an integer greater than 1 with no divisors other than 1 and itself\nTheorem 2: there are infinitely many primes, by Definition 1\n")
        r = mathdoc.extract(p); valid(r)
        eq = {n["name"]: n["properties"] for n in r["nodes"] if n["node_type"] == "Equation"}
        self.assertEqual(sorted(eq["x**2 - 1 = 0"]["solutions"]), ["-1", "1"])
        self.assertEqual(eq["sin(x)**2 + cos(x)**2"]["simplified"], "1")
        self.assertIn("3*x**2", [v["simplified"] for v in eq.values()])
        name = {n["node_id"]: n["name"] for n in r["nodes"]}
        self.assertIn(("Theorem 2", "Definition 1"), [(name[e["from_node"]], name[e["to_node"]]) for e in r["edges"] if e["edge_type"] == "Requires"])
        self.assertGreater(etypes(r)["RelatesTo"], 0, "equations sharing the symbol x are related")


    def test_math_latex_subset_known_answers_and_unsupported_reported(self):
        import mathdoc
        p = tempfile.mktemp(suffix=".math")
        open(p, "w").write("$\\frac{x^{2}}{2} = 8$\n\\sqrt{x} = 3\n\\sin^2(x) + \\cos^2(x)\n\\sum_{i=1}^{n} i\nLemma 1: \\frac{a}{b} holds\n")
        r = mathdoc.extract(p); valid(r)
        eq = [n for n in r["nodes"] if n["node_type"] == "Equation"]
        sols = {n["name"]: n["properties"].get("solutions") for n in eq}
        self.assertTrue(any(v and sorted(v) == ["-4", "4"] for v in sols.values()), f"x^2/2=8 -> +-4: {sols}")
        self.assertTrue(any(v == ["9"] for v in sols.values()), f"sqrt(x)=3 -> 9: {sols}")
        un = [n for n in r["nodes"] if n["node_type"] == "Unparsed"]
        self.assertTrue(any("sum" in n["content"] and "latex" in n["properties"]["error"] for n in un), "\\sum is reported, not dropped or guessed")
        self.assertTrue(any(n["node_type"] == "Statement" and n["name"] == "Lemma 1" for n in r["nodes"]), "a labelled LaTeX statement is kept as a statement")

    def test_radar_graph_from_real_study_json(self):
        import radar_graph
        p = os.path.expanduser("~/ozone-data/real/radar/S1-R33_study.json")
        if not os.path.exists(p): self.skipTest("real radar study JSON not present (run studies/radar_raw.py on S1-R33 and save it there)")
        r = radar_graph.extract(p); valid(r); t = types(r); e = etypes(r)
        self.assertEqual(t["Recording"], 1); self.assertEqual(t["ChestTarget"], 1); self.assertEqual(t["Window"], 16); self.assertEqual(e["Precedes"], 15); self.assertEqual(e["Measures"], 16)
        self.assertEqual(t["NotComputed"], 4, "every limit the study lists is a node (nothing silently dropped)")
        self.assertEqual(e["CrossChecks"], 1)

    def test_rust_and_js_use_tree_sitter_exact_functions_complexity_and_tests(self):
        import codegraph
        d = tempfile.mkdtemp()
        open(os.path.join(d, "a.rs"), "w").write("fn helper(x: i32) -> i32 { x + 1 }\nfn f(a: bool, b: bool) -> i32 {\n    if a && b { return helper(1); }\n    match a { true => 1, false => 2 }\n}\n#[test]\nfn checks_f() { assert_eq!(f(true, true), 2); }\n")
        open(os.path.join(d, "b.js"), "w").write("function g(a, b) {\n  if (a || b) { return 1; }\n  for (const x of [1]) { }\n  return a ? 2 : 3;\n}\nfunction caller() { return g(1, 2); }\n")
        r = codegraph.extract(d); valid(r)
        fn = {n["name"]: n["properties"] for n in r["nodes"] if n["node_type"] == "Function"}
        self.assertEqual(fn["f"]["cyclomatic_complexity"], 5, "1 + if + && + 2 match arms")
        self.assertEqual(fn["g"]["cyclomatic_complexity"], 5, "1 + if + || + for + ternary")
        self.assertTrue(all(v.get("parser") == "tree-sitter" for v in fn.values()))
        name = {n["node_id"]: n["name"] for n in r["nodes"]}
        self.assertIn(("checks_f", "f"), [(name[e["from_node"]], name[e["to_node"]]) for e in r["edges"] if e["edge_type"] == "Tests"], "a Rust #[test] function is a test")
        self.assertIn(("caller", "g"), [(name[e["from_node"]], name[e["to_node"]]) for e in r["edges"] if e["edge_type"] == "Calls"])


    @unittest.skipUnless(SCRATCH and os.path.exists(f"{SCRATCH}/persp/scene.png.truth.json"), "Blender perspective render not available")
    def test_vanishing_points_match_the_blender_camera_geometry(self):
        import lines
        truth = json.load(open(f"{SCRATCH}/persp/scene.png.truth.json"))
        r = lines.extract(f"{SCRATCH}/persp/scene.png"); valid(r)
        vps = [(n["properties"]["x"], n["properties"]["y"]) for n in r["nodes"] if n["node_type"] == "VanishingPoint"]
        near = lambda t, tol: any(math.hypot(x - t[0], y - t[1]) <= tol for x, y in vps)
        self.assertTrue(near(truth["depth_lines_along_world_Y"], 15), (vps, truth))      # the floor lines meeting at the principal point (480, 270)
        self.assertTrue(near(truth["cube_edges_dir2"], 20), (vps, truth))                # the cube's second horizontal direction, just left of the image
        self.assertTrue(near(truth["cube_edges_dir1"], 300), "the far third point (2097 px right) within the noise expected that far out: " + str(vps))
        self.assertFalse(any(x > 2500 for x, y in vps), "lines parallel in the image are a parallel group, not a finite vanishing point")
        self.assertGreater(etypes(r)["SimilarTo"], 0)

    @unittest.skipUnless(SCRATCH and os.path.exists(f"{SCRATCH}/persp/scene.png.truth.json"), "Blender perspective render not available")
    def test_vanishing_points_carry_null_annotations_and_none_is_dropped(self):
        import lines
        r = lines.extract(f"{SCRATCH}/persp/scene.png"); valid(r)
        vps = [n for n in r["nodes"] if n["node_type"] == "VanishingPoint"]
        self.assertEqual(len(vps), 3, "the three true points are all still reported (nothing dropped by the null test)")
        for n in vps:
            self.assertIsInstance(n["properties"]["beats_orientation_null"], bool)
            self.assertIsInstance(n["properties"]["beats_shuffle_null"], bool)
        self.assertIn("vp_null_max_orientation", r["analysis"]); self.assertIn("vp_null_max_shuffle", r["analysis"])
        # RECORDED NEGATIVE FINDING (real portraits, 2026-11-19): neither null separates true perspective from none — the scene's real points (28/10/8 supporters) mostly do NOT beat the
        # shuffle null (60) while the real Vermeer, which has no linear perspective, has a 29-supporter point that beats both. Support counting + a null is not a perspective test.

    def test_hue_zones_three_colour_blocks(self):
        import hue, cv2, numpy as np
        a = np.zeros((96, 96, 3), np.uint8); a[:, :32] = (0, 0, 255); a[:, 32:64] = (0, 255, 0); a[:, 64:] = (255, 0, 0)      # BGR: red | green | blue
        p = tempfile.mktemp(suffix=".png"); cv2.imwrite(p, a)
        r = hue.extract(p); valid(r)
        z = sorted(n["properties"]["hue_class"] for n in r["nodes"] if n["node_type"] == "HueZone")
        self.assertEqual(z, ["blue", "green", "red"]); self.assertEqual(etypes(r)["AdjacentTo"], 2)
        self.assertEqual(len(r["analysis"]["tile_classes"]), 32 * 32)

    @unittest.skipUnless(SCRATCH and os.path.exists(f"{SCRATCH}/art/left_warm.png"), "Blender warm/cool render not available")
    def test_hue_zones_of_the_warm_light_cool_shadow_render(self):
        import hue
        r = hue.extract(f"{SCRATCH}/art/left_warm.png"); valid(r)
        classes = {n["properties"]["hue_class"] for n in r["nodes"] if n["node_type"] == "HueZone" and n["properties"]["scale"] == "major"}
        # the cool blue ambient shadow is a major hue zone; the weakly tinted warm light on grey surfaces is below the saturation floor (0.15) and reads as NEUTRAL (an earlier
        # expectation of an orange zone was wrong — found by reading the real render's zones)
        self.assertTrue({"blue", "neutral"} <= classes, classes)

    # ---- real datasets assembled by the real-data fork (~/ozone-data/real, manifest.tsv): independent ground truth ----
    RD = os.path.expanduser("~/ozone-data/real")

    @unittest.skipUnless(os.path.exists(f"{RD}/bio/phix174_NC_001422.gb"), "real GenBank phiX174 not available")
    def test_real_genbank_annotation_every_simple_cds_found_and_b_wraps_the_origin(self):
        import re, dna
        gb = open(f"{self.RD}/bio/phix174_NC_001422.gb").read()
        cds = [tuple(map(int, m.groups())) for m in re.finditer(r"^\s+CDS\s+(\d+)\.\.(\d+)\s*$", gb, re.M)]
        r = dna.extract(f"{self.RD}/bio/phix174_NC_001422.fasta"); valid(r)
        orfs = {(n["properties"]["start"], n["properties"]["end"]) for n in r["nodes"] if n["node_type"] == "ORF" and n["properties"]["strand"] == "+"}
        self.assertEqual([c for c in cds if c not in orfs], [], "every simple annotated CDS is found at its exact coordinates")
        self.assertIn((5075, 51), orfs, "gene B crosses the origin of the circular genome: join(5075..5386,1..51)")
        wraps = [n for n in r["nodes"] if n["node_type"] == "ORF" and n["properties"]["wraps"]]
        self.assertTrue(any(w["properties"]["end"] == 136 for w in wraps), "gene A wraps too (reported from its first in-frame ATG, 27 bp upstream of the annotated start)")

    @unittest.skipUnless(os.path.exists(f"{RD}/bio/hba_human_P69905.fasta"), "real hemoglobin not available")
    def test_real_hemoglobin_alpha_tryptic_peptides(self):
        import protein
        r = protein.extract(f"{self.RD}/bio/hba_human_P69905.fasta"); valid(r)
        self.assertEqual([n["content"] for n in r["nodes"] if n["node_type"] == "Peptide"][:6], ["MVLSPADK", "TNVK", "AAWGK", "VGAHAGEYGAEALER", "MFLSFPTTK", "TYFPHFDLSHGSAQVK"])

    @unittest.skipUnless(os.path.exists(f"{RD}/chem/caffeine_cid2519.xyz"), "real caffeine not available")
    def test_real_caffeine_formula_bonds_and_rings(self):
        import chem
        r = chem.extract(f"{self.RD}/chem/caffeine_cid2519.xyz"); valid(r)
        el = Counter(n["properties"]["element"] for n in r["nodes"] if n["node_type"] == "Atom")
        self.assertEqual(dict(el), {"C": 8, "H": 10, "N": 4, "O": 2}); self.assertEqual(etypes(r)["BondedTo"], 25)
        self.assertEqual(sorted(n["properties"]["size"] for n in r["nodes"] if n["node_type"] == "Ring"), [5, 6], "the fused purine rings")

    @unittest.skipUnless(os.path.exists(f"{RD}/robot/r2d2_07-physics.urdf"), "real R2-D2 URDF not available")
    def test_real_r2d2_urdf_counts_match_the_raw_xml(self):
        import kin, xml.etree.ElementTree as ET
        root = ET.parse(f"{self.RD}/robot/r2d2_07-physics.urdf").getroot(); r = kin.extract(f"{self.RD}/robot/r2d2_07-physics.urdf"); valid(r)
        self.assertEqual((types(r)["Link"], types(r)["Joint"]), (len(root.findall("link")), len(root.findall("joint"))))

    @unittest.skipUnless(os.path.exists(f"{RD}/network/karate.gml"), "real karate club not available")
    def test_real_zachary_karate_club_is_34_nodes_and_78_links(self):
        import net
        r = net.extract(f"{self.RD}/network/karate.gml"); valid(r)
        self.assertEqual((types(r)["Node"], etypes(r)["ConnectedTo"], types(r)["Component"]), (34, 78, 1))

    @unittest.skipUnless(os.path.exists(f"{RD}/geo/ne_110m_countries.geojson"), "real Natural Earth countries not available")
    def test_real_natural_earth_germany_borders_its_nine_neighbours(self):
        import geo
        r = geo.extract(f"{self.RD}/geo/ne_110m_countries.geojson"); valid(r)
        name = {n["node_id"]: (n["properties"].get("p_NAME") or n["properties"].get("p_name") or n["name"]) for n in r["nodes"]}
        nb = {name[e["to_node"]] if name[e["from_node"]] == "Germany" else name[e["from_node"]] for e in r["edges"] if e["edge_type"] == "Borders" and "Germany" in (name[e["from_node"]], name[e["to_node"]])}
        self.assertEqual(nb, {"Austria", "Belgium", "Czechia", "Denmark", "France", "Luxembourg", "Netherlands", "Poland", "Switzerland"})


BIO = os.path.expanduser("~/ozone-data/real/bio")

class BiologyGraphs(unittest.TestCase):
    def test_phylogeny_graph_tiny_tree_known_answer(self):
        import phylo_graph
        p = tempfile.mktemp(suffix=".nwk"); open(p, "w").write("((Homo_a,Homo_b)H,(Pan_a,(Pan_b,Gorilla_c)X)Y)R;")
        r = phylo_graph.extract(p); os.unlink(p); valid(r)
        types = Counter(n["node_type"] for n in r["nodes"])
        # 2026-11-30: single-tip genera are KEPT as Genus nodes (flagged singleton) since the native ReadNewick — the legacy dropped them
        self.assertEqual((types["Tip"], types["Genus"], types["Tree"]), (5, 3, 1))
        gen = {n["name"]: n["properties"]["monophyletic"] for n in r["nodes"] if n["node_type"] == "Genus" and not n["properties"]["singleton"]}
        self.assertEqual(gen, {"Homo": True, "Pan": False})          # Pan_a and Pan_b are separated by Gorilla_c under their MRCA
        self.assertEqual([n["name"] for n in r["nodes"] if n["node_type"] == "Genus" and n["properties"]["singleton"]], ["Gorilla"])
        self.assertEqual(etypes(r)["RelatesTo"], 3)

    @unittest.skipUnless(os.path.exists(f"{BIO}/otl_primates.nwk"), "real OTL Primates tree not downloaded")
    def test_phylogeny_graph_real_tree_equals_the_study(self):
        import phylo_graph; from studies import phylo
        r = phylo_graph.extract(f"{BIO}/otl_primates.nwk"); valid(r); st = phylo.study(f"{BIO}/otl_primates.nwk")
        types = Counter(n["node_type"] for n in r["nodes"])
        self.assertEqual(types["Tip"], st["tips"]); self.assertEqual(types["Clade"] + types["Tree"], st["internal_nodes"])
        gm = [n["properties"]["monophyletic"] for n in r["nodes"] if n["node_type"] == "Genus" and not n["properties"]["singleton"]]   # the study counts multi-tip genera
        self.assertEqual((sum(gm), len(gm) - sum(gm)), (st["genus_monophyly"]["monophyletic"], st["genus_monophyly"]["not_monophyletic"]))

    @unittest.skipUnless(os.path.exists(f"{BIO}/geo_GSE1297_series_matrix.txt"), "real GEO series not downloaded")
    def test_expression_graph_real_series(self):
        import expr_graph
        r = expr_graph.extract(f"{BIO}/geo_GSE1297_series_matrix.txt"); valid(r)
        types = Counter(n["node_type"] for n in r["nodes"]); et = etypes(r)
        self.assertEqual((types["Sample"], types["Group"], types["PrincipalComponent"]), (31, 4, 5))
        self.assertEqual(et["PartOf"], 31)                                              # every sample belongs to exactly one group
        self.assertEqual(sum(1 for n in r["nodes"] if n["node_type"] == "Sample" and n["properties"]["outlier"]), 4)
        self.assertGreater(et["CorrelatesWith"], 0)

    @unittest.skipUnless(os.path.exists(f"{BIO}/alon_yeastinter_st.txt"), "real yeast network not downloaded")
    def test_regulatory_graph_real_yeast_has_the_published_ffl_count(self):
        import grn_graph
        r = grn_graph.extract(f"{BIO}/alon_yeastinter_st.txt"); valid(r)
        motifs = [n for n in r["nodes"] if n["node_type"] == "Motif"]
        self.assertEqual(len(motifs), 70)                                                # Milo et al. 2002 Table 1: FFL N_real = 70
        self.assertEqual(etypes(r)["Regulates"], 1079); self.assertEqual(etypes(r)["PartOf"], 70 * 3)
        # 2026-11-30: the fixed top-5 `hub` LABEL was removed 2026-11-26 (a fixed count standing in for a judgement); the MEASURED out-degree is the fact
        genes = [n for n in r["nodes"] if n["node_type"] == "Gene"]
        self.assertTrue(all("hub" not in n["properties"] for n in genes) and all(isinstance(n["properties"]["out_degree"], int) for n in genes))

if __name__ == "__main__":
    unittest.main()
