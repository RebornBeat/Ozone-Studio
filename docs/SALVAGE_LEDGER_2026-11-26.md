# Salvage ledger — the 51 unreachable bodies (2026-11-26)

**Context:** commit a175220 deleted 51 unreachable blocks whole (they sat behind the R-FAB honest early returns). The operator asked whether working parts went with the fabricated ones. They did, so the deletion was reverted (0c29a8b) and every block was READ. Each block has one verdict below.

**Verdict meanings:**
- **REVIVED / REBUILT:** real logic kept or ported into the live path.
- **SALVAGED (description):** the only real logic was the received-input description match. It is kept inside the honest error.
- **FABRICATED:** nothing real (literals, a path never written, a version bump without work). The honest refusal stays, and the body is not kept.
- **SUPERSEDED:** native code now does the job.

Git keeps every original body (a175220^).

| crate | line (at a175220) | lines | verdict | what it held / where it went |
|---|---|---|---|---|
| 3D | 2653 | 23 | FABRICATED | records a PhysicsCache node "Simulation ran" without simulating — nothing real to port; honest refusal kept |
| 3D | 2680 | 5 | FABRICATED | returns frame counts for a bake that never ran |
| BCI | 1858 | 30 | SALVAGED (description) | input-description match kept in the error; fixed electrode/sample-rate defaults (64 / 1000 / 250) dropped |
| BCI | 2332 | 68 | SALVAGED (rebuilt) | label collection, kappa, confusion-matrix scaffold kept; invented accuracy / error spread / importances replaced by a REAL leave-one-out diagonal LDA |
| BCI | 2628 | 16 | FABRICATED | returned a /tmp path that was never written; nothing to port |
| CAD | 1882 | 22 | SUPERSEDED | format-name mapping only; CAD Analyze now routes STEP / IGES / FCStd / .brp(BREP/OCC) to native readers |
| IMU | 2010 | 35 | SALVAGED (description) | description kept; invented sample rates (100 / 200 Hz) dropped |
| IMU | 2762 | 14 | FABRICATED | export path never written |
| biology | 2056 | 30 | SALVAGED (description) | description kept |
| biology | 2233 | 8 | FABRICATED | version bump labelled "regulatory network built" with nothing built |
| biology | 2396 | 15 | FABRICATED | export path never written |
| control | 2280 | 21 | SALVAGED (description) | description kept |
| control | 3007 | 23 | REVIVED | was already honest (JSON export with real errors, other formats refused) — early return removed |
| depth | 1625 | 21 | SALVAGED (description) | description kept |
| depth | 1680 | 16 | FABRICATED | mesh with literal zero counts and claimed watertightness |
| depth | 1700 | 8 | FABRICATED | version bump labelled "fused N frames" |
| depth | 1718 | 13 | REVIVED (rebuilt) | graph loading + centroid collection kept; the stub ICP (identity + 5 mm placeholder) replaced by REAL point-to-point ICP (Horn quaternion, measured RMSE) |
| depth | 1735 | 8 | FABRICATED | version bump labelled "normals computed" |
| depth | 1916 | 15 | FABRICATED | export path never written |
| eeg | 1076 | 127 | FABRICATED | three hard-coded channels with quality 0.95 / 0.92 / 0.98, invented events / bands / artefacts; real EEG work is the native Measure + EEGLAB reader |
| eeg | 1210 | 33 | FABRICATED | events at fixed 10 s spacing, amplitude 50, frequency 10 |
| eeg | 1321 | 33 | FABRICATED | band powers from clock-nanosecond noise |
| eeg | 1361 | 54 | FABRICATED | connectivity matrix from clock noise |
| eeg | 1421 | 51 | FABRICATED | 600-epoch modulo-pattern hypnogram |
| eeg | 1511 | 36 | FABRICATED | zero ERP waveforms with literal N100 / P300 peaks |
| electromagnetic | 1546 | 20 | SALVAGED (description) | description kept |
| electromagnetic | 2121 | 25 | FABRICATED | export (already returned failure); nothing to port |
| geospatial | 1856 | 26 | SALVAGED (description) | description kept; claimed CRS "EPSG:4326" dropped |
| geospatial | 2123 | 8 | FABRICATED | "transform" relabelled the CRS without transforming — a real native transform is an open EDIT |
| geospatial | 2315 | 13 | FABRICATED | export path never written |
| haptic | 2062 | 24 | SALVAGED (description) | description kept; fixed 1000 Hz sample rate dropped |
| haptic | 2356 | 4 | FABRICATED | export path never written |
| hyperspectral | 2052 | 56 | SALVAGED (description) | description kept; invented defaults (100 bands, 400–2500 nm, wavelength grid) dropped — real cube reading is ReadEnviCube / ReadMatCube |
| hyperspectral | 2442 | 5 | FABRICATED | export path never written |
| kinematics | 2747 | 13 | FABRICATED | "imported from CAD" analysis declaring every joint actuated with nothing read |
| kinematics | 2764 | 10 | FABRICATED | "imported from 3D armature" with nothing read |
| kinematics | 2778 | 6 | FABRICATED | export path never written |
| network | 1886 | 29 | SALVAGED (description) | description kept |
| network | 2043 | 15 | FABRICATED | "discovered hosts" = the requested target list echoed back |
| network | 2062 | 9 | FABRICATED | pcap "analysis" with nothing read |
| network | 2510 | 72 | REVIVED (fixed) | REAL CSV / DOT / D3 / Cytoscape writers revived; write errors now fail; GraphML / GEXF / GeoJSON written for real; capture formats refused by name; full labels |
| proteomics | 2194 | 17 | SALVAGED (description) + ROUTED | description kept; Analyze now reads PDB / mmCIF / AlphaFold / FASTA natively (structure.rs wired) |
| proteomics | 2321 | 26 | REBUILT | length-ratio identity replaced by native all-pairs Needleman–Wunsch (structure.rs, any length) |
| proteomics | 2351 | 15 | FABRICATED | TM-score 0.85 / RMSD 1.4 / 200 residues literals — structural alignment is an open EDIT (structure.rs has the CA coordinates) |
| proteomics | 2494 | 14 | FABRICATED | export path never written |
| radar | 2203 | 59 | SALVAGED (description) | description kept; real processing = RangeDopplerCfar (real.rs, now wired) |
| radar | 2746 | 7 | FABRICATED | export (already returned an error) |
| sonar | 1723 | 29 | SALVAGED (description) | description kept |
| sonar | 2011 | 4 | FABRICATED | export path never written |
| thermal | 1651 | 24 | SALVAGED (description) | description kept |
| thermal | 1924 | 14 | FABRICATED | export path never written |

## Unwired work found during the review (not part of the 51)
- **proteomics/structure.rs** was written but never declared as a module, so it never compiled or ran. It is now wired. Its caps were removed: contacts are found with a cell grid; every model is read; notes are uncapped; the 3000-residue NW refusal is replaced by a Hirschberg path.
- **5 × real.rs** (IMU FuseOrientation, haptic ComputeContactFrame, hyperspectral ReadEnviCube / ComputeCubeIndex, radar RangeDopplerCfar, thermal ComputeGridRegions) were written in c5af961 and never declared. Crate messages pointed users to them. All are now wired, and their caps were removed: IMU decimation and path; hyperspectral RX bands and hits; radar detections; thermal regions.
- **18 bare-action crates** read only `--input`. The autotool geo / protein / 3D callers sent `{action}` on stdin, so those native paths could never have run. The crates now accept both forms.
- **kinematics AnalyzeChain** returned an EMPTY success for every linked URDF / MJCF / BVH / C3D / OSIM file. URDF is now read natively (urdf.rs). The other formats get an honest "not read yet".
- **CAD:** a plain .brp file (BREP / OCC) got a refusal although the native BRep reader existed (it was reachable only inside .FCStd). It is now routed.

## Other removals this session (all checked)
- **sonar/real.rs, electromagnetic/real.rs:** zero bytes since their first commit (4af0752). Nothing was lost.
- **nominate_chem_similar.py:** replaced by nominate_similar.py, which is a superset (chemistry is the same path).
- **DNA annotate_sequence / predict_structure bodies (75c7d2f):** an example gene, "MXXX...", `vec![0.8; 21]`, a literal domain. Re-read: fully canned, with no computation and nothing to port.
- **Confidence-field removals** (DNA, chemistry, image, consciousness ×4): the values were constants or copies of constants. The measured variant QUAL was kept as `qual`.
- **BCI cognitive composites:** invented weights removed. The published indices are kept as raw values.
