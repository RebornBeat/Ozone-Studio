import os, sys, unittest
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import eeg

REAL = os.path.expanduser("~/ozone-data/real/eeg/karaone_mm05_start_120s.npz")

class T(unittest.TestCase):
    def test_alpha_peak_above_a_one_over_f_background_is_found_where_dominant_bin_is_not(self):
        fs = 250.0; n = int(fs * 60); rng = np.random.default_rng(0)
        f = np.fft.rfftfreq(n, 1 / fs); spec = rng.normal(size=f.size) + 1j * rng.normal(size=f.size)
        spec[1:] /= f[1:]                                   # 1/f amplitude -> 1/f^2 power (strongly low-frequency dominated)
        x = np.fft.irfft(spec, n); x = x / x.std() * 10
        x = x + 2.0 * np.sin(2 * np.pi * 10 * np.arange(n) / fs)
        c = eeg.study_channel(x, fs)
        self.assertLess(c["dominant_frequency_hz"], 4.0, "the old metric sits at the bottom of the spectrum")
        self.assertIsNotNone(c["peak_above_aperiodic"])
        self.assertAlmostEqual(c["peak_above_aperiodic"]["frequency_hz"], 10.0, delta=0.75)

    def test_no_peak_is_reported_for_pure_one_over_f(self):
        fs = 250.0; n = int(fs * 60); rng = np.random.default_rng(3)
        f = np.fft.rfftfreq(n, 1 / fs); spec = rng.normal(size=f.size) + 1j * rng.normal(size=f.size); spec[1:] /= f[1:]
        c = eeg.study_channel(np.fft.irfft(spec, n), fs)
        self.assertIsNone(c["peak_above_aperiodic"])

    def test_narrowband_spike_and_lowpass_bandwidth_are_found_but_a_broad_alpha_rhythm_is_not_a_spike(self):
        fs = 1000.0; n = int(fs * 60); rng = np.random.default_rng(5)
        f = np.fft.rfftfreq(n, 1 / fs); spec = rng.normal(size=f.size) + 1j * rng.normal(size=f.size); spec[1:] /= np.maximum(f[1:], 1) ** 0.5
        spec *= 1.0 / (1.0 + (f / 45.0) ** 8)                    # hardware low-pass near 45 Hz
        spec += 6.0 * np.exp(-0.5 * ((f - 10.0) / 1.2) ** 2) * (rng.normal(size=f.size) + 1j * rng.normal(size=f.size))   # BROAD alpha (width ~1.2 Hz)
        x = np.fft.irfft(spec, n); x = x / x.std() * 10
        c0 = eeg.study_channel(x, fs)
        self.assertFalse(any(abs(s_["frequency_hz"] - 10) < 1.5 for s_ in c0["spectral_spikes"]), c0["spectral_spikes"])
        x2 = x + 1.5 * np.sin(2 * np.pi * 30.0 * np.arange(n) / fs)   # a pure 30 Hz line
        c = eeg.study_channel(x2, fs)
        self.assertTrue(any(abs(s_["frequency_hz"] - 30) < 0.6 for s_ in c["spectral_spikes"]), c["spectral_spikes"])
        self.assertIsNotNone(c["effective_bandwidth_hz"])
        self.assertTrue(40 <= c["effective_bandwidth_hz"] <= 70, c["effective_bandwidth_hz"])

    @unittest.skipUnless(os.path.exists(REAL), "real KaraOne excerpt not present")
    def test_real_recording_shows_the_30hz_spike_and_the_lowpass(self):
        r = eeg.study(REAL)
        with_30 = [c for c in r["per_channel"] if any(abs(s_["frequency_hz"] - 30) < 0.6 for s_ in c["spectral_spikes"])]
        self.assertGreater(len(with_30), 10, "the real recording has a narrow 30 Hz line on many channels (16 of 62 measured 2026-11-18)")
        bws = [c["effective_bandwidth_hz"] for c in r["per_channel"] if c["effective_bandwidth_hz"]]
        self.assertTrue(40 <= float(np.median(bws)) <= 75, np.median(bws))

    @unittest.skipUnless(os.path.exists(REAL), "real KaraOne excerpt not present")
    def test_real_recording_has_fields(self):
        r = eeg.study(REAL)
        self.assertEqual(r["channels"], 62)
        self.assertTrue(all("peak_above_aperiodic" in c for c in r["per_channel"]))

if __name__ == "__main__":
    unittest.main()
