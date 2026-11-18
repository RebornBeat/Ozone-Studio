import os, sys, unittest
import numpy as np
sys.path.insert(0, os.path.dirname(__file__))
import music_study as M

def note(f, dur, sr=M.SR):
    t = np.arange(int(dur * sr)) / sr
    return 0.4 * np.sin(2 * np.pi * f * t) * np.exp(-3 * t)

class T(unittest.TestCase):
    def test_a_major_arpeggio_at_100_bpm(self):
        # A4 C#5 E5 A5, one note per beat at 100 BPM (0.6 s), repeated 6 times
        f = [440.0, 554.37, 659.25, 880.0]
        beat = 0.6
        x = np.concatenate([np.pad(note(fr, beat), (0, 0)) for _ in range(6) for fr in f])
        r = M.study_samples(x)
        self.assertEqual(r["key"]["key"], "A major", r["key"])
        cands = [r["tempo"]["bpm"]] + r["tempo"]["alternatives_double_or_half"]
        self.assertTrue(any(abs(c - 100) < 3 for c in cands), r["tempo"])
        self.assertEqual(r["dynamics"]["clipped_share"], 0.0)

    def test_tempo_candidates_include_the_truth_across_speeds(self):
        f = [440.0, 554.37, 659.25, 880.0]
        for bpm in (80, 100, 120, 140):
            beat = 60 / bpm
            x = np.concatenate([note(fr, beat) for _ in range(8) for fr in f])
            r = M.study_samples(x)
            cands = [r["tempo"]["bpm"]] + r["tempo"]["alternatives_double_or_half"]
            self.assertTrue(any(abs(c - bpm) < 0.03 * bpm for c in cands), (bpm, r["tempo"]))

    def test_clipping_is_counted(self):
        t = np.arange(M.SR * 2) / M.SR
        x = np.clip(3.0 * np.sin(2 * np.pi * 220 * t), -1.0, 1.0)
        r = M.study_samples(x)
        self.assertGreater(r["dynamics"]["clipped_share"], 0.2)
        self.assertGreaterEqual(r["dynamics"]["peak_dbfs"], -0.1)

    def test_stereo_width_and_balance(self):
        t = np.arange(M.SR * 2) / M.SR
        low = 0.3 * np.sin(2 * np.pi * 100 * t); high = 0.3 * np.sin(2 * np.pi * 6000 * t)
        r = M.study_samples(low + high * 0.0, None)
        self.assertGreater(r["spectrum"]["low_share"], 0.9)
        r2 = M.study_samples(high, None)
        self.assertGreater(r2["spectrum"]["high_share"], 0.9)
        wide = M.study_samples(0.3 * np.sin(2 * np.pi * 300 * t), 0.3 * np.sin(2 * np.pi * 410 * t), True)
        mono = M.study_samples(0.3 * np.sin(2 * np.pi * 300 * t), 0.3 * np.sin(2 * np.pi * 300 * t), True)
        self.assertGreater(wide["stereo"]["side_to_mid_db"], mono["stereo"]["side_to_mid_db"] + 20)

if __name__ == "__main__":
    unittest.main()
