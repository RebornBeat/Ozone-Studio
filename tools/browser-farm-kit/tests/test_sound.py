"""Tests for the Ozone chimes (farmkit_sound.py): synthesis, player choice, settings. Pure; no audio device is touched.
    python3 -B -I -m unittest discover -s tools/browser-farm-kit/tests -p 'test_*.py'
UNRUN until the operator allows tests (2026-12-25).
"""
import importlib.util
import os
import tempfile
import unittest
import wave
from pathlib import Path

_KIT = Path(__file__).resolve().parents[1]
_spec = importlib.util.spec_from_file_location("farmkit_sound", str(_KIT / "farmkit_sound.py"))
fs = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(fs)


class SynthTests(unittest.TestCase):
    def test_every_sound_is_a_short_clean_signal(self):
        for kind in fs.SOUNDS:
            s = fs.synth(kind)
            self.assertTrue(0.8 < len(s) / fs.RATE < 2.2, kind)
            self.assertTrue(all(-32768 <= x <= 32767 for x in s))
            self.assertGreater(max(abs(x) for x in s), 5000)                 # audible
            self.assertLess(max(abs(x) for x in s), 29500)                    # no clipping
            self.assertLess(max(abs(x) for x in s[-200:]), 400)               # it has died away (no click at the end)

    def test_the_four_sounds_differ_and_attention_is_the_longest(self):
        data = {k: fs.synth(k) for k in fs.SOUNDS}
        self.assertEqual(len({tuple(v[:4000]) for v in data.values()}), 4)
        self.assertEqual(max(data, key=lambda k: len(data[k])), "attention")
        self.assertEqual(fs.synth("done"), fs.synth("done"))                  # deterministic

    def test_volume_scales_and_unknown_kinds_are_refused(self):
        self.assertGreater(max(map(abs, fs.synth("done", 1.0))), max(map(abs, fs.synth("done", 0.2))) * 3)
        with self.assertRaises(ValueError):
            fs.synth("siren")


class PlayerTests(unittest.TestCase):
    def test_player_preference_and_commands(self):
        have = {"aplay", "ffplay"}
        self.assertEqual(fs.pick_player(lambda n: n if n in have else None), "aplay")
        self.assertEqual(fs.pick_player(lambda n: n if n == "pw-play" or n in have else None), "pw-play")
        self.assertIsNone(fs.pick_player(lambda n: None))
        self.assertEqual(fs.command("pw-play", "/x.wav"), ["pw-play", "/x.wav"])
        self.assertEqual(fs.command("aplay", "/x.wav")[:2], ["aplay", "-q"])

    def test_wav_is_written_once_per_volume_and_is_valid(self):
        with tempfile.TemporaryDirectory() as d:
            old = os.environ.get("FARM_KIT_HOME")
            os.environ["FARM_KIT_HOME"] = d
            try:
                p = fs.ensure("attention")
                self.assertTrue(p.startswith(d) and p.endswith("_060.wav"))
                with wave.open(p) as w:
                    self.assertEqual((w.getnchannels(), w.getsampwidth(), w.getframerate()), (1, 2, fs.RATE))
                m = os.path.getmtime(p)
                self.assertEqual(fs.ensure("attention"), p)
                self.assertEqual(os.path.getmtime(p), m)                       # cached, not rewritten
                os.environ["FX_SOUND_VOLUME"] = "0.3"
                self.assertTrue(fs.ensure("attention").endswith("_030.wav"))
            finally:
                os.environ.pop("FX_SOUND_VOLUME", None)
                if old is None:
                    os.environ.pop("FARM_KIT_HOME", None)
                else:
                    os.environ["FARM_KIT_HOME"] = old

    def test_off_switch_and_bad_volume(self):
        os.environ["FX_SOUND"] = "0"
        try:
            self.assertIsNone(fs.play("attention"))
        finally:
            os.environ.pop("FX_SOUND", None)
        os.environ["FX_SOUND_VOLUME"] = "loud"
        try:
            self.assertEqual(fs.volume(), 0.6)
        finally:
            os.environ.pop("FX_SOUND_VOLUME", None)


if __name__ == "__main__":
    unittest.main()
