# A line-for-line port of the Rust `beamwidth_of` (electromagnetic AnalyzeAntennaPattern), to test the algorithm's logic.
import math

def forward(a, b):
    return (b - a) % 360.0

def beamwidth_of(plane):
    n = len(plane)
    if n < 3:
        return ("err", "fewer than 3 samples")
    if any(math.isnan(g) for _, g in plane):
        return ("err", "a sample carries no gain value")
    peak = max(g for _, g in plane)
    thr = peak - 3.0
    p = next((i for i, (_, g) in enumerate(plane) if g == peak), None)
    if p is None:
        return ("err", "no sample holds the peak")
    ang = [a % 360.0 for a, _ in plane]
    steps = sorted(forward(ang[i], ang[i + 1]) for i in range(n - 1))
    step = max(steps[(n - 1) // 2], 1e-3)
    circ = forward(ang[n - 1], ang[0]) <= 1.5 * step
    def crossing(i, j):
        frac = min(max((thr - plane[i][1]) / (plane[j][1] - plane[i][1]), 0.0), 1.0)
        return (ang[i] + frac * forward(ang[i], ang[j])) % 360.0
    r = p
    while True:
        if r + 1 < n: nx = r + 1
        elif circ: nx = 0
        else: return ("err", "the beam runs off the end of the covered sector")
        if plane[nx][1] < thr:
            right = crossing(r, nx); break
        if nx == p: return ("err", "no sample is more than 3 dB below the peak: the beam is the whole circle")
        r = nx
    l = p
    while True:
        if l > 0: px = l - 1
        elif circ: px = n - 1
        else: return ("err", "the beam runs off the start of the covered sector")
        if plane[px][1] < thr:
            left = crossing(px, l); break
        if px == p: return ("err", "no sample is more than 3 dB below the peak: the beam is the whole circle")
        l = px
    return ("ok", forward(left, right))

def synth(bw, step=1.0, lo=0, hi=360):
    half = math.radians(bw) / 2.0
    n = (-0.15 * math.log(10)) / math.log(math.cos(half)) if 0 < half < math.pi / 2 else 1.0
    out = []
    d = lo
    while d <= hi + 1e-9:
        g = 12.0 + 20.0 * n * math.log10(max(abs(math.cos(math.radians(d))), 1e-6))
        out.append((float(d), max(g, 12.0 - 40.0)))
        d += step
    return n, out

print("1. synthesised pattern (declared gain 12 dBi): measured 3 dB width against the declared beamwidth")
for bw in (6, 10, 30, 60, 90, 120, 150, 170, 179):
    n, pat = synth(bw)
    res = beamwidth_of(pat)
    print(f"   declared {bw:4d} deg -> exponent {n:7.3f}, measured {res[1]:7.2f} deg  ({'ok' if res[0]=='ok' else res})")
n, pat = synth(200)
print(f"   declared 200 deg -> plain cosine (exponent 1.0), measured {beamwidth_of(pat)[1]:.2f} deg")

print("2. measured 5 deg spacing over the full circle, plain cosine, main lobe at 0 deg")
_, pat5 = synth(90, step=5.0, hi=355)
print("  ", beamwidth_of(pat5))
print("3. same, rotated so the main lobe sits at 180 deg (angles 90..445, normalised)")
pat_rot = [((d + 180) % 360.0, g) for d, g in pat5]
print("  ", beamwidth_of(pat_rot))
print("4. sector 0..90 deg only, peak at the sector's start -> not measurable")
_, s = synth(90, hi=90)
print("  ", beamwidth_of(s))
print("5. sector 30..150 deg -> not measurable (the peak is at the sector's start)")
_, s = synth(90, lo=30, hi=150)
print("  ", beamwidth_of(s))
print("6. a flat pattern (every sample within 3 dB) -> the whole circle")
print("  ", beamwidth_of([(float(d), 0.0) for d in range(0, 360, 10)]))
print("7. a main lobe of 60 deg at 0 deg with a -2 dB sidelobe at 120 deg (above the 3 dB line)")
pat7 = []
for d in range(0, 360):
    th = math.radians(d)
    main = 20.0 * 2.402 * math.log10(max(abs(math.cos(th)), 1e-6)) if abs(((d + 180) % 360) - 180) < 90 else -60.0
    side = -2.0 - 0.02 * ((d - 120) ** 2) if 100 <= d <= 140 else -80.0
    pat7.append((float(d), max(main, side, -60.0)))
old_above = [a for a, g in pat7 if g >= max(g for _, g in pat7) - 3.0]
print("   new measure:", beamwidth_of(pat7), "| old measure (last above - first above):", min(old_above[-1] - old_above[0], 360.0))
print("8. NaN sample ->", beamwidth_of([(0.0, float('nan')), (1.0, 1.0), (2.0, 2.0)]))
print("9. two sectors with a gap (0..90 and 270..359, plain cosine) -> the circle is covered")
print("  ", beamwidth_of(synth(90, hi=90)[1] + [(float(d), g) for d, g in synth(90)[1] if 270 <= d <= 359]))
