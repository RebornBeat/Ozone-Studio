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


def study_cube(cube, wl=None, gt=None, class_names=None):
    cube = np.asarray(cube, float); R, C, B = cube.shape
    has_wl = wl is not None
    wl = np.asarray(wl, float) if has_wl else np.arange(B, dtype=float)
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
    mean = X.mean(0); ang = np.array([sam(x, mean) for x in X])
    # REAL-DATA FIX (AVIRIS Indian Pines, 2026-11-18): the real cube has NO wavelength list (very common), and the study crashed with a KeyError. Without wavelengths every
    # wavelength-dependent result (range, spacing, NDVI) is reported ABSENT with the reason; nothing is assumed or invented.
    if has_wl:
        ir, inn = int(np.argmin(abs(wl - 670))), int(np.argmin(abs(wl - 800)))
        nd = (X[:, inn] - X[:, ir]) / (X[:, inn] + X[:, ir] + 1e-12)
        spectral = {"wavelength_range_nm": [float(wl.min()), float(wl.max())], "median_band_spacing_nm": round(float(np.median(np.diff(wl))), 2),
                    "ndvi": {"bands_nm": [float(wl[ir]), float(wl[inn])], "mean": round(float(nd.mean()), 4), "min": round(float(nd.min()), 4), "max": round(float(nd.max()), 4)}}
    else:
        spectral = {"wavelengths": "absent — no wavelength list in the file: range, spacing and NDVI are NOT computed", "ndvi": None}
    cls = class_separability(X, gt, class_names, R, C) if gt is not None else None
    return {**({"class_separability": cls} if cls else {}), "shape": [R, C, B], **spectral, "noisy_band_indices": noisy,
            "mean_adjacent_band_correlation": round(float(np.mean(corr)), 4), "pca_components_for_99pct_variance": int(np.searchsorted(cum, 0.99) + 1),
            "sam_to_mean_spectrum_deg": {"mean": round(float(ang.mean()), 3), "max": round(float(ang.max()), 3)}}


def class_separability(X, gt, names, R, C):
    """REAL-DATA ADDITION: with ground-truth labels (0 = unlabelled), the class mean spectra and the spectral angle between every class pair say which classes a spectral method can separate.
    Literature expectation for Indian Pines (independent of this code): the corn / soybean tillage classes are the most confusable; woods, buildings and stone-steel-towers are distinct."""
    g = np.asarray(gt).reshape(-1)
    if g.size != X.shape[0]: return None
    ids = [int(i) for i in sorted(set(g.tolist())) if i > 0 and (g == i).sum() >= 5]
    if len(ids) < 2: return None
    means = {i: X[g == i].mean(0) for i in ids}
    name = lambda i: (names[i - 1] if names is not None and i - 1 < len(names) else f"class {i}")
    pairs = sorted(((sam(means[a], means[b]), a, b) for ai, a in enumerate(ids) for b in ids[ai + 1:]))
    within = {name(i): round(float(np.mean([sam(x, means[i]) for x in X[g == i][:300]])), 2) for i in ids}
    return {"classes": len(ids), "pixels_labelled": int((g > 0).sum()), "class_pixel_counts": {name(i): int((g == i).sum()) for i in ids},
            "most_similar_pairs_deg": [[name(a), name(b), round(d, 3)] for d, a, b in pairs[:5]], "most_different_pairs_deg": [[name(a), name(b), round(d, 3)] for d, a, b in pairs[-3:]],
            "mean_within_class_sam_deg": within}


def study(path):
    z = np.load(path)
    r = study_cube(z["cube"], z["wavelengths_nm"] if "wavelengths_nm" in z.files else None, z["gt"] if "gt" in z.files else None, [str(x) for x in z["class_names"]] if "class_names" in z.files else None)
    r["not_computed"] = ["atmospheric correction", "endmember extraction / unmixing", "classification", "band selection", "smile / keystone checks", "true reflectance validation"]
    return r
