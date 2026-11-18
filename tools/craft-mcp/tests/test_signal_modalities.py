import math, os, sys, tempfile, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import radar, sonar, imu, eeg, haptic

class Radar(unittest.TestCase):
    def test_fmcw_target_range_and_velocity(self):
        c = radar.C; fc, B, Tc, fs = 77e9, 1e9, 50e-6, 10e6; lam = c / fc
        N, M = int(fs * Tc), 128; R, v = 30.0, 5.0
        fb = 2 * R * B / (c * Tc); fd = 2 * v / lam
        n = np.arange(N)[None, :]; m = np.arange(M)[:, None]
        rng = np.random.default_rng(1)
        iq = np.exp(2j * np.pi * (fb * n / fs + fd * m * Tc)) + 0.3 * (rng.standard_normal((M, N)) + 1j * rng.standard_normal((M, N))) / math.sqrt(2)
        r = radar.study_iq(iq, fc, B, Tc, fs)
        self.assertAlmostEqual(r["specs"]["range_resolution_m"], 0.15, places=3)
        self.assertAlmostEqual(r["specs"]["velocity_resolution_m_s"], lam / (2 * M * Tc), places=4)
        self.assertAlmostEqual(r["specs"]["max_unambiguous_velocity_m_s"], lam / (4 * Tc), places=3)
        d = r["detections"]; self.assertGreaterEqual(len(d), 1)
        self.assertAlmostEqual(d[0]["range_m"], R, delta=0.3); self.assertAlmostEqual(d[0]["velocity_m_s"], v, delta=0.35)
        self.assertLessEqual(len(d), 3, "few false alarms")

class Sonar(unittest.TestCase):
    def test_echo_ranges_and_equation_helpers(self):
        fs, c = 100e3, 1500.0
        t = np.arange(int(0.005 * fs)) / fs
        pulse = np.sin(2 * np.pi * (10e3 * t + 0.5 * (10e3 / 0.005) * t ** 2))        # LFM 10 -> 20 kHz, 5 ms
        sig = np.zeros(int(0.08 * fs)); rng = np.random.default_rng(2)
        for tt, a in ((0.020, 1.0), (0.050, 0.5)):
            i = int(tt * fs); sig[i:i + len(pulse)] += a * pulse
        sig += 0.1 * rng.standard_normal(len(sig))
        r = sonar.study_signal(sig, pulse, fs, c)
        self.assertEqual(len(r["echoes"]), 2, r["echoes"])
        self.assertAlmostEqual(r["echoes"][0]["range_m"], 15.0, delta=0.15); self.assertAlmostEqual(r["echoes"][1]["range_m"], 37.5, delta=0.15)
        self.assertAlmostEqual(r["range_resolution_m"], c / (2 * 10e3), delta=0.03)
        self.assertEqual(sonar.signal_excess(200, sonar.transmission_loss(1000), 10, 60, 10), 20.0)   # 200 - 120 + 10 - 60 - 10
        self.assertAlmostEqual(sonar.ground_range(25.0, 7.0), 24.0, places=9)                         # 7-24-25 triangle
        a, g, h = 10.0, 20.0, 2.0; s = g * h / (a - h)
        self.assertAlmostEqual(sonar.object_height(a, g, s), h, places=9)

class Imu(unittest.TestCase):
    def test_static_recording(self):
        fs, n = 100.0, 6000
        rng = np.random.default_rng(3)
        roll, pitch = math.radians(10), math.radians(5)
        g = imu.G * np.array([-math.sin(pitch), math.sin(roll) * math.cos(pitch), math.cos(roll) * math.cos(pitch)])
        t = np.arange(n) / fs
        keep = np.ones(n, bool); keep[[1000, 2500, 4000]] = False                       # 3 dropped samples
        d = {"t": t[keep]}
        for i, k in enumerate(("ax", "ay", "az")): d[k] = (g[i] + 0.02 * rng.standard_normal(n))[keep]
        bias = [0.01, -0.02, 0.005]
        for i, k in enumerate(("gx", "gy", "gz")): d[k] = (bias[i] + 0.01 * rng.standard_normal(n))[keep]
        r = imu.study_data(d)
        self.assertAlmostEqual(r["sample_rate_hz"], 100.0, delta=0.5)
        self.assertEqual(r["dropped_samples"], 3)
        for got, want in zip(r["gyro_bias_rad_s"], bias): self.assertAlmostEqual(got, want, delta=0.002)
        self.assertAlmostEqual(r["accel_magnitude_at_rest"], imu.G, delta=0.01)
        self.assertAlmostEqual(r["roll_deg_if_static"], 10.0, delta=0.4); self.assertAlmostEqual(r["pitch_deg_if_static"], 5.0, delta=0.4)
        self.assertAlmostEqual(r["allan_gyro_x"]["short_tau_slope"], -0.5, delta=0.12)       # white noise: Allan deviation slope -1/2
        ad = r["allan_gyro_x"]; self.assertAlmostEqual(ad["deviation"][0], 0.01 * math.sqrt(0.01 / ad["taus_s"][0]), delta=0.002)

class Eeg(unittest.TestCase):
    def test_alpha_line_noise_and_flat_channel(self):
        fs = 250.0; t = np.arange(int(20 * fs)) / fs; rng = np.random.default_rng(4)
        ch0 = 20 * np.sin(2 * np.pi * 10 * t) + 4 * np.sin(2 * np.pi * 50 * t) + 0.5 * rng.standard_normal(len(t))
        ch1 = np.zeros(len(t))
        r = eeg.study_data(np.stack([ch0, ch1]), fs)
        a = r["per_channel"][0]
        self.assertAlmostEqual(a["dominant_frequency_hz"], 10.0, delta=0.5)
        self.assertGreater(a["bands"]["alpha"]["relative"], 0.9)
        self.assertTrue(a["line_noise"]["present"] and a["line_noise"]["frequency_hz"] == 50.0, a["line_noise"])
        self.assertTrue(r["per_channel"][1]["flat"]); self.assertFalse(a["flat"])
        # alpha amplitude 20 uV -> power A^2/2 = 200 uV^2 (within the band, Hann-window leakage tolerated)
        self.assertAlmostEqual(a["bands"]["alpha"]["abs_uv2"], 200.0, delta=25.0)

class Haptic(unittest.TestCase):
    def test_lra_like_step_response(self):
        fs = 8000.0; t = np.arange(int(0.5 * fs)) / fs; tau = 0.020
        env = 1 - np.exp(-t / tau)
        x = env * np.sin(2 * np.pi * 175 * t)
        r = haptic.study_signal(x, fs)
        self.assertAlmostEqual(r["dominant_frequency_hz"], 175.0, delta=3.0)
        self.assertAlmostEqual(r["envelope_rise_10_90_s"], 2.197 * tau, delta=0.004)     # 10-90 % of a first-order rise = 2.197 tau = 44 ms
        self.assertAlmostEqual(r["peak"], 1.0, delta=0.02)

if __name__ == "__main__":
    unittest.main()
