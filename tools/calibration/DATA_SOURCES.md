# Public datasets fetched for testing and calibration (2026-12-15)

The data lives OUTSIDE the repository (`~/ozone-data/real/`, about 10 GB; it is never committed). This file is the provenance of what was fetched, so anyone can fetch it again. Every file came through the download gate (`tools/security-mcp/download_check.mjs`; zip members: `tools/calibration/fetch_zip_members.py`; lists: `tools/calibration/fetch_data.mjs`); check what is held with `tools/calibration/audit_data.py`. Whole files only, never cropped; sizes were stated before fetching.
`tools/calibration/data_manifest.tsv` is a copy of the data folder's own manifest (43 rows: path, bytes, sha256, license, source URL) for the first 2026-11-18 set.

## Fetched 2026-12-15 (exact sources)
| held as (under ~/ozone-data/real) | exact source | bytes | used for |
|---|---|---:|---|
| `math/gsm8k_test.jsonl` | https://raw.githubusercontent.com/openai/grade-school-math/HEAD/grade_school_math/data/test.jsonl | 749,738 | 4,282 worked calculations `<<expr=result>>` against the math engine (sweep_math_gsm.py): 4,282 / 4,282 equal |
| `math/minif2f_valid.lean` | https://raw.githubusercontent.com/openai/miniF2F/HEAD/lean/src/valid.lean | 47,189 | proof statements (AnalyzeProof not yet measured on them) |
| `math/proofnet_test.jsonl`, `math/proofnet_valid.jsonl` | https://raw.githubusercontent.com/zhangir-azerbayev/ProofNet/main/benchmark/test.jsonl and `.../valid.jsonl` | 279,916 and 259,368 | 1,427 LaTeX formulas of 371 textbook statements for the math structure parser (sweep_math_structure.py): 1,347 read with no gap |
| `biology/encode_chip_ENCFF410ORL.bed.gz` | https://www.encodeproject.org/files/ENCFF410ORL/@@download/ENCFF410ORL.bed.gz | 236,665 | ChIP-seq narrowPeak: ReadPeaks (13,217 peaks, 8,005 overlapping pairs) |
| `biology/encode_atac_ENCFF926KTI.bed.gz` | https://www.encodeproject.org/files/ENCFF926KTI/@@download/ENCFF926KTI.bed.gz | 1,268,446 | ATAC-seq peaks: ReadPeaks (55,575 peaks, 32,624 pairs) |
| `biology/metabolights_MTBLS1_maf.tsv` | https://www.ebi.ac.uk/metabolights/ws/studies/MTBLS1/download?file=m_MTBLS1_metabolite_profiling_NMR_spectroscopy_v2_maf.tsv | 252,657 | metabolite assignment table: ReadMetabolites (220 / 220 rows) |
| `ui/uiautomator_layout.xml` | https://raw.githubusercontent.com/xiaocong/uiautomator/HEAD/test/res/layout.xml | 4,360 | a real Android view-hierarchy dump: uidocument android-xml (12 / 12 elements) |
| `geo/gpkg_countries_0.gpkg` | https://raw.githubusercontent.com/ngageoint/geopackage-js/HEAD/test/fixtures/countries_0.gpkg | 2,244,608 | GeoPackage layers (506 countries, 250 names, 7,895 lines) = the database |
| `geo/gpkg_monuments.gpkg` | https://raw.githubusercontent.com/ngageoint/geopackage-js/HEAD/docs/examples/GoingOfflineWithGeoPackage/public/Monuments.gpkg | 2,146,304 | 7 monuments |
| `geo/gpkg_gdal_3d.gpkg`, `geo/gpkg_gdal_domains.gpkg` | https://raw.githubusercontent.com/OSGeo/gdal/HEAD/autotest/ogr/data/gpkg/3d_envelope.gpkg and `.../domains.gpkg` | 98,304 and 122,880 | an "undefined geographic" reference system (refused today: candidate) and an empty layer |
| `sound_events/fsdkaggle2018_meta.zip` | https://zenodo.org/records/2552860/files/FSDKaggle2018.meta.zip | 128,508 | labels (test_post_competition_scoring_clips.csv) |
| `sound_events/fsd/*.wav` (82 clips) + `fsd/labels.json` | members of https://zenodo.org/records/2552860/files/FSDKaggle2018.audio_test.zip (523,294,304 B archive; clips fetched whole by HTTP range): the first two clips by file name of each of the 41 labels, listed with their label in `fsd/labels.json` | about 24 MB | labelled sound events (judged event class: call site, not yet measured) |

## Fetched 2026-12-13 / 14
| held as | source | used for |
|---|---|---|
| `vision/coco50/` (50 images + filtered `instances_val2017_50.json`) | COCO 2017 val (https://cocodataset.org, val2017 images and instance annotations), 50 images chosen by image id, labels filtered to them | the detector: 68 % reported correct, 53 % labelled found (sweep_detector.py) |
| `vision/mot17/` (sequences 09 and 10, whole) | MOT Challenge MOT17 (https://motchallenge.net/data/MOT17/) | video tracking (not yet measured) |
| `sound_events/` ESC-50 (2 clips per class, 100) | https://github.com/karolpiczak/ESC-50 | labelled sound events |
| `bci/` PhysioNet EEG Motor Movement/Imagery, subjects 1-10 | https://physionet.org/content/eegmmidb/1.0.0/ | EEG / BCI readers and left/right, fists/feet (to re-measure) |
| `radar/` S1-R04, R07, R10, R16, R27, R32, R33, R34, S2-R02 + reference sessions | Zenodo 10.5281/zenodo.23762780 (60 GHz FMCW, TI IWR6843AOP + finger PPG) | contactless pulse / breathing (sweep_radar.py) |
| `animal/dolphin/` SCW1807 and SCW6070 whole minutes + `whistles/*-contours.json` | Zenodo 15681697 (DOLPHINFREE icListen recordings) and the annotation repository gitlab.lis-lab.fr/loic.lehnhoff | whistle tracker (sweep_whistle_thresholds.py) |
| `sonar/` EK80 `.raw` (two files) | echopype / Simrad EK80 sample recordings (Zenodo records named in the file names z7501067, z8289718) | calibrated Sv / TS = echopype (sweep_sonar.py) |
| `formats/` (55 entries: pcap, VCF, FASTQ, mzML, mzIdentML, PCD / PLY / OBJ, SigMF, E57, C3D, SEG-Y, XTF, KMALL, PD0, GDAL test files, MJCF, BVH ...) | the public libraries' own test data (wireshark samples, htslib, pwiz, HUPO-PSI mzIdentML examples, PCL, libE57, ezc3d, GDAL autotest, pyxtf / xtf_data_analyze, KMALL, dolfyn, ...) | one reader each; exact URLs are in docs/OZONE_DOWNLOADS_REMAINING_2026-12-14.md and the fork transcripts |
| `bio/geo_GSE1297_series_matrix.txt`, `biology/` pbmc3k | NCBI GEO GSE1297; 10x PBMC 3k | expression matrices (readers not yet written for pbmc3k) |
| `text/` WNUT17 | WNUT-17 emerging entities shared task | text nominators (not yet measured) |

## Fetched earlier (2026-11-18 and before)
See `docs/REAL_DATA_MANIFEST_2026-11-18.md` and `tools/calibration/data_manifest.tsv`: paintings, Stanford bunny, Spot, Duck.glb, Natural Earth, phiX174, hemoglobin alpha, caffeine, R2D2 URDF, karate club, Sintel trailer, Indian Pines (corrected + ground truth), three KiCad demo boards, the 608ZZ bearing, UCI HAR, and the LibriSpeech sets.

## Not fetched (and why)
FSD50K (too large), Android dumps beyond the single public one (needs a device), generation model weights (operator decisions first). Re-fetch the rest with `node tools/calibration/fetch_data.mjs <list.json>` (rows `{url, to, expected_sha256?}`).

## pepXML (2026-12-15)
`proteomics/PepXMLFile_test.pepxml` — 27,908 bytes, whole file, from https://raw.githubusercontent.com/OpenMS/OpenMS/develop/src/tests/class_tests/openms/data/PepXMLFile_test.pepxml (OpenMS test data; X! Tandem search on LTQ FT data: 18 spectrum queries, 18 search hits, 90 scores, 15 alternative proteins, 6 modifications). Through tools/security-mcp/download_check.mjs (HTTPS, text sniffed, not executable, mode 600); at ~/ozone-data/real/proteomics/. Used by the real-file test in proteomics/pepxml.rs.

## MACCSkeys.py (added 2026-12-16)
https://raw.githubusercontent.com/rdkit/rdkit/master/rdkit/Chem/MACCSkeys.py (RDKit, BSD licence, Copyright (C) 2001-2011 Greg Landrum and Rational Discovery LLC); 11,735 bytes, sha256 dd9d9e63cf18adf4...; fetched through tools/security-mcp/download_check.mjs (all gate checks passed); held at ~/ozone-data/real/chem/maccs/MACCSkeys.py. Checked: read whole before use; 166 entries parsed with a literal evaluator (not executed); the source states keys 125 and 166 are done outside SMARTS and key 1 is undefined. NOT verified: against the MDL proprietary definitions (the source says some keys are not fully defined in the MDL documentation).

## 10x PBMC 3k filtered matrix (added 2026-12-16)
https://cf.10xgenomics.com/samples/cell/pbmc3k/pbmc3k_filtered_gene_bc_matrices.tar.gz (10x Genomics public dataset, Cell Ranger 1.1.0, hg19); 7,621,991 bytes, sha256 847d6ebd9a1ec9a7...; fetched through the download gate (all checks passed), archive LISTED before extraction, extracted into its own empty directory ~/ozone-data/real/bio/10x/pbmc3k/. Files: matrix.mtx (28,179,564 bytes; 32,738 genes x 2,700 cells, 2,286,884 entries), genes.tsv (816,952), barcodes.tsv (45,900). Checked: totals recomputed with awk independently of the reader (6,390,631 counts; 16,634 genes detected; cell 1 = 781 genes / 2,421 counts). NOT checked: that the counts are biologically right (a vendor's published demo dataset: a claim, not a verified measurement).
## adp_rdi.000 (added 2026-12-16)
https://raw.githubusercontent.com/dankelley/oce/develop/inst/extdata/adp_rdi.000 (the R package `oce`'s bundled RDI ADCP sample, GPL); 16,506 bytes; fetched through the gate; held at ~/ozone-data/real/sonar_adcp_adp_rdi.000. Checked: 9 ensembles, every checksum valid as a 16-bit sum, fields physically plausible (4 beams, 84 cells of 50 cm, 1497 m/s, 12.06 C, heading 278 deg). NOT checked: the instrument model / deployment (not stated by the file).
## WorkHorse Commands and Output Data Format, March 2016 (added 2026-12-16)
https://www.nodc.noaa.gov/archive/arc0148/0206204/1.1/data/0-data/1993.tn026.P10/docs/WorkHorse_Commands_and_Output_Data_Format_Mar16_957-6156-00.pdf (Teledyne RDI manual, NOAA archive copy); 544,824 bytes; fetched through the gate; held at ~/ozone-data/real/docs/. Finding: the manual says the checksum is "modulo 65535"; the real file verifies as a 16-bit sum (modulo 65536) on all 9 ensembles and on none as 65535.
