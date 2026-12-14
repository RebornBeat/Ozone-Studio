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
