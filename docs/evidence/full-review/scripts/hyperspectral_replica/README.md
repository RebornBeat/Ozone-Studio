# Hyperspectral replica — 2026-12-12

Four Python scripts written during the review of the three hyperspectral arms of BUILD 2c part 2
(`assets/pipelines/modalities/hyperspectral/main.rs`: `DetectAnomalies`, `AtmosphericCorrection`,
`UnmixPixel`). They re-compute, in float64 with the standard library only, the formulas as they
were being written in Rust, so that the tests' expected numbers had a second arithmetic.

**They are not an independent reference.** A replica of the same formulas, written by the same
agent, shares the formula and can share a mistake in it. This one found hand-arithmetic slips,
wrong test expectations and three defects in the eigensolver; it cannot find a formula that is
itself wrong. The independent references for these arms are named in
`docs/presentation-capture/09_TEST_PLAN_ALL_MODALITIES.md` (SPy, pysptools, NumPy). None of them
had been run when this folder was made, and none of the Rust tests had been compiled or run.

Run from the repository root (the `-I` is this folder's rule — see `../README.md`):

    python3 -I docs/evidence/full-review/scripts/hyperspectral_replica/<name>.py

| script | what it computes | its kept output |
|---|---|---|
| `hs_replica_1_rx_kernel_cbad.py` | RX on the 2×2×2 test cube (also scaled by 1e-18); the singular-covariance cube; the centred kernel RX on [0], [1], [2], [50] and on [0], [1], [2]; k-means and the per-cluster Mahalanobis scores of the CBAD test scene; a first local RX | `hs_replica_1_rx_kernel_cbad.out.txt` |
| `hs_replica_2_eigensolver_vca_nfindr.py` | VCA on a two-material and a three-material scene (both projection branches, three seeds); N-FINDR volumes; a determinant; the QUAC gain of the 2-pixel scene; a 4500 K black body on five wavelengths; the empirical line at large radiance | `hs_replica_2_eigensolver_vca_nfindr.out.txt` |
| `hs_replica_3_local_rx_and_solvers.py` | local RX with the real window; the old raw-sum empirical-line determinant on f32-exact large radiance; NMF and the sparse-Bayesian fixed point; the QUAC gain with an f32-exact library; UCLS, NCLS and FCLS on G = [[1, 1]] | `hs_replica_3_local_rx_and_solvers.out.txt` |
| `hs_replica_4_quac_planck_empirical_line.py` | the old and the centred empirical-line formula on tiny radiance, on radiance with no spread, one f32 step apart, and on random target sets | `hs_replica_4_quac_planck_empirical_line.out.txt` |

The `.out.txt` files are the outputs of one run, made 2026-12-12 at 19:53 AST from the repository
root, kept as printed — including the lines that show the review correcting itself:

- **Script 1, first local-RX block** — the replica's own error, not the Rust's: it scored four
  pixels 1/3. With the real window, pixels 0, 3 and 4 have a constant neighbourhood and are
  unscored, pixel 1 scores 0.5 and pixel 2 scores 1/3. Script 3 has the real window.
- **Script 1, the "hand" lines under CBAD** — the hand arithmetic the review started from, with a
  cluster mean of (1.6, 1.6), printed beside the replica's (1.4, 1.4). The hand value was wrong;
  the test in the file carries the replica's (the outlier scores 5.184/1.336).
- **Script 3, `old gain 0.010000000086923441 new gain None`** — the spread test the Rust had at
  that hour (`sxx > 1e-12·scale²·n`) refused three targets one f32 step apart at 1e8. It was
  relaxed to `(1e-12)²·scale²·n` the same hour; script 4's `new_gain` has the relaxed test.
- **Script 2 stops with a `ZeroDivisionError`** — its last line divides by the old raw-sum
  determinant, which is exactly 0 for the float64 pair [1e8, 1e8 + 1]. The statements that follow
  that line in this script never ran; the measurement was moved into script 4.
- **Script 4** — with f32-representable inputs the old formula refused none of the 162,013 random
  sets on which both formulas computed (its worst relative error 1.2e-8, the centred form's
  1.1e-16), and it refused tiny radiance (true gain 2e8). So what the centred form adds is being
  scale-free, not accuracy on large radiance.

These files are kept as they were run and are not maintained to match the Rust. Once the crate's
tests compile and run, their results — not these — are the evidence for the three register rows.
