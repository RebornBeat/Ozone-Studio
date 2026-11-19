#!/usr/bin/env python3
"""Dispatcher: craft_study.py <modality> <path> -> JSON on the last stdout line. Modalities register in STUDIES."""
import importlib, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
STUDIES = {"video": "studies.video", "geospatial": "studies.geo", "dna": "studies.dna", "kinematics": "studies.kin", "control": "studies.ctrl", "control_io": "studies.ctrl_io", "network": "studies.net", "thermal": "studies.thermal", "radar": "studies.radar", "radar_raw": "studies.radar_raw", "phylo": "studies.phylo", "expr": "studies.expr", "grn": "studies.grn", "sonar": "studies.sonar", "imu": "studies.imu", "eeg": "studies.eeg", "eeg_spectral": "studies.eeg_spectral", "haptic": "studies.haptic", "chemistry": "studies.chem", "proteomics": "studies.prot", "depth": "studies.depth", "hyperspectral": "studies.hyper", "electromagnetic": "studies.antenna", "tolerance": "studies.stackup"}
if __name__ == "__main__":
    mod = importlib.import_module(STUDIES[sys.argv[1]])
    print(json.dumps(mod.study(sys.argv[2])))
