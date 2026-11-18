"""Hyperspectral study — what hyperspectral primers teach a person to check, measured from a cube (NPZ: cube [rows, cols, bands], wavelengths_nm [bands]; numpy).
Sources (web, 2026-11-18; MathWorks hyperspectral getting-started, ENVI tutorial, NV5/L3Harris whitepaper, Cranfield thesis, ISPRS 2015, Scribd lecture): hyperspectral = many narrow contiguous bands (multispectral ~5-10 broad ones); pixel
spectra are the key feature but are distorted by sensor noise, atmosphere and sensor effects; atmospheric correction comes first (flat-field, internal average reflectance, empirical line, QUAC); the SPECTRAL ANGLE MAPPER treats spectra as
vectors and uses the angle between them, so it ignores overall brightness; neighbouring bands are highly correlated (redundancy; band selection / orthogonal transforms against the 'curse of dimensionality'); noisy bands are removed before
analysis (the results did NOT give a general method). The results did NOT give the NDVI formula: (NIR - Red)/(NIR + Red) with Red ~ 670 nm, NIR ~ 800 nm is the standard definition used here, labelled as not source-confirmed.
Measured: bands, wavelength range, median band spacing, noisy-band indices (bands whose relative spatial Laplacian-residual std is more than 5 x the median band's — a project method, the sources gave none), mean adjacent-band correlation (redundancy), PCA components for 99 % of
the variance (effective dimensionality), NDVI (nearest bands to 670 / 800 nm) mean and range, SAM of every pixel to the scene-mean spectrum (mean and max angle, degrees); helper sam(a, b).
NOT computed: atmospheric correction, endmember extraction / unmixing, classification, band selection, smile / keystone checks, true reflectance validation."""
import math
import numpy as np


def sam(a, b):
    a, b = np.asarray(a, float), np.asarray(b, float)
    return math.degrees(math.acos(float(np.clip(a @ b / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-30), -1, 1))))


def study_cube(cube, wl):
    cube = np.asarray(cube, float); wl = np.asarray(wl, float); R, C, B = cube.shape
    X = cube.reshape(-1, B)
    # per-band SPATIAL noise: relative std of the Laplacian residual. (A spectral neighbour-average residual was the first idea but flags the NEIGHBOURS of a noisy band too — its average is contaminated.)
    lap = np.zeros(B)
    for b in range(B):
        im = cube[:, :, b]; res = im[1:-1, 1:-1] - 0.25 * (im[:-2, 1:-1] + im[2:, 1:-1] + im[1:-1, :-2] + im[1:-1, 2:])
        lap[b] = float(res.std()) / (abs(float(im.mean())) + 1e-12)
    med = float(np.median(lap)) + 1e-12
    noisy = [int(i) for i in np.nonzero(lap > 5 * med)[0]]
    Xc = X - X.mean(0); cov = np.cov(Xc.T); ev = np.sort(np.linalg.eigvalsh(cov))[::-1]; cum = np.cumsum(ev) / ev.sum()
    corr = [float(np.corrcoef(X[:, i], X[:, i + 1])[0, 1]) for i in range(B - 1) if X[:, i].std() > 0 and X[:, i + 1].std() > 0]
    ir, inn = int(np.argmin(abs(wl - 670))), int(np.argmin(abs(wl - 800)))
    nd = (X[:, inn] - X[:, ir]) / (X[:, inn] + X[:, ir] + 1e-12)
    mean = X.mean(0); ang = np.array([sam(x, mean) for x in X])
    return {"shape": [R, C, B], "wavelength_range_nm": [float(wl.min()), float(wl.max())], "median_band_spacing_nm": round(float(np.median(np.diff(wl))), 2), "noisy_band_indices": noisy,
            "mean_adjacent_band_correlation": round(float(np.mean(corr)), 4), "pca_components_for_99pct_variance": int(np.searchsorted(cum, 0.99) + 1),
            "ndvi": {"bands_nm": [float(wl[ir]), float(wl[inn])], "mean": round(float(nd.mean()), 4), "min": round(float(nd.min()), 4), "max": round(float(nd.max()), 4)},
            "sam_to_mean_spectrum_deg": {"mean": round(float(ang.mean()), 3), "max": round(float(ang.max()), 3)}}


def study(path):
    z = np.load(path); r = study_cube(z["cube"], z["wavelengths_nm"])
    r["not_computed"] = ["atmospheric correction", "endmember extraction / unmixing", "classification", "band selection", "smile / keystone checks", "true reflectance validation"]
    return r
