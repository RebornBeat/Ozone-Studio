# Downloads still needed, by open item (2026-12-14)
All through tools/security-mcp/download_check.mjs (zip members: tools/calibration/fetch_zip_members.py); check with tools/calibration/audit_data.py. Never choose samples by size; no time limits. Disk free at writing: about 14 GB.
"have" = already in ~/ozone-data/real. A source named without "verified" has not been checked to exist.

| needed for | what | where to look | state |
|---|---|---|---|
| whistle tracker | more WHOLE annotated minutes (non-empty contour files) | Zenodo 15681697 (verified) + annotation repo gitlab.lis-lab.fr/loic.lehnhoff (verified) | one whole minute held (SCW1807, 57 whistles); more annotation files to fetch |
| sound detector, identification | labelled biotic / abiotic events per class | Xeno-canto, FSD50K, ESC-50 | not fetched |
| radar | 90°, offset, walking, two-person recordings | the radar Zenodo record in real/radar/README.md (verified) | S1-R04, R07, R10, R16, S2-R02 held, not analysed |
| sonar, other formats | XTF, Kongsberg .all/.kmall, s7k, SEG-Y sub-bottom, ADCP | open survey archives, library test files (pyxtf, KMALL test data) | not fetched |
| depth | E57 sample; more stereo ground truth | libE57 test data; Middlebury (verified) | stereo teddy / cones held; E57 not fetched |
| geospatial | NetCDF, GeoTIFF / DEM, more GeoPackage with geometry | GDAL autotest data; Natural Earth | not fetched |
| motion / CAD | C3D files; CAD assemblies for bbox / boolean checks | c3d.org sample set (ezc3d tests) | not fetched |
| EEG | BrainVision Analyzer .eeg/.dat and test_VAmp header (old URLs were 404) | mne-testing-data repo tree (list paths first) | .vhdr / .vmrk (Analyzer) and test_VAmp.eeg held |
| network | points_ascii.xyz, ring.pcd (old URLs 404: paths moved) | list the repo trees first | not fetched |
| mzML 0.99.9 / 0.99.10 | a reader that opens them (reference could not) | pymzML | files held, unchecked |
| BCI | more PhysioNet eegmmidb subjects | physionet.org (verified earlier) | 1 subject held |
| biology data kinds | scRNA matrix (10x), expression matrix, ChIP/ATAC peaks, metabolomics | 10x public data, GEO, MetaboLights | GEO series held; rest not fetched |
| proteomics | pepXML / mzIdentML identifications | HUPO-PSI examples (verified repo) | not fetched |
| uidocument | Android view-hierarchy dumps; accessibility trees | no public dumps found: needs a device / browser session | operator or device |
| image / video | labelled objects and tracks | COCO val (images), MOT17 (video) | needed before the detector phase |
| math | proofs / expression sets with answers | none chosen | not fetched |
| text | annotated entities / structure | CoNLL-2003 licence-limited; WikiNER | needed to measure B3 nominators |
| generation phase | model weights / API access | docs/GENERATION_AND_CROSS_MODAL_PLAN §8 | operator decisions first |

## Update (samples only)
Fetched since: BCI 1–10, ESC-50 (2 per class), COCO 50, MOT17 two sequences, KMALL, SEG-Y, XTF, PD0 / ad2cp, E57, C3D, GDAL test files, mzIdentML, pbmc3k, WNUT17, radar conditions.
Still not fetched: math set with answers (none chosen), proofs; Android view-hierarchy dumps (needs a device); FSD50K (too large); biology ChIP / ATAC / metabolomics; GeoPackage with richer geometry; generation models (operator decisions). No reader yet for most of the newly fetched kinds.
