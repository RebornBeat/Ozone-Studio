PURPOSE: capture of everything the single edit-only fork and the follow-up edits built on 2026-12-16 (NO build, NO test was run for any of it: the operator said no builds). Read with docs/EDITED_NOT_COMPILED_REGISTER_2026-12-15.md and docs/FORK_CALL_SITES_2026-12-16.md. The fork was stopped by the operator before its final report; this record was made from its diff and checked by reading.

## Built (EDITED, not compiled)
- Unread analysis fields added to the supplied-records lists: 3D, CAD, IMU, audio, depth, dna, haptic, network, video (the 99 -> fewer; the count must be re-measured with analysis_fields_vs_graph.py).
- math: ProofAnalysis axioms / theorems / definitions -> Axiom / Theorem / Definition nodes (Contains from the root), proof technique + keywords on the root, step References (call site 190, unjudged).
- haptic TorqueProfileNode (typed list `torque_profiles`); electromagnetic InterferenceSourceNode (typed `interference_sources`); kinematics COMTrajectoryNode (the series is ONE node).
- eeg HomologousTo (shared/electrodes.rs `homologue` + 2 tests, call site 191); video ObjectAppearance nodes + AppearsIn (192), track node carries every stated field.
- Readers (new files): sonar/kmall.rs, sonar/xtf.rs, sonar/segy.rs (wired by file extension in sonar Analyze, counted not decoded, gaps listed); depth/e57.rs (wired into depth Analyze: header, XML across page checksums, per-scan count and fields; point data not decoded); text/conll.rs (CoNLL / WNUT-17 gold reader: a CALIBRATION-side reader, declared but not part of a pipeline path: the text nominator calibration against WNUT17 is NOT done); kinematics/c3d.rs (wired: markers as Links, whole parameter list, residual<0 absent; tests include the Intel / DEC / SGI cross-encoding identity on the held Eb015 samples); geospatial/netcdf.rs (wired: replaces the "not implemented" refusal for NetCDF; classic CDF-1/2/5; netCDF-4 kept with the gap listed; `netcdf` field on GeoAnalysisResult carried as a record).
## Corrected
- sonar/kmall.rs test expectation: the first version claimed the first datagram time was 0x5cd9918c (2019-05-09), a hand-decoding slip; the real file gives 1557762443 s, consistent with the file's own name (0007_20190513_154724 = 1557762444 s). The reader was right; the expected value was wrong (found by the queue before the build was stopped).
## Review notes (read like a compiler, not compiled)
- sonar Analyze early-returns for .kmall / .xtf / .sgy / .segy sources: no prior handling of those extensions existed (grep), so nothing is displaced.
- kinematics `supplied` is now `let mut`; `center_of_mass_trajectory` is pushed whole (one record) because supplied_records makes one record per item of a list of objects.
## NOT built (and why)
- PD0 (ADCP) and scRNA readers: no held sample file; download through tools/security-mcp/download_check.mjs first (whole-file, size stated), then write against the real file.
- GeoTIFF (geospatial/dem.rs parse_geotiff) and BrainVision (eeg/brainvision.rs) already existed; the Analyzer export variant has a held file (Analyzer_nV_Export.vhdr) and needs a test, not a new reader.
- The implied-structure pass for modalities other than chemistry, relations beyond HomologousTo / AppearsIn, cross-modal steps A and C-E: not started by the fork (it stopped after the audits and the unread fields); continued below if the follow-up edits section lists them.
## To test when builds are allowed again
eeg BCI math sonar depth kinematics haptic video electromagnetic text 3D CAD IMU audio dna network geospatial (tools/calibration/rebuild_modalities.sh <crates>).
