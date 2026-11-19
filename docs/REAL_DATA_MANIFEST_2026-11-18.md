# Real-data manifest (2026-11-18)

Operator ruling: stop validating on synthetic data; use REAL data. The data itself lives OUTSIDE the repo under `~/ozone-data/real/` (about 430 MB incl. the EEG excerpts); this file records provenance. Everything was fetched with plain `curl` from the named public host (no credentials, no scraping), small files only. Data already on the operator's machine (Cerebrix Sentdex BCI, KaraOne, KiCad projects in Hardware_Lab, the ESP32 STEP, one music track) was used in place / on COPIES and is NOT copied into this manifest's data directory except where stated. Private files (the music track, the operator's KiCad projects) were read-only and their names are not recorded in the graph.

## Downloaded
| file (under ~/ozone-data/real) | bytes | sha256 | license | source URL | note |
|---|---:|---|---|---|---|
| `image/caravaggio_calling_matthew.jpg` | 329887 | `77d9eafdc62fd46b…` | CC0 (Wikimedia Commons) | https://thumb.wikimedia.org/wikipedia/commons/thumb/5/59/Caravaggio_%E2%80%94_The_Calling_of_Saint_Matthew.jpg/1280px-Caravaggio_%E2%80%94_The_Calling_of_Saint_Matthew.jpg | painting, strong directional light |
| `image/monet_impression_sunrise.jpg` | 302320 | `81a426d0d2a1aeb3…` | Public domain (Wikimedia Commons) | https://thumb.wikimedia.org/wikipedia/commons/thumb/5/59/Monet_-_Impression%2C_Sunrise.jpg/1280px-Monet_-_Impression%2C_Sunrise.jpg | painting, close values, colour |
| `image/vitruvian_man.jpg` | 986761 | `34e565023ef73bcb…` | Public domain (Wikimedia Commons) | https://thumb.wikimedia.org/wikipedia/commons/thumb/2/22/Da_Vinci_Vitruve_Luc_Viatour.jpg/1280px-Da_Vinci_Vitruve_Luc_Viatour.jpg | pen drawing on paper |
| `image/vermeer_pearl_earring.jpg` | 594446 | `fc7aa0b6dcae15e4…` | Public domain (Wikimedia Commons) | https://thumb.wikimedia.org/wikipedia/commons/thumb/0/0f/1665_Girl_with_a_Pearl_Earring.jpg/1280px-1665_Girl_with_a_Pearl_Earring.jpg | painting, light from the left |
| `mesh/stanford-bunny.obj` | 2408417 | `1eb35d1e21ce99e5…` | Stanford 3D Scanning Repository (free for research) via alecjacobson/common-3d-test-models | https://raw.githubusercontent.com/alecjacobson/common-3d-test-models/master/data/stanford-bunny.obj | scan |
| `mesh/spot.obj` | 330624 | `0738b5e8608fed74…` | CC0 (Keenan Crane) | https://raw.githubusercontent.com/alecjacobson/common-3d-test-models/master/data/spot.obj | quad-dominant cow, has UVs |
| `mesh/Duck.glb` | 120484 | `65bf938f54d6073e…` | CC-BY 4.0 (Sony/Khronos sample model) | https://raw.githubusercontent.com/KhronosGroup/glTF-Sample-Models/main/2.0/Duck/glTF-Binary/Duck.glb | glTF with UVs |
| `geo/ne_110m_countries.geojson` | 838726 | `6866c877d39cba9c…` | Public domain (Natural Earth) | https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_110m_admin_0_countries.geojson | country polygons |
| `bio/phix174_NC_001422.gb` | 26238 | `0a8099e207633f8c…` | NCBI RefSeq (public domain) | https://eutils.ncbi.nlm.nih.gov/entrez/eutils/efetch.fcgi?db=nuccore&id=NC_001422.1&rettype=gb&retmode=text | phiX174 genome with CDS annotation |
| `bio/phix174_NC_001422.fasta` | 5520 | `caa155c83967cc08…` | NCBI RefSeq (public domain) | https://eutils.ncbi.nlm.nih.gov/entrez/eutils/efetch.fcgi?db=nuccore&id=NC_001422.1&rettype=fasta&retmode=text | phiX174 genome |
| `bio/hba_human_P69905.fasta` | 233 | `aecc3cb75f840f24…` | CC-BY 4.0 (UniProt) | https://rest.uniprot.org/uniprotkb/P69905.fasta | hemoglobin alpha, mass ~15.25 kDa |
| `chem/caffeine_cid2519.sdf` | 3950 | `ac37b0471866fce3…` | PubChem (public domain) | https://pubchem.ncbi.nlm.nih.gov/rest/pug/compound/cid/2519/SDF?record_type=3d | caffeine C8H10N4O2 194.19 |
| `robot/r2d2_07-physics.urdf` | 10932 | `5992918c7e348f52…` | BSD-3 (ROS urdf_tutorial) | https://raw.githubusercontent.com/ros/urdf_tutorial/master/urdf/07-physics.urdf | R2D2 URDF |
| `network/karate.zip` | 970 | `e182d7fabbd44f3c…` | Zachary 1977 / Newman netdata (research use) | http://www-personal.umich.edu/~mejn/netdata/karate.zip | 34 nodes 78 edges |
| `video/sintel_trailer-480p.mp4` | 4372373 | `b670602fa00934ca…` | CC-BY 3.0 (c) Blender Foundation | durian.blender.org | https://download.blender.org/durian/trailer/sintel_trailer-480p.mp4 | open movie trailer 52 s |
| `hyper/Indian_pines_corrected.mat` | 5953527 | `ec2f8808710919d5…` | public research dataset (AVIRIS Indian Pines, GIC EHU), mirrored in gokriznastic/HybridSN | https://raw.githubusercontent.com/gokriznastic/HybridSN/master/data/Indian_pines_corrected.mat | 145x145x200 cube |
| `hyper/Indian_pines_gt.mat` | 1125 | `65c4687a8ab04f6d…` | same | https://raw.githubusercontent.com/gokriznastic/HybridSN/master/data/Indian_pines_gt.mat | ground truth 16 classes |
| `pcb/pic_programmer.kicad_pcb` | 643403 | `1ca70b620506818e…` | KiCad demo project (kicad-source-mirror; GPL-3.0-or-later) | https://raw.githubusercontent.com/KiCad/kicad-source-mirror/master/demos/pic_programmer/pic_programmer.kicad_pcb | real board |
| `pcb/video.kicad_pcb` | 5787523 | `f620675158ddd5c6…` | KiCad demo project (kicad-source-mirror; GPL-3.0-or-later) | https://raw.githubusercontent.com/KiCad/kicad-source-mirror/master/demos/video/video.kicad_pcb | real board |
| `pcb/interf_u.kicad_pcb` | 622284 | `a740ce7fde77ab6a…` | KiCad demo project (kicad-source-mirror; GPL-3.0-or-later) | https://raw.githubusercontent.com/KiCad/kicad-source-mirror/master/demos/interf_u/interf_u.kicad_pcb | real board |
| `cad/608ZZ_Ball_Bearing.fcstd` | 17547 | `608ZZ_Ball_Beari…` | FreeCAD-library (LGPL/CC-BY per repo LICENSE-Assets) | https://raw.githubusercontent.com/FreeCAD/FreeCAD-library/master/Mechanical%20Parts/Bearings/2026-11-18 | 608ZZ bearing, standard 22x8x7 mm |
| `cad/608ZZ_Ball_Bearing.step` | 39363 | `608ZZ_Ball_Beari…` | FreeCAD-library (LGPL/CC-BY per repo LICENSE-Assets) | https://raw.githubusercontent.com/FreeCAD/FreeCAD-library/master/Mechanical%20Parts/Bearings/2026-11-18 | 608ZZ bearing, standard 22x8x7 mm |
| `imu/uci_har.zip` | 61005872 | `c00b803081a5c797…` | CC BY 4.0 (UCI HAR, Anguita et al. 2013) | https://archive.ics.uci.edu/static/public/240/human+activity+recognition+using+smartphones.zip | smartphone accelerometer+gyro 50 Hz, 30 subjects, 6 activities |

## Already on the machine (used in place or on copies)
- `tools/cerebrix-mcp/data/sentdex_extracted` — 1 230 files (1 089 labelled left/right/none), real OpenBCI 16-channel sessions of Harrison Kinsley's github.com/Sentdex/BCI (recovered via the Wayback Machine; provenance in tools/cerebrix-mcp/eeg_window.py). Shape (250, 16, 60) = frames × channels × spectral bins.
- `tools/cerebrix-mcp/data/karaone/MM05_extracted` — KaraOne imagined-speech subject MM05: raw EEGLAB `.set/.fdt`, 62 channels × 2 477 400 samples at 1 kHz. Three 120 s excerpts were cut to `~/ozone-data/real/eeg/karaone_mm05_{start,middle,late}_120s.npz` (56 MB each).
- `~/Projects/Hardware_Lab` KiCad projects (LoRa_Node_Pro: 3 footprints, no nets; Tucklet: empty 79-byte pcb) — copies only.
- `~/Downloads/ESP32-C5-WROOM-1…STEP` — module model, 288 solids.
- one music track in `~/Downloads` — read-only, name not recorded anywhere; a 30 s audio clip made for the sound-identification check was deleted after use.
- the operator's camera — NOT enabled (off, unconsented).
