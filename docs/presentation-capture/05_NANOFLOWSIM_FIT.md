# 05 — NanoFlowSIM and Ozone: the reading and linking layer for a living patient model

Source read 2026-12-11: `https://github.com/RebornBeat/NanoFlowSIM` (public, MIT software / CERN OHL-W v2 hardware; README, TECHNICAL_DOCUMENTATION.md, and the device-folder listing). **Read-only; nothing in that repo was changed.**

## What it is (from its own text)
- **Three pillars:** (1) a Rust **simulation engine** — molecular, cellular, tissue and systemic layers; CRISPR, chemotherapy and immunotherapy combinations; back-testing against trials; patient-specific from **VCF** variants, proteomic profiles and **DICOM**-derived tissue geometry; blood–brain-barrier and tumour-microenvironment models; (2) the **Living Patient Body Map** — every data point pinned to an anatomical region with the **UBERON** ontology, five resolution levels (generic mesh → anthropometric → imaging-derived → live functional overlay → molecular/simulation overlay), patient-owned; (3) a **portable open-hardware ecosystem** — "50+" devices, open schematics, firmware and an NFS universal JSON protocol over BLE / USB-C / NFC.
- **Device codes (its own naming table):** PCR, SEQ, CRISPR, GELEC, dPCR (molecular); US, MRI, XRAY, OCT, MICRO (imaging); CGM, SWEAT, CHEM, OXY, BREATH (chemical); ECG, EEG, EMG, EOG, EDA, NEURAL (bioelectric); CAP (ingestible capsule), FLOW (flow cytometry), ENV (environmental), PATCH (multi-sensor), IMPLANT (implantable).
- **State today:** the repository holds **110 Markdown documents and no schematic, STEP or firmware files** (counted over the whole tree). Each device folder has README / specifications / theory of operation / assembly guide where present. So today NanoFlowSIM supplies **text and design, not hardware files**.

## Why it is the natural showcase
NanoFlowSIM's thesis — *every measurement, every modality, every moment, one platform* — is exactly what Ozone's graph-per-file plus cross-modal links does. NanoFlowSIM brings the **sensors and the simulation**; Ozone brings the **reading, linking, provenance, voice, privacy and question-answering** across everything those devices produce.

## Device family → Ozone modality (inferred from the naming table; to confirm against each device's data format)
| NFSIM family | Output kind | Ozone modality today | What is missing |
|---|---|---|---|
| ECG, EMG, EOG, EDA, OXY, CGM, SWEAT, BREATH, CHEM (time series) | physiological series | none specific (nearest: EEG / IMU / signal graph tool) | **NX-03 physiological series reader** |
| EEG, NEURAL | brain / neural recordings | **eeg**, **BCI** | NFS-JSON reader; real device files |
| IMPLANT | implant telemetry | **BCI** / signal | NFS-JSON reader |
| PCR, dPCR, SEQ, CRISPR, GELEC | genomic assays and sequences | **dna** (FASTA, VCF, GFF), **proteomics** | assay-curve reader; nanopore signal |
| CHEM, MICRO, FLOW | chemistry / cell counts | **chemistry**, new **microscopy / cytometry** | **NX-11** |
| US | ultrasound | nearest **sonar** + **image** | **NX-01 medical imaging** (DICOM) |
| XRAY, MRI, OCT | structural imaging | **image**, **3D**, **depth** | **NX-01** (DICOM series, volumes) |
| CAP | ingestible capsule | sensor stream + imaging | NFS-JSON + image |
| ENV | environmental | **geospatial**, **thermal**, chemistry | stream reader |
| PATCH | multi-sensor | several at once | per-sensor mapping |
| Simulation outputs | trajectories, heat maps | **3D**, **geospatial-like grids**, **hyperspectral-like grids** | simulation-result reader |
| Body-map mesh (UBERON) | anatomical mesh with tags | **3D** + ontology | UBERON ontology as a graph |
| Hardware design files (when published) | KiCad, Gerber, STEP, firmware | **PCB**, **CAD**, **code** | the files themselves |

## What Ozone adds to each pillar (all proposals)
**Simulation engine:** the simulation's inputs and outputs become graphs, so every simulated result points to the exact patient variant, scan region, ligand and paper it used; back-testing is a graph comparison, not a spreadsheet. A **judged review** (yes/no, strength-N) covers any claim a simulation makes about "similar to a known case".
**Body map:** an Ozone graph per region, linked by UBERON tags. Level 0–4 maps to: generic 3D → anthropometric 3D → DICOM-derived 3D → live overlay from device streams → variant and simulation overlay. History and live data sit in one structure.
**Hardware:** once KiCad / STEP / firmware are published, Ozone's PCB, CAD and code readers can check that an open device's firmware pins match its schematic, that its enclosure CAD matches its board, and that safety clearances hold — an independent, repeatable review of open medical hardware.
**Consent and ownership:** patient-owned data, consent ledger, local-only mode, nothing leaving the device unseen.
**Voice:** a patient asks the body map a question aloud and hears the answer in a voice they choose; a clinician asks across scans, genome and simulation at once.

## NanoFlowSIM-driven cross-modal ideas (extra to file 04; proposals)
- NF-01 **Patient-specific nanoparticle story** — variant (DNA) → receptor (proteomics) → ligand (chemistry) → delivery path (3D body map) → simulated outcome → literature (text). *Needs:* VCF, structure, DICOM, simulation output.
- NF-02 **Off-target atlas** — every predicted off-target of a guide RNA as a graph node beside gene function and tissue expression.
- NF-03 **Blood–brain-barrier explorer** — 3D vessel geometry, transport proteins, particle size, outcomes. *(3D + proteomics + chemistry)*
- NF-04 **Latent-reservoir map for HIV / herpes research** — where infected cell types sit on the body map, with candidate delivery routes.
- NF-05 **Ultrasound-guided delivery simulation** — an ultrasound sequence (sonar-class) registered onto the 3D body map beside the simulated particle path.
- NF-06 **ECG + EEG + glucose + breath on one timeline over a body mesh** — the continuous layer of the map, with events explained by text and sound.
- NF-07 **Open-lab-in-a-bag review** — an independent graph of each open device's BOM, firmware, schematic and tests, so a clinic can trust a $200 build.
- NF-08 **Low-resource clinic bundle** — which devices answer which question in a place with no hospital, with training in the local language by voice. *(speech + text + geospatial)*
- NF-09 **Environment → body** — ENV sensors (air, heat, noise) beside the person's physiology, to show exposure and response.
- NF-10 **Ingestible-capsule journey** — camera frames, pH, temperature along a 3D gut model.
- NF-11 **Clinical-trial back-test viewer** — simulated versus actual outcomes per patient group, all sources cited.
- NF-12 **Antimicrobial-resistance simulations** — CRISPR antibacterial delivery against resistance-gene maps from sequencing. *(DNA + chemistry + biology)*
- NF-13 **Patient teaching mode** — the same model explained at five reading levels, spoken, with 3D, for the patient and family.
- NF-14 **Rare-disease personalised-therapy sandbox** — a family's variant, simulated options, every assumption listed (research use).
- NF-15 **Ethics view** — consent, data location, who has seen what.

## What the show can honestly use today
- The **repo itself** as a real text corpus (110 documents) linked into Ozone's text graph — a real, public, MIT-licensed demonstration of reading a whole project into a graph and asking it questions. Needs: the text pipeline running on the built host.
- **Public stand-ins** for each NFSIM family (PhysioNet ECG / EEG, public DICOM, VCF, UniProt) — never presented as NanoFlowSIM device output.
- **Not available yet:** device data, schematics, firmware, simulation outputs. They go on the "files we need" list (file 07) with the right-to-receive note: obtained only from the repo owner or generated by the simulation.

## Decisions for the operator
1. Is NanoFlowSIM presented as a partner project, as a second act, or only as a "what Ozone could read" slide?
2. Should the show include the simulation's own outputs (needs the Rust engine run), or only imaging, genomic and sensor stand-ins?
3. Medical wording: research and organisation only (recommended), never diagnosis or treatment advice.
