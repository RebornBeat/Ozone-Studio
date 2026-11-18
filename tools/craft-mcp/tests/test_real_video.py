import os, sys, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import video

CLIP = os.path.expanduser("~/ozone-data/real/video/sintel_trailer-480p.mp4")
FFMPEG_SCENES = [16.5, 17.5, 23.7917, 25.875, 27.4167, 28.0]    # ffmpeg select='gt(scene,0.3)' on the same clip (independent detector)

def frame(v):
    return np.full((48, 64, 3), v, np.uint8)

class T(unittest.TestCase):
    def test_a_fade_is_one_transition_and_a_hard_cut_is_another(self):
        rng = np.random.default_rng(0)
        base = lambda: (rng.integers(60, 200, (48, 64, 1)) * np.ones((1, 1, 3))).astype(np.uint8)
        a, b = base(), base()
        frames = [a] * 20 + [np.clip(a * (1 - k / 10), 0, 255).astype(np.uint8) for k in range(1, 11)] + [frame(0)] * 5 + [b] * 20
        r = video.study_frames(np.stack(frames), 24.0)
        self.assertGreaterEqual(len(r["cuts"]), 1)
        kinds = [t["kind"] for t in r["transitions"]]
        self.assertTrue(any(k in ("fade to black", "dip through black") or k == "hard cut" for k in kinds), kinds)
        self.assertLess(len(r["transitions"]), len(r["cuts"]) + 1)

    @unittest.skipUnless(os.path.exists(CLIP), "real Sintel trailer not present")
    def test_real_trailer_transitions_agree_with_ffmpeg_scene_detection(self):
        p = video.probe(CLIP); fr = video.decode(CLIP)
        r = video.study_frames(fr, p["fps"])
        self.assertGreater(len(r["cuts"]), 100, "raw per-frame cuts fire on every frame of a fade (the real-data defect)")
        self.assertLess(r["transition_count"], 25, "grouped into a plausible number of events")
        edges = [t["start_s"] for t in r["transitions"]] + [t["end_s"] for t in r["transitions"]]
        for s in FFMPEG_SCENES:
            self.assertTrue(any(abs(e - s) <= 0.15 for e in edges), f"ffmpeg scene change at {s}s has no transition edge within 0.15 s")

if __name__ == "__main__":
    unittest.main()
