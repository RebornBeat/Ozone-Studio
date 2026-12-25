"""farmkit_sound: the Ozone attention sounds. A desktop notification alone is easy to miss; these are short, distinctive bell chimes, synthesised here (no audio file to ship, no download), cached under ~/.browser-farm/sounds
and played with whatever the machine has (pw-play, aplay, ffplay, canberra-gtk-play), without blocking the caller. Four sounds, each a different shape so you can tell them apart without looking:
  attention  a person is needed now: a rising three-note bell arpeggio with a high shimmer (E5, A5, C#6, E6), twice as long as the others
  reminder   still waiting: one soft A5 bell
  done       a hold ended / a task finished: two falling notes (C#6, A5), soft
  stop       the profile stopped itself (lock, block, cooldown): a low two-tone (E4, B3)
Settings: FX_SOUND=0 turns every sound off; FX_SOUND_VOLUME 0.05-1.0 (default 0.6). Pure: synth(), pick_player(), command(); play() only spawns a process. UNRUN until the operator listens (2026-12-25).
"""
import math
import os
import shutil
import struct
import subprocess
import wave
from pathlib import Path

RATE = 22050
NOTE = {"B3": 246.94, "E4": 329.63, "A5": 880.0, "C#6": 1108.73, "E5": 659.25, "E6": 1318.51}
SOUNDS = {
    "attention": [("E5", 0.00, 0.55), ("A5", 0.22, 0.55), ("C#6", 0.44, 0.65), ("E6", 0.70, 0.95)],
    "reminder": [("A5", 0.00, 0.80)],
    "done": [("C#6", 0.00, 0.50), ("A5", 0.20, 0.70)],
    "stop": [("E4", 0.00, 0.60), ("B3", 0.35, 0.95)],
}
PARTIALS = ((1.0, 1.0), (2.0, 0.42), (3.01, 0.24), (4.17, 0.12), (5.43, 0.06))   # a slightly inharmonic set: it rings like a bell, not like a beep


def synth(kind, volume=0.6):
    """16-bit mono samples (a list of ints) for one of the sounds. Deterministic. Pure."""
    if kind not in SOUNDS:
        raise ValueError(f"unknown sound {kind!r}")
    notes = SOUNDS[kind]
    total = max(start + dur for _, start, dur in notes) + 0.25
    n = int(total * RATE)
    buf = [0.0] * n
    for name, start, dur in notes:
        f0, s0, length = NOTE[name], int(start * RATE), int(dur * RATE)
        for i in range(min(length, n - s0)):
            t = i / RATE
            env = min(1.0, t / 0.006) * math.exp(-t * (5.5 if kind != "stop" else 3.2))   # a quick strike and a ringing decay
            v = sum(a * math.sin(2 * math.pi * f0 * m * t) for m, a in PARTIALS)
            buf[s0 + i] += env * v
    peak = max(abs(x) for x in buf) or 1.0
    gain = max(0.05, min(1.0, volume)) * 0.85 / peak
    return [int(max(-1.0, min(1.0, x * gain)) * 32767) for x in buf]


def write_wav(path, samples):
    p = Path(path)
    p.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(p), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(b"".join(struct.pack("<h", s) for s in samples))
    return str(p)


def sound_dir():
    return Path(os.environ.get("FARM_KIT_HOME") or os.path.expanduser("~/.browser-farm")) / "sounds"


def volume():
    try:
        return max(0.05, min(1.0, float(os.environ.get("FX_SOUND_VOLUME", "0.6"))))
    except Exception:
        return 0.6


def ensure(kind):
    """The cached WAV for `kind` at the current volume (re-synthesised when the volume setting changes)."""
    v = volume()
    path = sound_dir() / f"ozone_{kind}_{int(v * 100):03d}.wav"
    if not path.exists():
        write_wav(path, synth(kind, v))
    return str(path)


def pick_player(which=shutil.which):
    """The first available player name in order of preference, or None. `which` is injectable for tests."""
    for name in ("pw-play", "aplay", "ffplay", "canberra-gtk-play"):
        if which(name):
            return name
    return None


def command(player, wav):
    return {"pw-play": ["pw-play", wav], "aplay": ["aplay", "-q", wav], "ffplay": ["ffplay", "-nodisp", "-autoexit", "-loglevel", "quiet", wav],
            "canberra-gtk-play": ["canberra-gtk-play", "-f", wav]}[player]


def play(kind):
    """Play a sound without waiting for it. Returns the player used, or None (sound off, no player, or any failure: a sound must never break a run)."""
    if os.environ.get("FX_SOUND", "1") == "0":
        return None
    try:
        player = pick_player()
        if not player:
            return None
        subprocess.Popen(command(player, ensure(kind)), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL, start_new_session=True)
        return player
    except Exception:
        return None
