# 07 — Files we have, and files we would need

Inventory read from `~/ozone-data/real` on 2026-12-11 (read-only). **Correction to an earlier summary of mine:** I said radar and electromagnetic had "none seen". They do have real data (below). Source names in the NEED table come from general knowledge, are **candidates only, unverified**, and every licence must be re-read on the source page. Every download goes through the quarantine and `download_check`; sources are found and linked through Ozone's own web path (pipeline 56 / URL link 31), never by hand-made scripts with the internal token.

## A. WHAT WE HAVE (real, on disk)
| Modality | Files | Source / licence (from manifest or its README) | Ran live 12-01? |
|---|---|---|---|
| speech | `wc_m105_spoken_en.ogg`, `wc_angelo_fabroni_spoken_en.ogg` (Wikimedia Commons spoken articles) | per file | **yes** (graph 53987) |
| speech, many languages | `speech_lang/` ar, de, es, fr, hi, ja, pt, ru, zh + two English | per file | no |
| speech corpus | LibriSpeech dev-clean, dev-other, test-clean, test-other, train-clean-100 (about 7.7 GB, ~40k files) | CC BY 4.0 | partially (dev-clean graphed in Nov) |
| audio | `sintel_trailer_audio.wav` | CC BY 3.0 © Blender Foundation | **yes** (53988) |
| EEG | KaraOne `karaone_mm05_{start,middle,late}_120s.npz` | per manifest | **yes** (53989) |
| image | Vitruvian Man, Monet *Impression Sunrise*, Vermeer *Pearl Earring*, Caravaggio *Calling of St Matthew* | public domain / CC0 | **yes** (54163) |
| video | Sintel trailer 480p | CC BY 3.0 © Blender Foundation | **yes** (54171) |
| 3D | Stanford Bunny (.obj), Spot (.obj, CC0), Duck (.glb, CC BY 4.0) | per manifest | no |
| CAD | 608ZZ ball bearing (.fcstd, .step) | FreeCAD library (LGPL / CC BY) | queued |
| PCB | KiCad demos: pic_programmer, video, interf_u, ecc83-pp (.kicad_pcb / .kicad_sch), LoRa_Node_Pro | KiCad demos, GPL-3.0-or-later | **yes** (54165) |
| DNA | PhiX174 (.fasta, .gb), `graphfork/` phix174 and ubiquitin FASTA | NCBI RefSeq, public domain | queued |
| proteomics | haemoglobin alpha P69905 (.fasta) | UniProt, CC BY 4.0 | queued |
| biology | primate tree `otl_primates.nwk` (Open Tree of Life), yeast interaction list, GEO GSE1297 expression series, Alon network-motifs paper | per file | tree **yes** (53893) |
| chemistry | caffeine (.sdf) | PubChem, public domain | queued |
| geospatial | Natural Earth 110m countries (.geojson) | public domain | queued |
| robotics / kinematics | R2-D2 URDF | BSD-3 (ROS urdf_tutorial) | queued |
| hyperspectral | Indian Pines corrected + ground truth (.mat) | public research dataset (AVIRIS, GIC EHU) | no |
| depth | Middlebury Tsukuba, Teddy (images + disparities), Teddy relative depth | research use (Middlebury) | no |
| thermal | TIDS sheep subclinical-mastitis thermal dataset (125 files here; zip 229 MB) | CC BY 4.0 (Zenodo 23843132) | no |
| IMU | UCI HAR (full set + standing / sitting / walking / laying CSVs) | CC BY 4.0 | blocked (bare CSV) |
| control | Coupled Electric Drives (`ced_all.npz`, `ced_train1.npz`) | Wigren & Schoukens 2017 (cite the report) | no |
| network | Zachary karate club (.gml, .zip) | Newman netdata (research use) | blocked (route sent GML to text) |
| **radar** | **60 GHz FMCW radar, 41 raw recordings with a finger-PPG reference for contactless heart and breathing rate** (README, recordings.csv, a few zipped sessions; the full raw set is 17.8 GB) | **CC BY 4.0** (Zenodo 10.5281/zenodo.23762780; Barvik & Hrubý, TI IWR6843AOP) | no |
| **electromagnetic** | **NTIA 5G aerial RF radiation measurements** (`antenna/ptr`) | NTIA public data | no |
| text | LibriSpeech transcripts, `alice.txt` | per file | transcript blocked |

Total on disk is large (about 8.5 GB speech, ~0.5 GB radar, ~0.3 GB thermal, 0.2 GB IMU, 0.2 GB EEG).

## B. WHAT WE WOULD NEED, by modality
Each row: files that would let a "good" idea in files 01–05 be shown for real. Obtain only through quarantine and `download_check`, small subsets first, licences checked. "Consent" / "Owner" means the file cannot be a public download.

| Modality | Files needed | Candidate sources (unverified) | Constraint |
|---|---|---|---|
| speech | multi-language read speech; atypical speech; child speech; a consenting volunteer for voice banking | Common Voice, FLEURS, VoxLingua107, VCTK (licence conflict noted CC BY 4.0 vs ODC-BY), TORGO / UASpeech (licence), SEP-28k | consent for any living volunteer; voice never adopted as identity |
| audio / music | music with scores, stems, instruments | NSynth (CC BY 4.0), MUSDB18, MAESTRO, public-domain scores | check each licence; FSD50K per-clip CC; ESC-50 is CC BY-NC |
| sound: birds | labelled bird calls with locations | xeno-canto (per-recording CC), BirdCLEF, Macaulay Library (access terms) | per-recording licences |
| sound: marine mammals | whale, dolphin, seal calls; ship noise | Watkins Marine Mammal database, DCLDE, Orcasound, NOAA PAM | access terms vary |
| sound: bats, insects, frogs | ultrasonic and long-form field recordings | BatDetect2 data, ChiroVox, insect acoustic sets, FNJV / AmphibiaWeb | per recording |
| sound: land mammals | wolf, elephant, primate, cat, dog, horse, cow calls | Cornell Elephant Listening Project, primate call sets, dog / cat vocal sets | per set |
| sound: environment, machines | rain, wind, traffic, crowd, alarms, engines | AudioSet (ids only), FSD50K, UrbanSound8K, MIMII (machines) | AudioSet is ids only |
| text | patient-readable and plain-language pairs; law / standards; historical text | Project Gutenberg, Wikipedia dumps, open legal corpora, Newsela-like open sets | check |
| image | plant disease, pathology, dermatology, retina, astronomy, satellite | PlantVillage, Camelyon / TCGA slides, ISIC, EyePACS-style, NASA, Sentinel-2 | clinical sets may be credentialed |
| video | camera traps, sign language, procedure, behaviour | Snapshot Serengeti, LILA BC, public sign corpora, Cholec80-style | sign data needs community consent |
| EEG | sleep, seizure, motor imagery, language tasks | Sleep-EDF, CHB-MIT, BCI Competition IV, EEGMMIDB, OpenNeuro | some are credentialed |
| BCI / neural | spikes, intracortical, speech-decoding | DANDI / NWB, Neuropixels datasets, the Brain-to-text releases | per dataset |
| DNA | variants, metagenomes, ancient DNA, wastewater | 1000 Genomes, GIAB, ClinVar, NCBI SRA, AADR, HMP | privacy rules apply to human data |
| proteomics | structures, mass-spec runs | PDB, AlphaFold DB, PRIDE (mzML / MaxQuant), UniProt flat files | none |
| biology | pathways, single-cell, food webs, ecology | KEGG / Reactome / BioPAX, CellxGene, Human Cell Atlas, Globi | KEGG terms |
| chemistry | molecules, reactions, spectra | PubChem, ChEMBL, QM9, USPTO reactions, NMRShiftDB, NIST WebBook | check |
| thermal | additional animals, buildings, solar, wildfire | FLIR ADAS, public building-thermography sets, FireMan-style sets | per set |
| hyperspectral | more scenes, art, crops, water | Pavia, Salinas, EnMAP, Sentinel-2, pigment libraries (RRUFF-type) | none to check |
| geospatial | terrain, hazards, roads, boundaries, glaciers | Copernicus DEM, SRTM, OSM extracts, Global Flood Database, RGI | OSM ODbL |
| depth | stereo and RGB-D at scale | KITTI, NYU Depth, TUM RGB-D | research use |
| 3D | heritage and anatomy meshes | Smithsonian 3D, Sketchfab CC, BodyParts3D, MorphoSource | per model |
| CAD | parts and assemblies | ABC dataset, Fusion 360 Gallery, open-hardware repos | licences |
| PCB | open medical-device boards | OSHWA-certified projects, **NanoFlowSIM hardware once published** | owner (operator) |
| IMU | labelled activity, gait, falls, tremor | WISDM, PAMAP2, MotionSense, PD tremor sets | care with clinical data |
| kinematics | models and motion capture | OpenSim models, CMU Mocap, BVH libraries, MJCF Menagerie | AMASS restricts |
| control | benchmarks | other system-ID benchmarks, microgrid logs | cite the report |
| electromagnetic | recordings and antenna patterns | SigMF recordings, RadioML, NTIA sets, antenna pattern libraries | civil only |
| radar | more activity, weather, GPR | radar-activity sets, NEXRAD (open), GPR sets | civil only |
| sonar | side-scan, multibeam, fish-finding | XTF / JSF samples, NOAA bathymetry, ocean mapping sets | formats need readers |
| network | BGP and traceroute; capture | RIPE RIS, Route Views MRT, public pcap sets | CAIDA needs agreement |
| code | reproducible science repos | the Ozone repo itself, open scientific code | licences |
| math | proofs and libraries | Lean mathlib, Metamath set.mm, miniF2F | none |
| uidocument | interfaces | recorded accessible-UI samples, public app screens | check |
| New modalities (NX-01 … NX-16) | see file 03 | TCIA, fastMRI, PhysioNet, Human Cell Atlas, NASA MAST, IRIS, ERA5, Materials Project | some credentialed |

## C. Files that cannot be a public download (need an owner or consent)
- Voice-banking volunteer recordings; family archives; patient-owned body-map data.
- NanoFlowSIM device outputs, schematics and firmware (owner: the operator; not yet in the repo).
- Community-held knowledge (Indigenous land, language, plants): only with the community's permission and under its control.
- Clinical data under data-use agreements (MIMIC and similar): only if credentialled.
- Any live microphone capture: the microphone stays off and live voices need the consent gate.

## D. The order I would fetch them in (smallest and most telling first)
1. Re-run what we already have (the 16 + radar + antenna + thermal + IMU with the stated columns + karate) so every row is "ran live".
2. Add the voice-and-animal set: a handful of xeno-canto birds, one whale and one elephant clip, a bat clip, a bee clip — each a few hundred KB.
3. One small PhysioNet ECG and one EEG sleep night to fill the body-map story.
4. One public DICOM series (CT or MRI slice set) once the imaging capability exists.
5. Everything else as the build and the show need it.
