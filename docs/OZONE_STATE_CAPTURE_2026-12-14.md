# State capture, 2026-12-14 (usage running out; resume from here)
Intake and detail: docs/OZONE_WORK_ORDER_AT_LAUNCH_2026-12-13.md §25–§38E. Data: ~/ozone-data/real (formats/ = public samples via download_check); reference env ~/ozone-data/refenv; measuring scripts tools/calibration/sweep_*.py. All commits local; NOTHING PUSHED. Host service not running.

## 1. Tree and build state
- `00ffc61` = forks A/B/C's unfinished edits committed exactly as they stood (code crate did not compile there); the next commit adds the missing `use syn::spanned::Spanned` (code 48/48).
- Tests run after the forks stopped: 3D 62, biology 42, chemistry 37, code 48, control 51, depth 51, dna 35, eeg 18, electromagnetic 36, geospatial 55, hyperspectral 63, IMU 39, kinematics 34, network 44, proteomics 47, sonar 25, thermal 33, all passing. Host lib 416 passing (93a0e01). UI tsc passed (fork D).
- RELEASE binaries in target/pipelines are older than parts of this source: rebuild (tools/build_guarded.sh … build --release) before any measurement or live run. Host must be rebuilt and started by the operator.
- A passing test run is NOT a check on real files: the items marked UNMEASURED below were written and compile, nothing more.

## 2. Done and measured this session (detail in §34–§38E)
Network metrics, edge lists; DNA GenBank, ORF starts, FASTQ, VCF REF spans (20,566 false edges -> 3), GFF3, Newick wrapping; chemistry aromaticity; geospatial adjacency (314/314), shapefile; meshes; audio loudness; video frames; KiCad; math derivatives; Python / Rust / JS / Java / Go / Kotlin definitions (native default for Python and Rust); EEG band totals; IMU CSV + Welch; thermal FLIR (= flyr 0.0000 K); haptic force/torque CSV; radar range / breathing / pulse; point clouds PLY / XYZ and k-d tree; SBML, pcap, MGF, mzML; context left-out read back under one budget; confidence numbers and canned consciousness values removed; pause judge; blueprint exact type search; emotional history order; scoped aggregator results; no substring task decline.

## 3. Forks A / B / C (stopped before writing their own §38A/B/C; this is reconstructed from their logs)
### A: biology, dna, proteomics, chemistry, eeg, electromagnetic, network
- Matched an independent reader (last measured): GMT (4), KGML (4), BioPAX (6, after the fix e669676), UniProt (7, Biopython), MaxQuant proteinGroups (773 proteins, 2899 abundances), Nmap XML (5), Zeek conn.log (100k rows), Cisco configs (5), MRT (BIRD, OpenBGPD, Quagga RIB dumps incl. add-path), radio IQ / spectrum files (numpy).
- Added: MRT add-path RIB, BGP4MP / BGP4MP_ENTRY messages, labelled / VPN prefixes; network/files.rs (Nmap XML, NetFlow v5/v9/IPFIX, Zeek, `ip neigh`); cisco_ios config format; BGP text dumps; spectrum scans; SigMF more sample types, several channels, real-valued; IQ / spectrum `Analyze`; GDF 1.x (units are 8 bytes per channel there); BrainVision header fix.
- OPEN findings: quagga_bgp.mrt prefixes differ from mrtparse; IPFIX: all 3566 reference flows are in ours, the other 413 come from 7 messages the reference failed on (confirm by a third reader); SigMF off by one signal; EEG values differed by large ratios possibly from unit scaling in the script (unconfirmed); OpenBGPD BGP4MP_ENTRY has no reference reader.
- UNMEASURED / unfinished: biology `Analyze` file sources, DNA `FilePath` source, OrthoXML comparison, network README notes (it was rewriting stale "uncompiled" notes), BrainVision/GDF final comparison.
### B: geospatial, kinematics, 3D, depth, CAD, control, IMU, haptic, thermal, sonar
- Added (all compile, tests pass): sonar/ek80.rs (EK80 .raw; absent bearing / depth / sea state instead of filled); geospatial/textgeo.rs (WKT, CSV points) and GeoPackage / KML / OSM work; MJCF axes normalised; 3D rigs from glTF skins and BVH, animation from glTF / BVH (BoneInfo tail / length / roll optional); depth/raster.rs (depth image, stereo pair); control, IMU, thermal further source kinds.
- Measured: GPX, WKT, CSV points matched OGR. At last check KML and OSM feature counts differed from OGR and the example GeoPackage gave 22 features with no geometry (NOT re-checked after).
- UNMEASURED: EK80 against echopype (cod file run exceeded 590 s; rerun in background: tools/calibration/sweep_sonar.py); BVH / MJCF final run (sweep_motion.py); geospatial final run (sweep_geo_formats.py); 3D rig / animation; depth image / stereo; control / IMU / thermal new kinds.
- NOT STARTED or partial: haptic FSR / piezo / tactile-array / inline (had just begun, no edits kept); other sonar formats; depth E57; NetCDF; C3D and GeoTIFF / DEM comparisons; PCD binary_compressed coordinates; §30 B7.
### C: radar, BCI, sound, voice, uidocument, text, image, video, audio, hyperspectral, math, code
- Radar (6cf2a71): every moving echo reported; nearest echo 1.03 / 1.63 / 2.05 m for nominal 1.0 / 1.5 / 2.0 (this replaces the earlier "unexplained offset": the strongest echo is the farther one at 1.0 and 1.5 m); body-movement gate 0 of 31 windows; breathing 11.5/min agrees with the finger waveform (median error 0.2–0.3 where estimates agree: 16, 17, 25 windows); pulse median error 0.5/min (30/30, 30/30, 26/30).
- Hyperspectral (1d82174): FCLS tolerance fix; second-derivative option; our solver = scipy (difference 0). With first_derivative on the real mixtures, right plastic ranked first: 13/36 at 0.15 %, 19/36 0.5 %, 27/36 1.5 %, 32/36 5 %, 34/36 15 %, 35/36 50 %. Abundances still far below the stated concentrations at high levels (0.713 at 50 is NOT calibrated). No QR solver (final ruling).
- Video: 114 boundaries -> 22 transitions (10 cuts, 12 sustained); all ffmpeg cuts fall inside one (8 of 10 marked `cut`).
- uidocument: SVG 40/40, CSS 25/25 equal to reference parsers. Android layout XML is refused correctly (not a view-hierarchy dump); no public screen dumps found (needs a device). HTML comparison unfinished (script counted only `Element` nodes; elements have several node types).
- Sound: all 27 class clips read, 26 with events (one 50 s amphibian clip none). Tonal tracker (sound/tonal.rs) FAILS the dolphin whistle annotations: follows 0–7 % of annotated whistles (669 / 306 contours elsewhere). Needs work against whistle-to-background strength.
- Truncated WAVs now reported; text/nominators.rs (B3 EMAIL / URL / PHONE / DATE); audio built.
- Voice: `Speak` runs silently; without the host the letter-to-sound fallback is used and says so (the offline lexicon option was removed on purpose), so pronunciation needs the host. A local Whisper model (ggml-base.en) exists; transcription against LibriSpeech NOT run.
- Code types / imports by native Rust / JS: BEFORE the change Rust missed 14 types and 566 of 1478 import lines, JS 1 import. The change now compiles; NOT re-measured (tools/calibration/sweep_code_types.py).
- NOT STARTED: radar extra recordings (90°, offset, walking, two persons), more BCI subjects, image art measures reference, §38C write-up.
- Kinematics walking timing only; biology beyond the network and readers: still partial.

## 4. Still to do (besides §3)
- Graph form: most new readers return analyses or JSON, not stored graph records (§27 graph conversion; CAD faces / edges as nodes; register rows 137–139).
- Host: content files have no hash (needs every content write through one function, about 17 writers); blueprint types as Consumes / Produces edges; decision-gate pipeline 39 keeps fixed literals when run standalone (host intercepts it); pause judge only on While / Until loops (other stops are counts).
- Needs the live host (operator starts it): walk loading the plan; every new judged call (loop_pause_judge, context_left_needed, loop_condition, text_document_type, text_language); text document structure; model-written text operations; live calibration; graph editing per modality; methodologies; §30 B13.
- CAD native: bounding box, tessellation, sewing, booleans.
- Formats with no reader that remain: see §37 minus what §3 lists as added.
- Older open checkboxes and product items in the intake §1–§30 (voice §17, sync, P2P, marketplace, security, keys, deploy, EU) are unchanged by this session; read them there.
- Operator-only: push, host restart, sign-ins, device-key approval, vault passphrase, key rotation (deferred by you), EU sync.

## 5. Resume order
1. Rebuild release binaries; run every tools/calibration/sweep_*.py and compare with this file.
2. Close §3 "UNMEASURED" and "OPEN findings", then "NOT STARTED".
3. Append results to the intake; then §4.
## 6. Standing rules (unchanged)
Rules nominate, yes/no judges; no confidence numbers; nothing invented, dropped or capped; no QR solver; builds -j1 through tools/build_guarded.sh; downloads through download_check; mic off; push only when the operator says.

## 7. Next phase, AFTER everything above is complete (operator 2026-12-14)
Operator's words: "we will also work on img gen models, utilize it such as yolo and others, and we will use sea dance to generate images and videos and then refine it by breaking it down natively, capturing it, and we can refine images and convert to 3D etc, break down 3d, convert to 2d etc, break down sea dance and convert to video all etc, vice versa, all multi modality capabilities as well after we complete all of these".
- Use image generation and vision models (YOLO and others) and "sea dance" to generate images and videos.
- Refine what is generated by breaking it down natively and capturing it.
- Conversions both ways: image <-> 3D, 3D -> 2D, generated video -> native breakdown -> video, and so on across all modalities.
Notes for whoever resumes (not the operator's words; confirm before acting):
- YOLO is a detector / segmenter, not a generator: its role would be the breakdown side.
- "sea dance" is read as ByteDance's Seedance (video); ByteDance's image model is Seedream. Confirm which are meant and how they are reached (API, cost, keys in the vault); sending content to them is outward-facing.
- Model downloads go through download_check; check licences (several YOLO releases are AGPL) and this 7.6 GB machine's limits.
- Doctrine applies: native breakdown into each modality's graph, yes/no judging, nothing invented.

Full plan for §7: docs/GENERATION_AND_CROSS_MODAL_PLAN_2026-12-14.md (Seedance confirmed).

---
## 8. Full read of the three fork logs (later 2026-12-14). THIS SECTION OVERRIDES §3 where they differ.

### 8.1 Corrections to §3
1. Dolphin whistles: the held recordings are TRUNCATED (V12: 15.6 of 120 s; SCW6070 113600: 36.3 of 60; 113700: 35.9 of 60). The annotated whistles at 48.9 and 58.9 s lie past the end, so the "0 %" results are void. Only ONE whistle (113600, 0.6–1.9 s) was validly tested: 7 % covered, 295 Hz median difference. The tracker is NOT proven to fail or to work. Re-download the recordings first.
2. EEG readers ARE measured against MNE: GDF 1.25 / 1.99 / 2.x and one-channel GDF agree to <= 6e-8; BrainVision test_NO: channels, rate, samples agree (events 1 ours vs 0 MNE, band powers none: short file; unexplained). A real bug was found and fixed (GDF 1.x unit field is 8 bytes per channel). The "large ratios" were the script's unit scaling.
3. Voice transcription WAS run: 40 of 40 LibriSpeech utterances, 24 of 676 words wrong = 3.6 % WER (Whisper base.en through the pipeline).
4. BVH IS measured: 5 files agree (offsets ~1e-6). MJCF: arm26, car, slider_crank agree; humanoid 25 joints vs 22 named (3 extra) and the axis normalisation not re-checked.
5. FCLS "linear solver failed" is FIXED (no preprocessing runs; solver = scipy to 5e-8).

### 8.2 Insights not in §3
- Unmixing (real mixtures, right plastic first, of 216): none 125; first derivative 160; second derivative 181 (OFFLINE screen); SNV 131; SNV of derivative 160; absorbance impossible (all 228 spectra have non-positive values). The pipeline's new second-derivative option measured only 10/16/24/29/31/34 of 36, BELOW the offline 181: the sum-to-one weight did not scale with the data. A fix (scale the weight) was written and built/tested, NOT re-measured.
- Why unmixing is weak: the mixtures are not linear. The linear prediction at the STATED fraction misses the measured spectrum by 0.07–0.30 (best-fit residual rms 0.06–0.16). No solver or preprocessing removes a model mismatch.
- Radar breathing was checked against three estimators of the finger waveform (baseline, amplitude, interval): median difference 0.2–0.4 /min. More recordings are downloaded and NOT analysed: S1-R04, R07, R10, R16, S2-R02 (~/ozone-data/real/radar).
- uidocument: HTML comparison never produced a result after the counting fix (SVG 40/40, CSS 25/25 did).
- IPFIX: all 3566 flows the reference decoded are in ours; its 413 missing come from 7 messages it could not decode. Zeek 100000 flows, Cisco 5 configs, Nmap match.
- MRT: BIRD dumps and updates match. After the labelled / VPN decoding was added, openbgpd_bgp (reference prefixes 192.168.0.0/104, 192.168.7.0/112), openbgpd_rib_table-mp and quagga_bgp were NOT re-compared. mrtparse cannot decode BGP4MP_ENTRY: compare with the other two OpenBGPD dumps of the same table.
- SigMF: the one-signal difference was a DC-bin edge case (ours reported 0.18 Hz-side bin); fixed, NOT re-compared. IQ (13/13) and spectrum CSV (5/5) match.
- Wired late, NOT measured: biology Analyze for pathway files; proteomics Analyze for UniProt and interaction sources; DNA FilePath; network BGP text dumps; spectrum scans.
- The download gate held some files (check "0"): BrainVision Analyzer set, teddy_im2.png, points_ascii.xyz, ring.pcd, one flow-export script (check "7" = active content, correctly refused). Why check 0 holds plain data files is unexamined.
- EK80: the echopype reference repeatedly failed (ntpath import under -I; NaN channel in the script, fixed). NO final comparison number exists.
- GeoPackage: js-example gives 22 features and no geometry; 2d_envelope is refused (reference system 0). KML ours 21 features after dropped items are reported; KML / OSM counts not reconciled with OGR.
- Haptic extra sources: the edit FAILED (two matches), nothing was applied.
- Video: ffmpeg's cuts all fall inside our transitions; done.

### 8.3 Your mid-run question to fork A, answered
"Does Analyze in biology run? Do not wait on the EU gate." Biology Analyze now routes pathway files (KGML / SBML / BioPAX / GMT) to the native readers; compiles and tests pass, not yet measured. Nothing waited on the EU gate: builds are local. Other biology source kinds still have no reader. Stale "uncompiled / untested" comments remain (rewrite was interrupted): biology 5, dna 16, proteomics 11, chemistry 18, eeg 11, electromagnetic 3, network 5 (other folders not counted).

### 8.4 ALL remaining work
A. Re-measure (written, never or not re-checked): biology / proteomics / DNA file Analyze; BGP dumps; spectrum scans; MRT openbgpd / quagga; SigMF; BrainVision event; EK80; geospatial sweep; MJCF humanoid; 3D rig and animation; depth image and stereo; control model files (MATLAB etc.); IMU new sources; thermal raw-count and temperature log; unmixing second derivative after weight scaling; code types / imports (Rust, JS); text nominators (B3) on real text; whistle tracker on full recordings; radar extra recordings; OrthoXML; uidocument HTML.
B. Not started: haptic FSR / piezo / tactile-array / inline; other sonar formats (XTF, multibeam, side-scan); depth E57; NetCDF; C3D; GeoTIFF / DEM comparison; PCD binary_compressed coordinates; §30 B7 named missing sensor parameters; CAD (nothing done by forks) and native bbox / tessellation / sewing / booleans; BCI more subjects; image (nothing checked); math beyond derivatives; kinematics gait beyond timing; biology data kinds (scRNA, expression matrix, ...); network and geospatial kinds still declared only; electromagnetic array / TDOA / antenna.
C. Needs the live host (operator starts it): walk loading the plan; every new judged call; text document structure and the ignored envelope test (needs a model); pronunciation (lexicon); model-written text operations; live calibration; graph editing per modality; methodologies; §30 B13.
D. Host / graph: content-file hashes (one write function); blueprint types as Consumes / Produces edges; stored graph records for the new readers (§27); pipeline 39 standalone literals.
E. Needs a device: Android view-hierarchy dumps / accessibility trees.
F. Product and operator items from the intake §1–§30, unchanged.
G. After A–F: docs/GENERATION_AND_CROSS_MODAL_PLAN_2026-12-14.md.

### 8.5 Where each worker stopped
- A: rewriting stale build notes. B: adding haptic sources (failed edit). C: native Rust types / imports (compile fixed afterwards in a2b23c9).
- Main: all capture committed; no build running; no fork running.
- Resume: (1) rebuild release binaries; (2) re-download the dolphin recordings; (3) run tools/calibration/sweep_*.py for 8.4 A; (4) then B.

## 9. 2026-12-14 (evening): truncated recordings, cause settled (overrides §8.1 item 1 and commit 7a163b1's message)
- NOT cut by my time limit. The three files are that size INSIDE the published archive (checksums pass; same sizes in Zenodo records 15681697, 15656731, 14637675). Their WAV headers declare more than the publisher stored (V12 120 s declared, 15.6 held; SCW6070 113600 60 / 36.3; 113700 60 / 35.9).
- Why we had them: my fetch chose the three SMALLEST members, which are exactly the damaged ones. Never choose samples by size.
- Whole minute now held: SCW1807_20200713_064500.wav (92,160,328 bytes, 57 annotated whistles). Annotations without audio in the archive: SCW6070_20220718_171700 (21 whistles).
- tools/calibration/audit_data.py checks every data file's declared length / checksum (126 whole, 3 damaged = these). About 41,000 files declare no length and are not checked by it.
- My duplicate haptic CSV reader (hid the 2026-12-03 one) is removed; its four extra behaviours merged into the original (35/35). "Haptic force/torque was refused" (§34, §36) is WRONG for CSV with a header.
- "Uncompiled / untested" comments corrected in 90+ files (dates and history kept). Held downloads were HTTP 404 (wrong address), not gate rejections.

## 10. Noted for later (operator 2026-12-14: note it, do not act now)
- The live data folder is ./zsei_data in the repo root (config data_dir = "zsei_data", run from the root). No host has run since 2026-12-01.
- Test runs of this session wrote into it: 147 graph files under zsei_data/local/ (biology / proteomics / network, all born 2026-12-13/14), 2 test utterances in voice/transcripts.json, a few rows in model_calls/ and monitor/events.jsonl. LEFT IN PLACE. Not registered in the graph (the host was down).
- Cause: about 20 places read OZONE_ZSEI_PATH, the rest OZONE_ZSEI_DATA_DIR. The host exports neither from its configured folder; host tests isolate only the second. To fix: export every variable at boot; isolate both in tests. Harmless while the host runs from the repo root with the default folder.
- Measuring scripts are isolated now (tools/calibration/isolate.py).
- CORRECTION to §10: a host DID run after 2026-12-01: from target/release on 2026-12-12/13 (log ends 12-13 10:09). Because data_dir = "zsei_data" is relative, it made a SECOND store, target/release/zsei_data (930 MB, with chats, methodologies, blueprints), beside ./zsei_data (5.2 GB). Two of its helper servers (p2p-bridge-mcp, security-mcp) were still running on 2026-12-14. Nothing touched. Later: run the host from the repo root; decide what to merge; resolve a relative data_dir against the config file, not the working directory.

## 11. Re-measurement on rebuilt programs (2026-12-14 night), first part
- Differences left, all explained: DNA genes at later starts (listed as alternative starts); pI (EMBOSS vs Bjellqvist); IPFIX (reference fails on 7 messages; all 3566 it decodes are in ours); quagga_bgp (reference reads a type-1 route distinguisher as two 32-bit numbers; ours is RFC 4364); pre-1.0 mzML level (reference reads none).
- Now confirmed: SigMF 28/28 after the DC fix; EEG GDF 1.25/1.99/2.x; haptic CSV 51 trials after the merge.
- Still to read: KML / OSM / GeoPackage counts against OGR; radar, motion, sound, uidocument, video, voice, sonar, unmixing (running).
- Reviews written: CROSS_MODAL_AND_DUPLICATE_CAPABILITY_REVIEW, MODALITY_ACTION_INVENTORY, CALL_SITE_EXPANSION_REVIEW rows 140–160; tools/calibration/review_removed.py (13 files had removals: confidence fields and canned values only).

## 12. Last measurements (2026-12-14 night) and the storage cut
Confirmed: HTML 36/36, SVG 40/40, CSS 25/25 equal to reference parsers; MJCF all named joints (humanoid too); BVH 5/5; video 22 transitions; transcription 3.6 % WER; unmixing second derivative through the pipeline 17/27/33/34/34/36 of 36 = the offline 181/216 (weight fix verified; solver = scipy).
FINDINGS (open):
- Radar rocking (R27): pulse error median 35.7/min and the body-movement gate flagged 0 of 7 windows: the gate misses rocking.
- Radar walking (R29, TDM): one person reported as three subjects (path echoes); no still window.
- Whistle tracker on the whole minute SCW1807: follows annotated whistles 0–66 %; 15,722 contours, 252 on an annotation: far too many elsewhere.
- Sonar EK80 against echopype: shape agrees (spread 0.3 dB) but a constant offset per channel (29.3 dB, 37.5 dB): a calibration term we do not apply.
Storage (operator approved): ESC-50 2 whole clips per class; COCO first 50 images by id with all their labels; BCI subjects 1–10; radar walking recording removed (its results above stand); target/debug deleted (6.2 -> 19 GB free). MOT17: whole sequences 09 (fixed camera) and 10 (moving). Sonar: XTF (2, BSD-3, cabinx/xtf_data_analyze), RDI PD0 (2) and ad2cp (dolfyn, via LFS).
Rule for downloads from now: whole-file SAMPLES; size the total first and say it.

## 13. Object detection EXISTS (correction: §34, §36, §37, inventory notes and replies saying "no detector" were wrong)
tools/visual-mcp: yolov8n detect / segment / pose weights, ultralytics + torch in its .venv; tools yolo_detect, yolo_graph, yolo_segment, pose_detect, depth_graph. FIXED: it called the system python3 (no ultralytics), read weights from the start folder, and killed inference at 120 s. Measured (tools/calibration/sweep_detector.py, confidence 0.25, IoU 0.5, COCO 50): 192 of 283 reported correct (68 %), 192 of 362 labelled found (53 %).
Operator decision needed: detections carry the model's `confidence` number (30 places in visual-mcp); your no-confidence rule would replace it with a judged yes/no per box, or keep it as the detector's measured output under another name.
Open: video tracking not wired; image pipeline's own `detect_objects` flag vs the tool (one owner: the tool).
