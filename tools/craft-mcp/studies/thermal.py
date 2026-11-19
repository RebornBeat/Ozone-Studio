"""Thermal-image study — what thermography primers teach a person to check, measured from a temperature MATRIX (CSV rows of degrees C, or a .npy array; numpy).
Sources (web, 2026-11-18; FLIR manuals/guide, LibreTexts "Thermal Imaging Level 1", Infraspection Institute tip, SPIE TT75): EMISSIVITY = emitted radiation relative to a blackbody at the same temperature
(typical 0.1-0.95); shiny metal has low emissivity + high reflectivity and misleads; a known-emissivity tape (~0.97) or matching a reference sets it; REFLECTED APPARENT TEMPERATURE must be compensated
(measured with crumpled aluminium foil; do NOT confuse it with ambient air temperature); a wrong default emissivity understates a delta T (Infraspection example). The searches returned NOTHING on span/level, hot-spot
classification, delta-T action thresholds (NETA / NFPA 70B) or gradients, so the hot-spot and gradient measures below are generic image statistics, not guide-derived, and NO threshold classification is made.
Measured: min / max / mean / std, span; hot spots = connected regions above mean + 3 sigma (count, largest area, location, delta T of the hottest region against the median "ambient"); maximum
spatial gradient (degrees C per pixel); optional emissivity correction with the total-radiance simplification T_obj^4 = (T_app^4 - (1-e) T_refl^4) / e (Kelvin; ignores atmosphere and the camera's spectral band).
NOT computed: vendor radiometric formats (FLIR R-JPEG etc. are not read — export a temperature matrix), atmospheric transmission, band-limited radiance, standards-based severity classes."""
import math
import numpy as np


def correct(t_app_c, emissivity, t_refl_c):
    K = 273.15
    return (((t_app_c + K) ** 4 - (1 - emissivity) * (t_refl_c + K) ** 4) / emissivity) ** 0.25 - K


def label(mask):
    lab = np.zeros(mask.shape, int); n = 0
    for y, x in zip(*np.nonzero(mask)):
        if lab[y, x]: continue
        n += 1; stack = [(y, x)]; lab[y, x] = n
        while stack:
            cy, cx = stack.pop()
            for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                ny, nx = cy + dy, cx + dx
                if 0 <= ny < mask.shape[0] and 0 <= nx < mask.shape[1] and mask[ny, nx] and not lab[ny, nx]: lab[ny, nx] = n; stack.append((ny, nx))
    return lab, n


def otsu_split(T, bins=256):
    """Two-class temperature split (Otsu). REAL-DATA ADDITION (real FLIR E96 thermograms of sheep, TIDS dataset, CC-BY 4.0, 2026-11-18): the mean + 3 sigma hot-spot rule found NOTHING on a thermogram
    whose warm subject (38 C against a 24 C median) fills a large part of the frame, because that large warm area inflates sigma (6.7 C) so the threshold (45.9 C) sat above every pixel. A robust
    two-class split finds the warm region; `separation` (between-class variance / total variance, 0..1) says whether a two-class split is meaningful (>= 0.5 means clearly bimodal)."""
    x = T[np.isfinite(T)].ravel()
    if x.size == 0 or x.max() - x.min() < 1e-9: return None
    h, e = np.histogram(x, bins=bins); c = (e[:-1] + e[1:]) / 2; p = h / h.sum(); w = np.cumsum(p); m = np.cumsum(p * c); mt = m[-1]
    with np.errstate(divide="ignore", invalid="ignore"): sb = (mt * w - m) ** 2 / (w * (1 - w))
    k = int(np.nanargmax(sb)); th = float(c[k]); tot_var = float(x.var()) or 1e-12
    mask = T > th; ys, xs = np.nonzero(mask)
    cool = T[~mask]; warm = T[mask]
    return {"threshold_c": round(th, 2), "separation": round(float(np.nanmax(sb)) / tot_var, 3), "warm_area_share": round(float(mask.mean()), 4),
            "warm_mean_c": round(float(warm.mean()), 2), "warm_max_c": round(float(warm.max()), 2), "cool_mean_c": round(float(cool.mean()), 2) if cool.size else None,
            "delta_t_warm_vs_cool_c": round(float(warm.mean() - cool.mean()), 2) if cool.size else None,
            "bbox_yx": [int(ys.min()), int(xs.min()), int(ys.max()), int(xs.max())], "centroid_yx": [round(float(ys.mean()), 1), round(float(xs.mean()), 1)]}


def study_matrix(T, emissivity=None, reflected_c=None):
    T = np.array(T, float)
    note = None
    if emissivity is not None and reflected_c is not None:
        T = correct(T, emissivity, reflected_c); note = f"emissivity {emissivity} and reflected {reflected_c} C applied (total-radiance simplification)"
    mu, sd = float(T.mean()), float(T.std())
    lab, n = label(T > mu + 3 * sd) if sd > 0 else (np.zeros(T.shape, int), 0)
    spots = []
    amb = float(np.median(T))
    for i in range(1, n + 1):
        ys, xs = np.nonzero(lab == i)
        spots.append({"area_px": int(len(ys)), "centre_yx": [round(float(ys.mean()), 1), round(float(xs.mean()), 1)], "max_c": round(float(T[lab == i].max()), 2), "delta_t_vs_median_c": round(float(T[lab == i].max() - amb), 2)})
    spots.sort(key=lambda s: -s["max_c"])
    gy, gx = np.gradient(T)
    return {"shape": list(T.shape), "min_c": round(float(T.min()), 2), "max_c": round(float(T.max()), 2), "mean_c": round(mu, 2), "std_c": round(sd, 3), "span_c": round(float(T.max() - T.min()), 2),
            "median_c": round(amb, 2), "hot_spots": {"count": n, "regions": spots[:5], "rule": "connected regions above mean + 3 sigma (misses a large warm subject, see warm_region)"}, "warm_region": otsu_split(T), "max_gradient_c_per_px": round(float(np.hypot(gx, gy).max()), 3), "correction": note}


def study(path):
    T = np.load(path) if path.endswith(".npy") else np.loadtxt(path, delimiter=",")
    r = study_matrix(T)
    r["not_computed"] = ["vendor radiometric formats", "atmospheric transmission", "band-limited radiance", "standards-based severity classes"]
    return r
