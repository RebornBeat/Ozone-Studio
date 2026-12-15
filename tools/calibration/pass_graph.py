#!/usr/bin/env python3
"""The graph-native chain for every modality on a held sample: analyse the file, create the graph from that analysis, and compare what
the analysis found with what the graph holds. usage (repo root): python3 -I tools/calibration/pass_graph.py [modality ...]"""
import collections, glob, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
F = R + "/formats"
def first(*pats):
    for p in pats:
        hit = sorted(glob.glob(p, recursive=True))
        if hit: return hit[0]
    return None
def txt(p): return open(p, errors="replace").read()
flags = lambda *on: {k: True for k in on}
S = {
 "3D": lambda: ("3D", {"type": "AnalyzeMesh", "data": {"FromFile": {"file_path": f"{R}/mesh/Duck.glb", "object_name": None}}, "compute_normals": True, "compute_uv": True, "compute_topology": True}),
 "audio": lambda: ("audio", {"type": "Analyze", "audio_data": {"FilePath": f"{R}/audio/sintel_trailer_audio.wav"}, "detect_events": True, "detect_music": True}),
 "biology": lambda: ("biology", {"type": "Analyze", "data": {"PathwayFile": {"file_path": f"{F}/BIOMD0000000010.xml", "format": "SBML", "organism": "", "project_id": 1}}, "extract_pathways": True, "extract_cell_types": False, "extract_tissue": False, "extract_organism": False, "extract_ecology": False, "network_analysis": False}),
 "CAD": lambda: ("CAD", {"type": "AnalyzeFile", "data": {"STEP": {"file_path": first(R + "/cad/*.st*p")}}, "extract_features": True, "extract_assembly": True, "extract_tolerances": True, "judge": False}),
 "chemistry": lambda: ("chemistry", {"type": "AnalyzeMolecule", "molecule": {"MolFile": txt(f"{R}/chem/caffeine_cid2519.sdf")}, "compute_properties": True, "find_functional_groups": True}),
 "code": lambda: ("code", {"type": "Analyze", "code": txt("tools/calibration/sweep_lib.py"), "language": "python", "file_path": os.path.abspath("tools/calibration/sweep_lib.py")}),
 "depth": lambda: ("depth", {"type": "Analyze", "data": {"PCDFile": {"file_path": f"{F}/bunny.pcd", "binary": False, "has_normals": False, "has_rgb": False}}, "extract_surfaces": False, "extract_objects": False, "extract_normals": False, "compute_topology": False, "compute_occlusion": False}),
 "dna": lambda: ("dna", {"type": "AnalyzeSequence", "sequence": {"GenBank": txt(f"{R}/bio/phix174_NC_001422.gb")}, "sequence_type": "DNA", "compute_statistics": True, "find_orfs": True, "find_motifs": False}),
 "eeg": lambda: ("eeg", {"type": "Analyze", "eeg_data": {"FilePath": f"{R}/bci/eegmmidb_S001R04.edf"}}),
 "electromagnetic": lambda: ("electromagnetic", {"type": "Analyze", "data": {"IQFile": {"file_path": first(F + "/**/*.wav", "/tmp/ozone-sweep/*.wav"), "format": "WAV_IQ", "sample_rate_hz": 48000.0, "center_freq_hz": 1e8, "gain_db": 0.0, "threshold_db": 20.0}}, "detect_signals": True, "classify_modulations": False, "locate_emitters": False, "model_propagation": False}),
 "geospatial": lambda: ("geospatial", {"type": "Analyze", "data": {"GeoJSON": {"file_path": f"{R}/geo/ne_110m_countries.geojson"}}, "extract_features": True, "build_topology": True, "compute_terrain": False, "extract_routes": False}),
 "haptic": lambda: (ft(), ("haptic", {"type": "Analyze", "data": {"ForceTorqueFile": {"file_path": "/tmp/ozone-sweep/pass_ft.csv", "format": "CSV", "sensor_model": "", "sample_rate_hz": 47.6, "gravity_compensation": False}}, "extract_contact_events": False, "extract_texture": False, "extract_force_profiles": True, "extract_vibration": False, "classify_material": False}))[1],
 "hyperspectral": lambda: ("hyperspectral", {"type": "ReadMatCube", "path": f"{R}/hyper/Indian_pines_corrected.mat", "ground_truth_path": f"{R}/hyper/Indian_pines_gt.mat"}),
 "image": lambda: ("image", {"type": "Analyze", "image_data": {"FilePath": f"{R}/image/vermeer_pearl_earring.jpg"}}),
 "IMU": lambda: ("IMU", {"type": "Analyze", "data": {"CSVFile": {"file_path": f"{R}/imu/uci_walking.csv", "has_magnetometer": False, "has_barometer": False, "timestamp_col": 0, "accel_cols": [1, 2, 3], "gyro_cols": [4, 5, 6], "mag_cols": None, "accel_unit": "MetersPerSecondSquared", "gyro_unit": "RadiansPerSecond"}}, "run_fusion": True, "classify_motion": False, "detect_events": True, "estimate_trajectory": False, "compute_vibration": True}),
 "kinematics": lambda: ("kinematics", {"type": "AnalyzeChain", "data": {"URDF": {"file_path": first(R + "/robot/*.urdf")}}, "compute_workspace": False, "detect_singularities": False}),
 "network": lambda: ("network", {"type": "AnalyzeCapture", "pcap_path": f"{F}/dns_udp.pcap", "flow_timeout_sec": 60, "layer_depth": 7}),
 "proteomics": lambda: ("proteomics", {"type": "Analyze", "data": {"FASTA": {"file_path": f"{R}/bio/hba_human_P69905.fasta", "organism": None}}, "extract_structure": False, "extract_interactions": False, "extract_modifications": False, "extract_expression": False, "extract_function": False}),
 "radar": lambda: ("radar", {"type": "Analyze", "data": {"RawIQFile": {"file_path": first(R + "/radar/raw/set1/S1-R32*_Raw_0.bin"), "sample_rate_hz": 2.6e6, "carrier_freq_hz": 62.3e9, "channels": 4, "frame": {"samples_per_chirp": 80, "chirps_per_frame": 4, "frame_period_s": 0.01, "chirp_slope_hz_per_s": 97.44063e12}}}, "extract_targets": False, "extract_weather": False, "extract_velocity": False, "extract_sar": False, "extract_polarimetry": False}),
 "sonar": lambda: ("sonar", {"type": "Analyze", "data": {"SingleBeamFile": {"file_path": first(R + "/sonar/*cod*.raw", R + "/sonar/z82*.raw"), "format": "RAW", "frequency_hz": 200000.0}}, "extract_targets": False, "extract_bathymetry": False, "extract_biology": False, "extract_sub_bottom": False, "extract_signatures": False}),
 "sound": lambda: ("sound", {"type": "Analyze", "data": {"AudioFile": {"file_path": first(R + "/animal/**/*.ogg"), "channel": "Mix"}}, "detect_vocalizations": False, "identify_species": False, "decompose_units": False, "reconstruct_scene": False, "extract_signatures": False}),
 "thermal": lambda: ("thermal", {"type": "Analyze", "data": {"FLIRRadiometric": {"file_path": f"{R}/thermal/camera/flir_example.jpg", "extract_embedded_metadata": True}}, "detect_hotspots": True, "detect_coldspots": True, "compute_gradients": False, "classify_materials": False, "detect_anomalies": False}),
}
def ft():
    open("/tmp/ozone-sweep/pass_ft.csv", "w").write("fx,fy,fz,tx,ty,tz\n" + "".join(f"{i%3},1,{-5-i%4},0,0,1\n" for i in range(60)))
ANALYSIS = ("analysis", "result")
for m in sys.argv[1:] or sorted(S):
    try:
        crate, act = S[m]()
    except Exception as e:
        print(f"== {m}: sample missing ({e})"); continue
    r = run(crate, act)
    a = next((r[k] for k in ANALYSIS if isinstance(r.get(k), dict)), None)
    if not r.get("success") or a is None:
        print(f"== {m}: ANALYSE failed: {str(r.get('error'))[:200]}" if not r.get("success") else f"== {m}: analyse gave no analysis object (keys {[k for k,v in r.items() if v]})"); continue
    found = {k: len(v) for k, v in a.items() if isinstance(v, list) and v}
    key = "analysis_result" if m in ("code", "text") else "analysis"
    create = {"type": "CreateGraph", key: a, "project_id": 0, "graph_name": "pass", "judge": False, "spatial": None, "link_to_existing": False if m == "code" else None}
    g = run(crate, create)
    graph = next((g[k] for k in ("graph", "result") if isinstance(g.get(k), dict) and "nodes" in g[k]), None)
    if not g.get("success") or graph is None:
        print(f"== {m}: GRAPH failed: {str(g.get('error'))[:200]} | analysis lists {found}"); continue
    nodes = collections.Counter(str(n.get("node_type")) for n in graph["nodes"])
    print(f"== {m}: nodes {len(graph['nodes'])} edges {len(graph.get('edges', []))} | analysis lists {found} | node types {dict(nodes.most_common(7))}")
