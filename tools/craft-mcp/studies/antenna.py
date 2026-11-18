"""Antenna-pattern study — what antenna primers teach a person to read off a pattern, measured from a cut (CSV 'angle_deg,gain_db' rows, one full 360 degree cut; numpy).
Sources (web, 2026-11-18; PCTEL, CommScope "Front to Back Ratio and Antenna Beamwidth", RF Essentials glossary, UMP course notes, Taylor & Francis "Beamwidth"): half-power beamwidth = the angular span between the half-power (3 dB) points, quoted for
horizontal and vertical planes; sidelobe level = dB difference between the main-beam peak and the largest unwanted lobe (about 13 dB for a uniform aperture, 20-30 dB tapered); front-to-back ratio = main-beam gain minus the gain directly opposite
(20 dB = 100x more power forward); gain is vs an isotropic radiator (3 dBi = 2x); patterns are plotted in dB normalised to 0 dB at the peak, look for main lobe, sidelobes, nulls, back lobe, squint and asymmetric sidelobes (a -20 dB left lobe with a
-10 dB right lobe points to a physical asymmetry). The searches were THIN on return loss / VSWR and polarization: the VSWR <-> return-loss helper uses the standard definitions (|G| = (VSWR-1)/(VSWR+1), RL = -20 log10 |G|), not source-confirmed.
Measured: peak gain and direction, half-power beamwidth (interpolated -3 dB crossings of the main lobe), largest sidelobe level below the peak, front-to-back ratio, null count (local minima more than 10 dB below the peak), left/right sidelobe asymmetry.
NOT computed: directivity from a 3-D integral, efficiency, polarization / axial ratio, VSWR from a measurement, beam squint across frequency, 3-D patterns."""
import math
import numpy as np


def vswr_to_return_loss_db(vswr):
    g = (vswr - 1) / (vswr + 1); return -20 * math.log10(g) if g > 0 else float("inf")


def study_pattern(ang, g):
    ang = np.asarray(ang, float); g = np.asarray(g, float)
    o = np.argsort(ang); ang, g = ang[o], g[o]; n = len(g)
    pk = int(np.argmax(g)); pg = float(g[pk]); rel = g - pg
    def cross(direction):
        i = pk
        while True:
            j = (i + direction) % n
            if rel[j] <= -3.0:
                a, b = rel[i], rel[j]; t = (-3.0 - a) / (b - a)
                d = (ang[j] - ang[i]) if abs(ang[j] - ang[i]) < 180 else ((ang[j] - ang[i]) + (360 if ang[j] < ang[i] else -360))
                return abs(d * t + (ang[i] - ang[pk]) if abs(ang[i] - ang[pk]) < 180 else d * t + ((ang[i] - ang[pk]) + (360 if ang[i] < ang[pk] else -360)))
            i = j
            if i == pk: return None
    r, l = cross(1), cross(-1)
    hpbw = (r + l) if (r is not None and l is not None) else None
    # main lobe edge = first local minimum after leaving the peak on each side
    def lobe_edge(direction):
        i = pk
        for _ in range(n):
            j = (i + direction) % n
            if rel[j] > rel[i] and rel[i] < -3.0: return i
            i = j
        return None
    er, el = lobe_edge(1), lobe_edge(-1)
    mask = np.ones(n, bool)
    if er is not None and el is not None:
        i = el
        while True:
            mask[i] = False
            if i == er: break
            i = (i + 1) % n
    sl = []
    for i in range(n):
        if mask[i] and rel[i] >= rel[(i - 1) % n] and rel[i] >= rel[(i + 1) % n] and rel[i] > -60: sl.append((float(rel[i]), float(ang[i])))
    sl.sort(reverse=True)
    opp = (ang[pk] + 180) % 360; ib = int(np.argmin(np.abs(((ang - opp + 180) % 360) - 180)))
    nulls = sum(1 for i in range(n) if rel[i] < rel[(i - 1) % n] and rel[i] <= rel[(i + 1) % n] and rel[i] < -10)
    left = [s for s in sl if ((s[1] - ang[pk] + 180) % 360) - 180 < 0]; right = [s for s in sl if ((s[1] - ang[pk] + 180) % 360) - 180 > 0]
    return {"peak_gain_db": round(pg, 2), "peak_angle_deg": float(ang[pk]), "half_power_beamwidth_deg": round(hpbw, 3) if hpbw is not None else None,
            "largest_sidelobe_db_below_peak": round(-sl[0][0], 2) if sl else None, "largest_sidelobe_angle_deg": sl[0][1] if sl else None, "front_to_back_db": round(float(pg - g[ib]), 2), "nulls_below_minus10db": nulls,
            "sidelobe_asymmetry_db": round(abs(left[0][0] - right[0][0]), 2) if left and right else None}


def study(path):
    a = np.loadtxt(path, delimiter=",", ndmin=2); r = study_pattern(a[:, 0], a[:, 1])
    r["not_computed"] = ["directivity from a 3-D integral", "efficiency", "polarization / axial ratio", "VSWR from a measurement", "beam squint across frequency", "3-D patterns"]
    return r
