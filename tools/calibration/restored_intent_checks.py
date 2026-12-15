#!/usr/bin/env python3
"""The tests removed with the early modality pipelines asked only "does it answer". Restored here against real files and against
everything each one ASKED FOR (operator 2026-12-13: stubs and removed tests record intended capability). Each requested part is
reported delivered or not, with the pipeline's own reason. usage (repo root): python3 -I tools/calibration/restored_intent_checks.py"""
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.dirname(_os.path.abspath(__file__)))
import isolate  # noqa: F401  (never write into the live data folder)
import json, os, subprocess

R = os.path.expanduser("~/ozone-data/real")
def run(crate, action):
    env = {**os.environ, "OZONE_ZSEI_DATA_DIR": "/tmp/ozone-intent-none"}
    env.pop("OZONE_HOST_URL", None)
    p = subprocess.run([f"target/pipelines/release/{crate}", "--input", json.dumps({"action": action})], capture_output=True, text=True, timeout=600, env=env)
    out = p.stdout
    start = out.find("{")
    while start >= 0:  # replies may be pretty-printed over many lines, with log lines before them
        try:
            v, _ = json.JSONDecoder().raw_decode(out[start:])
            if "success" in v: return v
        except ValueError:
            pass
        start = out.find("{", start + 1)
    return {"success": False, "error": "no JSON reply: " + p.stderr[-200:]}

def show(title, reply, asked):
    print(f"== {title}: success={reply.get('success')} {('error: ' + str(reply.get('error'))[:200]) if reply.get('error') else ''}")
    flat = {}
    def walk(v):
        if isinstance(v, dict):
            for k, x in v.items():
                if k == "absent": continue  # the reason a part is missing is not the part
                if x not in (None, [], {}, ""): flat.setdefault(k, x)
                walk(x)
        elif isinstance(v, list):
            for x in v: walk(x)
    walk(reply)
    for name, keys in asked:
        got = [k for k in keys if k in flat]
        x = flat[got[0]] if got else None
        size = len(x) if isinstance(x, (list, str, dict)) else x
        print(f"   {name:22} {'delivered (' + got[0] + ': ' + str(size) + ')' if got else 'NOT delivered'}")
    for n in (flat.get("processing_notes") or flat.get("notes") or [])[:5]: print("   note:", str(n)[:170])

speech = f"{R}/speech/wc_angelo_fabroni_spoken_en.ogg"
show("audio Analyze (transcribe, diarize, events)", run("audio", {"type": "Analyze", "audio_data": {"FilePath": speech}, "depth": "Standard", "transcribe": True, "diarize": True, "detect_music": False, "detect_events": True}),
     [("duration", ["duration_sec", "duration_seconds"]), ("transcript", ["transcription", "transcript", "text"]), ("speakers", ["speakers", "speaker_segments", "diarization"]), ("events", ["events"])])
show("audio Transcribe (word times, speakers)", run("audio", {"type": "Transcribe", "audio_data": {"FilePath": speech}, "language": "en", "word_timestamps": True, "speaker_labels": True}),
     [("transcript", ["transcription", "transcript", "text"]), ("word timestamps", ["words"]), ("speaker labels", ["speakers", "speaker"])])
show("chemistry AnalyzeReaction", run("chemistry", {"type": "AnalyzeReaction", "reaction": {"reactants": [{"SMILES": "CCBr"}], "products": [{"SMILES": "CCO"}], "reagents": [{"SMILES": "[OH-]"}], "conditions": {"temperature": 25.0, "solvent": "water"}}, "balance": True, "predict_mechanism": True, "compute_thermodynamics": True}),
     [("balanced equation", ["balanced_equation", "balanced"]), ("atom balance", ["atom_balance", "is_balanced", "imbalance"]), ("mechanism", ["mechanism"]), ("thermodynamics", ["thermodynamics", "delta_h_kj_mol"])])
show("video Analyze (scenes, objects, audio, keyframes)", run("video", {"type": "Analyze", "video_data": {"FilePath": f"{R}/video/sintel_trailer-480p.mp4"}, "depth": "Standard", "sample_rate_fps": 1.0, "detect_scenes": True, "detect_objects": True, "analyze_audio": True, "extract_keyframes": True}),
     [("duration", ["duration_sec", "duration_seconds"]), ("scenes", ["scenes", "shots"]), ("objects", ["objects"]), ("audio analysis", ["audio", "audio_analysis", "audio_track"]), ("keyframes", ["keyframes"])])
show("3D AnalyzeScene (the stub's ten parts)", run("3D", {"type": "AnalyzeScene", "data": {"GLB": {"file_path": f"{R}/mesh/Duck.glb"}}, "extract_hierarchy": True, "extract_physics": True, "extract_animation": True, "extract_materials": True}),
     [(n, [n]) for n in ["objects", "meshes", "rigs", "animations", "simulations", "materials", "lights", "cameras", "constraints", "duration_seconds"]])
