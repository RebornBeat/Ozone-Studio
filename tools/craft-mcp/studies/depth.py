"""Depth-map study — what depth-sensing guides teach a person to check, measured from a depth matrix in METRES (CSV or .npy; 0 / NaN = invalid; numpy).
Sources (web, 2026-11-18; Intel RealSense depth post-processing, Basler depth control, Luxonis stereo-depth config, DXOMARK 3D-camera report, Cursa depth-sensing options, two USPTO hole-filling patents): invalid / zero pixels are UNKNOWN,
not far away — fill only small holes, keep large holes unknown; depth discontinuities at object edges create artifacts (mixed 'flying pixels'); for triangulation sensors depth noise grows with the SQUARE of distance; Z = f B / d for a
rectified pair (f in pixels, B in metres, d disparity in pixels), so doubling the baseline roughly halves depth error at a given distance; a limited disparity search range limits how close the sensor can see; spatial noise is measured as the
deviation from a best-fit plane over a region. The searches did NOT cover RANSAC plane fitting: the robust plane fit below is this project's method (deterministic 3-point RANSAC + least-squares refit), labelled as such.
Measured: shape, invalid share (0 or NaN), range of valid depth, discontinuity share (valid pixels whose neighbour differs by more than 5 % of the local depth), robust plane fit z = a u + b v + c over valid pixels (slopes in m per pixel, RMS
residual), noise-vs-distance (residual std in the nearest / middle / farthest third of the valid depths), helper depth_error_from_disparity(f, B, Z, dd) = Z^2 dd / (f B).
NOT computed: hole filling quality, flying-pixel removal, sensor-specific calibration, intrinsics-based metric normals, temporal noise."""
import math
import numpy as np


def depth_error_from_disparity(f_px, baseline_m, z_m, dd_px=1.0):
    return z_m * z_m * dd_px / (f_px * baseline_m)


def plane_fit(Z, seed=0, iters=200):
    H, W = Z.shape; v, u = np.mgrid[0:H, 0:W]; m = np.isfinite(Z) & (Z > 0)
    U, V, D = u[m].astype(float), v[m].astype(float), Z[m]
    if D.size < 10: return None
    rng = np.random.default_rng(seed); best = None; A = np.stack([U, V, np.ones_like(U)], 1)
    sig = float(np.median(np.abs(D - np.median(D)))) * 1.4826 + 1e-6
    for _ in range(iters):
        i = rng.choice(D.size, 3, replace=False)
        try: p = np.linalg.solve(A[i], D[i])
        except np.linalg.LinAlgError: continue
        inl = np.abs(A @ p - D) < 3 * max(sig * 0.2, 1e-3)
        if best is None or inl.sum() > best.sum(): best = inl
    p, *_ = np.linalg.lstsq(A[best], D[best], rcond=None)
    res = A @ p - D
    return {"slope_u_m_per_px": round(float(p[0]), 6), "slope_v_m_per_px": round(float(p[1]), 6), "offset_m": round(float(p[2]), 4), "rms_residual_m": round(float(np.sqrt(np.mean(res[best] ** 2))), 5), "inlier_share": round(float(best.mean()), 3)}, (m, res)


def local_noise_sigma(Z, valid):
    """Structure-independent noise estimate (Immerkaer 1996: sigma = sqrt(pi/2) * mean|I * N| / 6 with the Laplacian-difference kernel N), over pixels whose whole 3x3 neighbourhood is valid and free of
    depth jumps. REAL-DATA ADDITION (Middlebury 'teddy' ground truth, 2026-11-18): the plane-fit residual that this study called "noise vs distance" is SCENE STRUCTURE in a real scene (it read 4.6-6.0 on a
    ground-truth map that has no noise at all); this estimator ignores smooth structure."""
    N = np.array([[1, -2, 1], [-2, 4, -2], [1, -2, 1]], float)
    H, W = Z.shape
    if H < 5 or W < 5: return None
    Zf = np.where(valid, Z, 0.0); acc = np.zeros((H - 2, W - 2)); ok = np.ones((H - 2, W - 2), bool); jump = np.zeros((H - 2, W - 2), bool)
    for i in range(3):
        for j in range(3):
            sl = (slice(i, H - 2 + i), slice(j, W - 2 + j))
            acc += N[i, j] * Zf[sl]; ok &= valid[sl]
            jump |= np.abs(Zf[sl] - Zf[1:H - 1, 1:W - 1]) > 0.05 * np.maximum(Zf[1:H - 1, 1:W - 1], 1e-9)
    m = ok & ~jump
    if m.sum() < 100: return None
    return float(math.sqrt(math.pi / 2) * np.abs(acc[m]).mean() / 6.0), int(m.sum())


def study_depth(Z):
    Z = np.array(Z, float); valid = np.isfinite(Z) & (Z > 0)
    out = {"shape": list(Z.shape), "invalid_share": round(float(1 - valid.mean()), 4)}
    if not valid.any(): return out
    d = Z[valid]; out["valid_range_m"] = [round(float(d.min()), 3), round(float(d.max()), 3)]
    big = 0; tot = 0
    for ax in (0, 1):
        a = np.moveaxis(Z, ax, 0); va = np.moveaxis(valid, ax, 0)
        both = va[1:] & va[:-1]; diff = np.abs(a[1:] - a[:-1])
        big += int(((diff > 0.05 * np.minimum(a[1:], a[:-1]).clip(1e-6)) & both).sum()); tot += int(both.sum())
    out["discontinuity_share"] = round(big / max(tot, 1), 4)
    ln = local_noise_sigma(Z, valid)
    if ln: out["local_noise_std"] = {"sigma_depth_units": round(ln[0], 5), "pixels_used": ln[1], "method": "Immerkaer 1996 Laplacian estimator on 3x3-valid, jump-free pixels"}
    pf = plane_fit(Z)
    if pf:
        out["plane_fit"], (m, res) = pf
        z = Z[m]; q = np.quantile(z, [1 / 3, 2 / 3]); parts = {"near": z <= q[0], "middle": (z > q[0]) & (z <= q[1]), "far": z > q[1]}
        out["noise_vs_distance_residual_std_m"] = {k: round(float(res[s].std()), 5) for k, s in parts.items() if s.sum() > 5}
        out["noise_vs_distance_note"] = "residual std to ONE plane: sensor noise only for a flat target; in a real scene with objects it is scene structure (see local_noise_std)"
    return out


def study(path):
    Z = np.load(path) if path.endswith(".npy") else np.loadtxt(path, delimiter=",")
    r = study_depth(Z)
    r["not_computed"] = ["hole-filling quality", "flying-pixel removal", "sensor-specific calibration", "intrinsics-based metric normals", "temporal noise"]
    return r
