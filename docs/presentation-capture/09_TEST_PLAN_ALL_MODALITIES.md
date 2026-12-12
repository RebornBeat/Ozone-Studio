# 09 — Findings and test plan for all modalities (2026-12-12)

Status: CAPTURE ONLY (lives in `docs/presentation-capture/`). Nothing here has been run. No file in the repo was changed, nothing was installed, nothing was built.
Written by Claude Code from a read-only review of the repo and of Z.ai's session transcripts
(`~/.zcode/cli/rollout/model-io-sess_058ef844-….jsonl`). Oracle names come from general knowledge and are UNVERIFIED
until each is checked against its own documentation or a web search.

## 1. What was found (all findings, in one place)

### 1.1 How Z.ai validated so far (measured from its transcript, today's session, 211 tool calls)
- Edit 87, Bash 84, Read 30, TodoWrite 5, Write 3, WebFetch 2.
- Real `cargo test` / `check` / `build`: 0. `rustfmt --check` (syntax only): 14.
- Biopython was looked for and was NOT installed. Its `MeltingTemp.py` was read through WebFetch (a model-summarised fetch, not raw bytes).
  The 1000× strand-concentration slip and the self-complementary term were found by reading, and the corrected test values are hand-derived.
- Every commit says "EDITED, not compiled, not tested". Last binaries: 2026-12-01. About 50+ commits are in no binary.
- "REAL" in the register therefore means "read and believed", not "run".

### 1.2 Defects its own reviews caught (proof that reading alone leaves bugs)
dna: Tm concentration 1000× too high; self-complementary term wrong; coordinate convention silently changed; a test forgot both strands.
control: Nyquist encirclement sign reversed (stable loop called unstable and the reverse); stored-loop reader looked for the edge in the wrong direction; use-after-move.
biology: permutation-test expectations wrong by arithmetic (tie at 2/3); struct fields not optional as its comment said.
network: "deduplicated" list only sorted; Yen search rebuilt candidates each round; old all-paths search deleted instead of superseded.
IMU: three test assertions would have failed (filter series 39.375 → 42.1875 → 43.59375).
text: a test looked up "spam" but the stored term is "Spam"; two comments had wrong offsets.
CAD/3D/thermal: a lifetime compile error; invented reflectance; NaN classified; sRGB averaged as linear; guard that could never fire.
hyperspectral (in progress): tuple `.is_finite()` compile error in `dos_fits`; absolute 1e-12 pivot tolerance; 0.0 placeholder for unscored pixels;
CBAD implemented as "cosine to local mean" (not Carlotto's algorithm); unmixing returned a spectral-angle proxy under the name FCLS.

### 1.3 What the register still holds (86 rows; 39 INVENTED, 2 ECHO, 1 DROPPED, 8 CANNED, 36 REAL at f9610cb)
Open step 1 (reviewed in code, not run): hyperspectral DetectAnomalies / AtmosphericCorrection / UnmixPixel.
Open step 2 (hooks): OnGraphCreated state-only in all 18 typed pipelines; OnCrossModalityLink note-only in 17; AGIActivity constant false in 18; control OnInferRelationships unvalidated.
Open step 3 (invented-input rows, ~42): BCI 3, CAD 2, IMU 4, EM 4, geospatial 1, haptic 3, hyperspectral 1, kinematics 8, network 1, radar 1, sonar 3, sound 5, thermal 3, code 1, math 1, text 1.
Never in the register but needing a test row: audio, chemistry, image, video, uidocument, proteomics, 3D (0 existing tests), CAD/kinematics/sonar/sound/radar (1–2 tests each).

### 1.4 Things I got wrong or left out
- I called the review "on track" before checking that nothing was run; the verdict is: on track in method, not yet in verification.
- My first answer on hyperspectral guessed the "naming" finding; the real one is the FCLS-named proxy and the CBAD meaning.
- I did not audit the subagent transcript (`model-io-sess_subagent_agent_…`).
- I proposed a pip venv with scipy/biopython/control; the operator declined installs. Oracles below are therefore not yet runnable here.

## 2. Hard limits for every test (the operator's rules)
- No large databases or datasets. Only: synthetic fixtures generated in the test, tiny public vectors (a few KB) quoted in a source comment, and files already in `~/ozone-data/real` (read only).
- Disk: 13 GB free of 233 GB (95% used) at 2026-12-12 08:55. Repo `target/` is already 28 GB. No new target directories without measuring first.
- Memory: 7.6 GB machine, about 2.8 GB available while Z.ai and Claude Code run. `tools/build_guarded.sh` needs 4096 MB free and caps the build at 3500 MB: it will REFUSE now. Do not bypass it (a -j3 check once OOM-killed a session).
- Builds: one crate at a time, `-j1`, `build_guarded.sh`; not while Z.ai is mid-edit on the same crate.
- No `pkill -f` of own text, no scripting with the internal token, downloads only via quarantine/`download_check`.
- Every expected number must come from an independent oracle or a quoted published table, never from the code under test and never hand-derived without a second check.

## 3. Test levels (use the repo's own ladder)
EDITED → BUILT (`cargo test --no-run`) → UNIT-TESTED (cargo test) → ORACLE-CHECKED (expected values from an independent library) → LIVE (host run through MCP) → REAL-DATA (a real file from `~/ozone-data/real`).
A register row may say REAL only at ORACLE-CHECKED or above; below that it says READ.

## 4. Test plan per modality
Format: modality — arms to cover — oracle — fixture (size) — pass rule. "Oracle" is an independent implementation; "table" is a published constant table to be quoted with citation.

### Biology and medicine
- dna — AnalyzeSequence, FindMotifs, ORFs, GC skew, Tm. Oracle: Biopython `Seq`, `gc_fraction`, `MeltingTemp.Tm_NN/Tm_GC` (defaults: DNA_NN3, Na=50 mM, dnac1=dnac2=25 nM, selfcomp explicit). Fixture: 10 sequences ≤ 100 nt incl. one self-complementary and one >60 nt. Pass: |ΔTm| < 0.05 °C; motif coordinates identical (1-based inclusive).
- proteomics — mass, pI, structure alignment (refuses), interaction arms. Oracle: Biopython `ProtParam`/`SeqUtils`. Fixture: 5 peptides. Pass: mass within 0.01 Da.
- biology — AnalyzeSpatialTranscriptomics (Moran's I, Gi*, permutation), CellTypesByTissue, PathwayEnrichment. Oracle: `libpysal`/`esda` Moran, or NumPy with Cliff–Ord variance; hypergeometric from SciPy. Fixture: 5-spot and 25-spot grids. Pass: I, z within 1e-6; permutation p within Monte-Carlo tolerance with fixed seed documented.
- chemistry — formula/mass/SMILES parse. Oracle: RDKit (or a table of 10 molecules quoted from PubChem). Pass: exact mass within 1e-4.
- eeg — ExtractEpochs, bands, ERP, sleep stage (refuses). Oracle: MNE-Python `Epochs`, `psd_array_welch`. Fixture: 10 s × 4 ch synthetic, plus one tiny EDF written by the test. Pass: epoch count/baseline mean identical; band power within 1%.
- BCI — P300, SSVEP, motor imagery, commands. Oracle: scipy.signal + sklearn LDA on synthetic planted signals; for SSVEP, CCA from sklearn. Pass: planted frequency/epoch recovered.

### Signals, sound and vision
- audio / sound — duration, spectrum, species/event detection. Oracle: librosa/scipy for STFT and RMS; planted tones. Fixture: 1 s synthetic WAV written by the test. Real data: own `~/ozone-data/real` speech clips (read only). Pass: peak bin equals planted frequency.
- image — dimensions, histogram, edges. Oracle: Pillow/OpenCV/scikit-image on a 64×64 synthetic image. Pass: exact histogram; Sobel within 1e-5.
- video — frame count, motion. Oracle: OpenCV on a 10-frame synthetic clip.
- depth — ExtractPlanes (RANSAC/Jacobi), DetectChanges, ClassifyClusters. Oracle: Open3D or NumPy SVD plane fit on synthetic planes with noise. Pass: normal angle error < 1°, inlier count within 1%.
- thermal — FuseWithVisible, anomalies, emissivity, heat flux. Oracle: NumPy robust z; Stefan–Boltzmann closed form. Fixture: 32×32 synthetic. Real: TIDS (already on disk, read only).
- hyperspectral — UnmixPixel (NCLS/FCLS/SBL), DetectAnomalies (RX, kernel RX, local RX, CBAD), AtmosphericCorrection (DOS, QUAC, empirical line), MapChemistry. Oracles: SPy `spectral.rx`, `pysptools` (if installable), `scipy.optimize.nnls` for NCLS, own cvxpy-free FCLS check by KKT conditions, NumPy cov/inv for the Mahalanobis fit, authors' MATLAB code for VCA (read only). Fixtures: synthetic 32×32×20 cube with 3 known endmembers (pure pixels present) plus one planted anomaly. Pass: VCA recovers endmembers up to permutation (SAD < 1e-6 noiseless); FCLS abundances ≥ 0, sum to 1, match oracle within 1e-6; planted pixel ranks first for RX/CBAD; QUAC gains documented against Bernstein 2012 equations.
- radar, sonar, electromagnetic — range/Doppler, bathymetry, propagation, DoA, coverage. Oracle: closed forms (radar equation, Friis, free-space path loss) and SciPy FFT; 60 GHz radar dataset (on disk, CC BY 4.0) for heart/respiration rate against its finger reference. Pass: rate within 2 bpm of reference.

### Motion and making
- IMU — EstimateJointAngle, RunAHRS, events, calibration. Oracle: `ahrs` or Madgwick reference equations; UCI HAR (on disk) for activity classes. Pass: planted 45° step converges to the bisector series; no angle before first gravity fix.
- kinematics — FK/IK/Jacobian/singularities/workspace/trajectory/gait (8 invented rows). Oracle: `roboticstoolbox-python` or closed-form 2-link/3-link arm; Pass: FK equals closed form to 1e-9; Jacobian equals numerical derivative; IK round-trips.
- control — AnalyzeStability (Routh, Nyquist, margins, Lyapunov). Oracle: `python-control` (`pole`, `margin`, `nyquist` encirclements) and SciPy `roots`. Fixtures: L = 8/((s−1)(s+2)(s+3)) closed loop stable, K=20 unstable, plus (s²+1)² and s³+s²+s+1 special cases. Pass: Z = N + P agrees with pole count.
- CAD — EvaluateFeature, SolveConstraints, mass properties, BOM, tolerance stack. Oracle: closed-form volumes/inertia for box/cylinder; RSS and worst-case stack by hand-verifiable formulas from a standard (ASME Y14.5 stack-up examples). Pass: exact within 1e-9.
- 3D — FusePointCloud, AnalyzeMaterials (glTF metallic-roughness), spatial relations. Oracle: glTF 2.0 spec formulas (F0 = 0.04 dielectric), NumPy box tests. Currently 0 tests: add before anything else.
- network — PathAnalysis (Yen k-shortest, all-paths), segmentation. Oracle: NetworkX `shortest_simple_paths`, `all_simple_paths` (already installed on the machine). Fixture: 4-path graph that exposed the earlier defect. Pass: identical path sets and order.
- geospatial — GeoTIFF reader, route, adjacency. Oracle: GDAL/rasterio on a 16×16 GeoTIFF the test writes; route with NetworkX Dijkstra. Pass: identical.

### Language and knowledge
- text — ExtractKeywords, ExtractEntities, chunking. Oracle: tokenisation/tf-idf by scikit-learn `TfidfVectorizer` with natural-log idf (note sklearn smooths: compare the formula, not the library default). Pass: offsets equal `str.find` positions.
- code — AST/call graph, conflict checks. Oracle: `tree-sitter` or Python `ast` on three tiny files.
- math — ParseExpression, VerifyStep, scope tree. Oracle: SymPy equivalence checks. Pass: VerifyStep agrees with `simplify(a-b)==0` on 20 cases.
- uidocument — structure extraction. Oracle: a tiny PDF/HTML written by the test, compared with `pdftotext`/BeautifulSoup. Currently 0 tests.
- haptic — texture, slip, force/torque, vibration, contact geometry. Oracle: closed forms (RMS, FFT peak, second moments by NumPy). Pass: 1e-9.

## 5. Cross-cutting tests (every modality)
1. Compile gate: `cargo test --no-run` per crate with the guard, in order of risk: hyperspectral, control, dna, biology, network, IMU, depth, eeg, text, then CAD, 3D, thermal.
2. Honest-absent: every arm with a missing input returns an error or `None`, never `0.0`, `true` or an echo (grep the register's INVENTED/ECHO/CANNED families).
3. NaN/∞ inputs: each numeric arm classifies nothing from a non-finite value.
4. Hook family (BUILD 2d): OnGraphCreated enriches or says it did not; OnCrossModalityLink writes an edge or says it wrote only a note; AGIActivity reads the graph record.
5. Round trip: CreateGraph → save → load → query returns the same nodes (per crate, synthetic file).
6. Cross-modal rules: the seven rules in `crosslink.mjs` nominate only; the judged yes/no decides; test one positive and one negative pair per rule.
7. Real-data pass (REAL-DATA level): one file per modality from `~/ozone-data/real`, run through the host with the guard, output compared with the oracle's value on the same file.

## 6. What this plan misses (stated, not hidden)
- No oracle can be run yet: no Python libraries beyond NumPy-free stdlib and NetworkX are installed, and installs were declined.
- Oracle versions and some library names (e.g. `pysptools` maintenance state, `libpysal` APIs) are from memory and unverified.
- Step-3 rows (~42) have no implementation yet, so only their honest-refusal test can exist today.
- Modalities that do not exist (the 16 in file 03, NX-01..16) have no tests by definition.
- The subagent transcript was not audited.
- Memory and disk limits may make a full build of 28 crates impossible on this machine in one session; plan for crate-by-crate runs and check `df` before each.

## 7. Order of work when the operator allows it
1. Free memory (close other apps) so the guard passes; confirm `df -h` ≥ 8 GB free.
2. Compile gate on hyperspectral (committed state), then the nine reviewed crates.
3. Run the existing unit tests; record failures as findings, do not edit tests to pass.
4. Add oracle fixtures (tiny JSON next to each crate's tests) generated once by the oracle libraries on a machine that has them.
5. Relabel register rows READ / UNIT-TESTED / ORACLE-CHECKED / REAL-DATA.
6. Only ORACLE-CHECKED or higher arms go into the presentation scenes (file 08).
