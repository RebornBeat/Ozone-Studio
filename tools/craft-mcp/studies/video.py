"""Video study — what editing guides teach a person to check, measured from the decoded frames (read-only; ffmpeg decode, numpy).
Sources (web, 2026-11-18): Descript "11 basic video editing principles", Soundstripe "basics of film editing", Adorama "editing cuts in video", Fiveable editing-techniques study guides,
Vimeo editing tips. They agree on: continuity, pacing and rhythm; cuts vs transitions (dissolves signal time passing); J-/L-cuts split audio and picture; the 180-degree rule and
match-on-action keep continuity; colour CORRECTION (exposure, white balance, contrast made consistent) comes BEFORE grading; scopes (waveform, vectorscope, histogram) check values
objectively; camera movement adds fluidity. The searches returned almost NOTHING on frame rate, aspect ratio, shot sizes (wide/medium/close-up) or composition over time.
Measured: stream facts (ffprobe: duration, fps, size, aspect) | cuts (frame-to-frame difference spikes) -> shot count, average shot length (pacing), cutting rhythm (CV of shot lengths)
| exposure per shot (mean luma, share of near-black / near-white pixels = histogram clipping) and the jump in luma and warm-cool balance across each cut (consistency before grading)
| camera motion per shot by phase correlation (static / pan-tilt-like consistent drift / jittery) | pixels only; audio is NOT analysed.
NOT computed: dissolves/fades (gradual transitions), J/L cuts (needs audio), 180-degree rule, match-on-action, shot size, composition over time, vectorscope colour analysis."""
import json, subprocess
import numpy as np

W, H = 96, 54


def probe(path):
    r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height,r_frame_rate,nb_frames,duration", "-of", "json", path], capture_output=True, text=True, timeout=60)
    s = json.loads(r.stdout)["streams"][0]
    n, d = s["r_frame_rate"].split("/")
    return {"width": int(s["width"]), "height": int(s["height"]), "fps": float(n) / float(d), "duration": float(s.get("duration") or 0)}


def decode(path, max_seconds=120):
    r = subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-i", path, "-t", str(max_seconds), "-vf", f"scale={W}:{H}", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True, timeout=300)
    a = np.frombuffer(r.stdout, dtype=np.uint8)
    n = a.size // (W * H * 3)
    return a[: n * W * H * 3].reshape(n, H, W, 3)


def luma(fr):
    return (0.2126 * fr[..., 0] + 0.7152 * fr[..., 1] + 0.0722 * fr[..., 2])


def shift(a, b):
    """phase-correlation translation of b relative to a (pixels); None when there is no texture."""
    if a.std() < 2.0 or b.std() < 2.0:
        return None
    fa, fb = np.fft.fft2(a - a.mean()), np.fft.fft2(b - b.mean())
    r = fa * np.conj(fb)
    r /= np.abs(r) + 1e-9
    c = np.fft.ifft2(r).real
    y, x = np.unravel_index(np.argmax(c), c.shape)
    if y > H // 2: y -= H
    if x > W // 2: x -= W
    return float(x), float(y)


def study_frames(frames, fps):
    n = len(frames)
    L = np.stack([luma(f) for f in frames])
    d = np.array([np.abs(L[i] - L[i - 1]).mean() for i in range(1, n)]) if n > 1 else np.array([])
    # a cut = a frame pair that stays DIFFERENT after the estimated global shift is undone, relative to the frames' own contrast. Two failed versions came first (found by testing):
    # a global median/MAD threshold broke on a clip half static / half panning; and raw frame difference cannot separate a cut between two smooth low-contrast shots (6.3) from a pan (3.2).
    # Motion compensation fixes both: a pan leaves almost no residual, a cut leaves a lot.
    score = np.zeros(max(0, n - 1))
    for i in range(1, n):
        a, b = L[i - 1], L[i]
        sh = shift(a, b)
        bb = np.roll(np.roll(b, int(round(sh[1])), axis=0), int(round(sh[0])), axis=1) if sh is not None else b
        res = float(np.abs(a - bb).mean())
        score[i - 1] = res / (0.5 * (float(a.std()) + float(b.std())) + 4.0) if res > 2.0 else 0.0
    cuts = [i + 1 for i, v in enumerate(score) if v > 0.15]
    bounds = [0] + cuts + [n]
    shots = []
    for a, b in zip(bounds[:-1], bounds[1:]):
        seg = frames[a:b]
        ls = L[a:b]
        ws = float((seg[..., 0].astype(float) - seg[..., 2].astype(float)).mean()) / 255.0
        sh = [shift(ls[i - 1], ls[i]) for i in range(1, len(ls))]
        sh = [s for s in sh if s is not None]
        motion = {"kind": "no texture to track"}
        if sh:
            dx = np.array([s[0] for s in sh]); dy = np.array([s[1] for s in sh])
            mag = float(np.median(np.hypot(dx, dy)))
            cons = max(abs(np.mean(np.sign(dx[dx != 0]))) if (dx != 0).any() else 0, abs(np.mean(np.sign(dy[dy != 0]))) if (dy != 0).any() else 0)
            kind = "static" if mag < 0.4 else ("pan/tilt-like drift" if cons > 0.7 else "jittery (handheld-like)")
            motion = {"kind": kind, "median_px_per_frame": round(mag, 2), "mean_dx": round(float(dx.mean()), 2), "mean_dy": round(float(dy.mean()), 2), "direction_consistency": round(float(cons), 2)}
        shots.append({"start_frame": a, "frames": b - a, "seconds": round((b - a) / fps, 3), "mean_luma": round(float(ls.mean()), 1), "near_black_share": round(float((ls <= 16).mean()), 3), "near_white_share": round(float((ls >= 235).mean()), 3), "warm_minus_cool": round(ws, 3), "motion": motion})
    lens = np.array([s["seconds"] for s in shots])
    jumps = [{"at_frame": c, "luma_jump": round(abs(shots[i]["mean_luma"] - shots[i + 1]["mean_luma"]), 1), "warmth_jump": round(abs(shots[i]["warm_minus_cool"] - shots[i + 1]["warm_minus_cool"]), 3)} for i, c in enumerate(cuts)]
    # REAL-DATA ADDITION (Sintel trailer, 2026-11-18): on real footage a FADE or DISSOLVE is a run of consecutive "cuts" (every frame differs a little from the last): 166 raw cuts in a 52 s
    # trailer where ffmpeg's own scene detector finds 6. Consecutive cut frames (gap <= 3) are grouped into ONE transition event and classified: a single frame = hard cut; a run ending
    # near-black = fade to black; starting from near-black = fade from black; otherwise dissolve / rapid sequence. The raw `cuts` / `shots` stay exactly as before.
    Lm = L.mean((1, 2)) if n else np.array([])
    groups = []
    for c in cuts:
        if groups and c - groups[-1][-1] <= 3: groups[-1].append(c)
        else: groups.append([c])
    transitions = []
    for g in groups:
        a, b = g[0], g[-1]
        before = float(Lm[max(0, a - 1)]); after = float(Lm[min(n - 1, b)])
        kind = "hard cut" if len(g) == 1 else (("dip through black" if before < 16 and after < 16 else "") or ("fade to black" if after < 16 and before > after + 10 else ("fade from black" if before < 16 and after > before + 10 else "dissolve / rapid sequence")))
        transitions.append({"kind": kind, "start_s": round(a / fps, 3), "end_s": round(b / fps, 3), "frames": len(g), "luma_before": round(before, 1), "luma_after": round(after, 1)})
    gradual = sum(1 for t in transitions if t["kind"] != "hard cut")
    grouped = {"transition_count": len(transitions), "hard_cut_count": len(transitions) - gradual, "gradual_transition_count": gradual, "transitions": transitions,
               "shot_count_after_grouping": len(transitions) + 1, "average_shot_length_grouped_s": round((n / fps) / (len(transitions) + 1), 3) if n else 0.0}
    return {"frames_analysed": n, "cuts": cuts, "cut_times_s": [round(c / fps, 3) for c in cuts], "shot_count": len(shots),
            "pacing": {"average_shot_length_s": round(float(lens.mean()), 3), "shot_length_cv": round(float(lens.std() / lens.mean()), 3) if lens.mean() > 0 else 0.0, "cuts_per_minute": round(len(cuts) / (n / fps / 60), 2) if n else 0.0},
            "shots": shots, "cut_consistency": jumps, **grouped}


def study(path):
    p = probe(path)
    fr = decode(path)
    r = study_frames(fr, p["fps"])
    r["stream"] = {**p, "aspect": round(p["width"] / p["height"], 3)}
    r["not_computed"] = ["dissolves / fades", "J/L cuts (audio)", "180-degree rule", "match-on-action", "shot size", "composition over time", "vectorscope colour analysis"]
    return r
