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


class Review(unittest.TestCase):
    def test_lufs_matches_ffmpeg_ebur128_on_varying_programme(self):
        import wave, tempfile, os
        fs = 48000; t = np.arange(fs * 5) / fs
        env = np.where(t < 2.5, 0.25, 0.04)                                              # loud half, quiet half
        l = env * np.sin(2 * np.pi * 220 * t) + 0.5 * env * np.sin(2 * np.pi * 3300 * t); r = 0.7 * env * np.sin(2 * np.pi * 440 * t)
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "x.wav")
            with wave.open(p, "wb") as w:
                w.setnchannels(2); w.setsampwidth(2); w.setframerate(fs)
                w.writeframes((np.stack([l, r], 1) * 32767).astype("<i2").tobytes())
            ref = M.lufs_ffmpeg(p)["integrated_lufs"]
        mine = M.lufs([l, r])["integrated_lufs"]
        self.assertAlmostEqual(mine, ref, delta=0.3)
    def test_lufs_ebu_calibration(self):
        fs = 48000; t = np.arange(fs * 4) / fs
        a = 10 ** (-23 / 20) * np.sin(2 * np.pi * 1000 * t)
        self.assertAlmostEqual(M.lufs([a, a])["integrated_lufs"], -23.0, delta=0.1)            # EBU Tech 3341: stereo 1 kHz at -23 dBFS reads -23.0 LUFS
        self.assertAlmostEqual(M.lufs([a])["integrated_lufs"], -26.0, delta=0.1)                # one channel: -3 LU
        padded = np.concatenate([a, np.zeros(fs * 4)])                                         # silence is gated out, but blocks straddling the tone/silence boundary still count (ffmpeg ebur128 also reads -23.2)
        self.assertAlmostEqual(M.lufs([padded, padded])["integrated_lufs"], -23.2, delta=0.1)
    def test_chord_sequence(self):
        def triad(root_midi, dur, q):
            iv = (0, 4, 7) if q == "maj" else (0, 3, 7)
            tt = np.arange(int(dur * M.SR)) / M.SR
            return sum(0.2 * np.sin(2 * np.pi * 440 * 2 ** ((root_midi + i - 69) / 12) * tt) for i in iv)
        x = np.concatenate([triad(60, 2, "maj"), triad(67, 2, "maj"), triad(69, 2, "min")])   # C, G, Am
        out = [c["chord"] for c in M.chords(x)]
        seq = [c for i, c in enumerate(out) if c != "N" and (i == 0 or c != out[i - 1])]   # a segment straddling a change mixes two chords and honestly reads N
        seq = [c for i, c in enumerate(seq) if i == 0 or c != seq[i - 1]]
        self.assertEqual(seq, ["C", "G", "Am"], out)
    def test_meter_three_vs_four(self):
        def clicks(group, bpm=120, beats=64):
            beat = 60 / bpm; x = np.zeros(int(M.SR * beat * beats))
            for k in range(beats):
                i = int(k * beat * M.SR); amp = 1.0 if k % group == 0 else 0.4; tt = np.arange(int(0.05 * M.SR)) / M.SR
                x[i:i + len(tt)] += amp * np.sin(2 * np.pi * 800 * tt) * np.exp(-60 * tt)
            return x
        for group, want in ((3, "3 beats per bar"), (4, "4 beats per bar")):
            r = M.study_samples(clicks(group)); fl = None
            # recompute the flux the same way study_samples does (fine hop) via its tempo output candidates
            bpms = [r["tempo"]["bpm"]] + r["tempo"]["alternatives_double_or_half"]
            # onset envelope at 512 hop
            n2, h2 = 2048, 512; win = np.hanning(n2); x = clicks(group); prev = None; flux = []
            for s0 in range(0, len(x) - n2, h2):
                mg = np.abs(np.fft.rfft(x[s0:s0 + n2] * win))
                if prev is not None: flux.append(float(np.sum(np.maximum(mg - prev, 0))))
                prev = mg
            self.assertEqual(M.meter(flux, M.SR / h2, bpms)["grouping"], want, (group, bpms))
    def test_section_boundary(self):
        def arp(freqs, dur):
            tt = np.arange(int(dur * M.SR)) / M.SR
            return sum(0.2 * np.sin(2 * np.pi * f * tt) for f in freqs)
        x = np.concatenate([arp([440.0, 554.37, 659.25], 12), arp([369.99, 440.0, 554.37], 12)])    # A major then F# minor: a harmonic change at 12 s
        b = M.sections(x)["boundaries_s"]
        self.assertTrue(any(abs(v - 12) < 1.5 for v in b), b)

if __name__ == "__main__":
    unittest.main()


class RealLoudness(unittest.TestCase):
    def test_lfilter_biquad_equals_the_python_reference(self):
        rng = np.random.default_rng(0); x = rng.normal(size=4000)
        self.assertTrue(np.allclose(M.biquad(M.K1_B, M.K1_A, x), M.biquad_python(M.K1_B, M.K1_A, x), atol=1e-9))

    @unittest.skipUnless(os.path.exists(os.path.expanduser("~/Downloads/Sleepy Hallow - 2055 (Official Video).mp3")), "real track not present")
    def test_real_master_loudness_matches_ffmpeg_ebur128_and_is_fast(self):
        import subprocess, tempfile, time
        t = os.path.expanduser("~/Downloads/Sleepy Hallow - 2055 (Official Video).mp3")
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "x.raw")
            subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-i", t, "-f", "f32le", "-acodec", "pcm_f32le", "-ar", "48000", "-ac", "2", "-y", out], check=True)
            a = np.fromfile(out, dtype="<f4").reshape(-1, 2).T.astype(np.float64)
        t0 = time.time(); own = M.lufs([a[0], a[1]], 48000); dt = time.time() - t0
        ref = M.lufs_ffmpeg(t)
        self.assertAlmostEqual(own["integrated_lufs"], ref["integrated_lufs"], delta=0.15)
        self.assertAlmostEqual(own["loudness_range_lu"], ref["loudness_range_lu"], delta=0.3)
        self.assertLess(dt, 20.0, f"{dt:.1f} s for {a.shape[1]/48000:.0f} s of audio")
