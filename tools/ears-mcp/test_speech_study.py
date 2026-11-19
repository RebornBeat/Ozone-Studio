import os, sys, unittest
import numpy as np
sys.path.insert(0, os.path.dirname(__file__))
import speech_study as S

def vowel(f0, forms, bws, seconds=1.0, sr=S.SR, noise=0.0, period_jitter=0.0, seed=1):
    """glottal-ish pulse train through cascaded 2-pole resonators (a textbook source-filter vowel)"""
    rg = np.random.default_rng(seed); n = int(seconds * sr); src = np.zeros(n); t = 0.0
    while t < n:
        src[int(t)] = 1.0; t += sr / f0 * (1 + period_jitter * rg.standard_normal())
    src = np.convolve(src, np.exp(-np.arange(40) / 8.0) * np.sin(np.arange(40) / 3.0), "same")
    y = src + noise * rg.standard_normal(n)
    for f, bw in zip(forms, bws):
        r = np.exp(-np.pi * bw / sr); th = 2 * np.pi * f / sr; a1, a2 = -2 * r * np.cos(th), r * r
        out = np.zeros(n)
        for i in range(n): out[i] = y[i] - a1 * (out[i - 1] if i >= 1 else 0) - a2 * (out[i - 2] if i >= 2 else 0)
        y = out
    return y / (np.abs(y).max() + 1e-12) * 0.5

class Known(unittest.TestCase):
    def test_f0_and_formants_of_a_synthetic_vowel(self):
        x = vowel(120.0, [700, 1220, 2600], [80, 90, 120])
        r = S.study_samples(x)
        self.assertLess(abs(r["f0"]["median_hz"] - 120.0), 2.0)
        for name, truth in (("F1", 700), ("F2", 1220), ("F3", 2600)):
            self.assertLess(abs(r["formants_hz"][name]["median"] - truth) / truth, 0.10, (name, r["formants_hz"]))
        self.assertGreater(r["f0"]["voiced_fraction"], 0.9)

    def test_a_shorter_vocal_tract_raises_every_formant_by_the_same_factor(self):
        a = S.study_samples(vowel(120.0, [700, 1220, 2600], [80, 90, 120]))["formants_hz"]
        b = S.study_samples(vowel(120.0, [840, 1464, 3120], [80, 90, 120]))["formants_hz"]       # x1.2: a 17% shorter tract
        for k in ("F1", "F2", "F3"): self.assertGreater(b[k]["median"] / a[k]["median"], 1.1, (k, a, b))

    def test_pitch_irregularity_shows_in_the_frame_to_frame_change(self):
        steady = S.study_samples(vowel(120.0, [700, 1220, 2600], [80, 90, 120]))["f0"]["frame_to_frame_relative_change_median"]
        rough = S.study_samples(vowel(120.0, [700, 1220, 2600], [80, 90, 120], period_jitter=0.04))["f0"]["frame_to_frame_relative_change_median"]
        self.assertGreater(rough, steady)

    def test_pauses_are_counted_and_noise_is_unvoiced(self):
        v = vowel(130.0, [700, 1220, 2600], [80, 90, 120], seconds=0.5); gap = np.zeros(int(0.4 * S.SR))
        x = np.concatenate([v, gap, v, gap, v])
        r = S.study_samples(x)
        self.assertEqual(r["pauses"]["count"], 2); self.assertTrue(0.25 < r["pauses"]["share_of_time"] < 0.45, r["pauses"])
        n = S.study_samples(0.3 * np.random.default_rng(2).standard_normal(S.SR))
        self.assertLess(n["f0"]["voiced_fraction"], 0.2)

    def test_a_steady_synthetic_vowel_has_no_octave_jumps_and_a_jumping_pitch_is_reported(self):
        steady = S.study_samples(vowel(120.0, [700, 1220, 2600], [80, 90, 120]))["f0"]["octave_jump_share_of_voiced_steps"]
        self.assertLess(steady, 0.02)
        a = vowel(120.0, [700, 1220, 2600], [80, 90, 120], seconds=0.5); b = vowel(240.0, [700, 1220, 2600], [80, 90, 120], seconds=0.5)
        jumpy = S.study_samples(np.concatenate([a, b, a, b, a, b]))["f0"]["octave_jump_share_of_voiced_steps"]
        self.assertGreater(jumpy, steady)

    def test_silence_is_handled(self):
        r = S.study_samples(np.zeros(S.SR)); self.assertEqual(r["f0"]["voiced_fraction"], 0.0)

if __name__ == "__main__":
    unittest.main()
