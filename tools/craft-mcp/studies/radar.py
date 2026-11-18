"""Radar study — what radar-processing primers teach a person to compute, measured from FMCW chirp data (NPZ: iq [chirps x samples] complex, fc Hz, B Hz, Tc s, fs Hz; numpy).
Sources (web, 2026-11-18; course notes and reference pages — treat formulas as starting points): pytcl "Signal Processing Fundamentals", TU Berlin sci-python "Range-Doppler Processing", Georgia Tech
Richards "Fundamentals of Radar Signal Processing" (contents), encyclopedia.pub radar entries. They agree on: RANGE RESOLUTION = c/(2B) (matched filter; wider bandwidth = finer); DOPPLER = FFT across pulses/chirps
(slow time), the 2-D FFT gives the RANGE-DOPPLER MAP; coherent integration of M pulses gives 10 log10(M) dB; the radar range equation falls with R^-4; PRF sets unambiguous range R = c T/2 and velocity
v_max = lambda/(4 T_s) and fine Doppler resolution fights long unambiguous range; CFAR sets an adaptive threshold from local noise (cell-averaging: training cells around the cell under test, guard cells skipped).
Measured: specs from the parameters (range resolution, unambiguous range for the sampled spectrum, velocity resolution lambda/(2 M Tc), unambiguous velocity lambda/(4 Tc), integration gain) | range-Doppler map by a 2-D
FFT (Hann windows) | 2-D cell-averaging CFAR detections: range (c fb Tc / 2B), radial velocity (lambda fd / 2), peak-to-median power ratio.
NOT computed: the R^-4 link budget (needs transmit power / antenna / RCS), ordered-statistics CFAR, clutter / MTI filtering, angle estimation, range-Doppler coupling correction, tracking."""
import numpy as np

C = 299792458.0


def rd_map(iq):
    M, N = iq.shape
    w = np.outer(np.hanning(M), np.hanning(N))
    return np.fft.fftshift(np.fft.fft2(iq * w), axes=0)


def cfar2d(P, guard=2, train=8, pfa=1e-6):   # pfa 1e-6: at 1e-4 a 128x500 map is EXPECTED to give ~6.4 false alarms (found by testing: 7 appeared, all ~11 dB over the median)
    H, W = P.shape
    k = guard + train
    ntrain = (2 * k + 1) ** 2 - (2 * guard + 1) ** 2
    alpha = ntrain * (pfa ** (-1.0 / ntrain) - 1)
    Pp = np.pad(P, k, mode="wrap")
    I = np.pad(np.cumsum(np.cumsum(Pp, 0), 1), ((1, 0), (1, 0)))
    def wsum(h):
        # sum over the (2h+1)^2 window centred on each cell
        r0 = np.arange(H) + k - h; c0 = np.arange(W) + k - h
        r1 = r0 + 2 * h + 1; c1 = c0 + 2 * h + 1
        return I[np.ix_(r1, c1)] - I[np.ix_(r0, c1)] - I[np.ix_(r1, c0)] + I[np.ix_(r0, c0)]
    noise = (wsum(k) - wsum(guard)) / ntrain
    return P > alpha * noise, noise


def study_iq(iq, fc, B, Tc, fs):
    M, N = iq.shape
    lam = C / fc
    X = rd_map(iq)
    P = np.abs(X) ** 2
    det, noise = cfar2d(P)
    # local maxima among detections
    cells = []
    for m, n in zip(*np.nonzero(det)):
        nb = P[max(0, m - 1):m + 2, max(0, n - 1):n + 2]
        if P[m, n] >= nb.max(): cells.append((m, n))
    cells.sort(key=lambda c: -P[c])
    med = float(np.median(P)) or 1e-30
    dets = []
    for m, n in cells[:8]:
        nn = n if n <= N // 2 else n - N                      # negative beat frequencies fold (complex data: sign matters)
        fb = nn * fs / N; fd = (m - M // 2) / (M * Tc)
        dets.append({"range_m": round(float(C * fb * Tc / (2 * B)), 3), "velocity_m_s": round(float(lam * fd / 2), 3), "peak_to_median_db": round(float(10 * np.log10(P[m, n] / med)), 1)})
    return {"parameters": {"chirps": M, "samples_per_chirp": N, "wavelength_m": round(lam, 6), "cfar_pfa": 1e-6, "expected_false_alarms_per_map": round(1e-6 * M * N, 3)},
            "specs": {"range_resolution_m": round(C / (2 * B), 4), "max_range_in_sampled_spectrum_m": round(C * (fs / 2) * Tc / (2 * B), 2), "velocity_resolution_m_s": round(lam / (2 * M * Tc), 4),
                      "max_unambiguous_velocity_m_s": round(lam / (4 * Tc), 3), "coherent_integration_gain_db": round(float(10 * np.log10(M * N)), 1)},
            "detections": dets}


def study(path):
    z = np.load(path)
    r = study_iq(z["iq"], float(z["fc"]), float(z["B"]), float(z["Tc"]), float(z["fs"]))
    r["not_computed"] = ["R^-4 link budget (needs power / antenna / RCS)", "ordered-statistics CFAR", "clutter / MTI filtering", "angle estimation", "range-Doppler coupling correction", "tracking"]
    return r
