# 08 — Presentation plan v2 (play-by-play), ready for when Z.ai finishes

Not built. I make no deck and no change until the operator says go. This plan supersedes the first draft sent in chat on 2026-12-11.

## Principles
1. **Show only what ran.** Every scene is run on the built host on its real file the day before, and its graph contents are read back. A scene that did not run is cut or shown as a labelled design slide.
2. **Z.ai's register is the filter.** Z.ai's `STATIC_VS_CALL_SITES_2026-12-05.md` §7 lists arms that report success on invented values (INVENTED / CANNED / ECHO). A scene may use an arm only if the register marks it REAL or the arm has been re-checked line by line. (Example named there: kinematics `AnalyzeGait` — do not show.)
3. **Positive, true, specific.** No claim of diagnosis, no claim of animal translation, no claim of a cure. "Helps organise, link, measure and ask."
4. **Everything has a credit.** The credits come from `manifest.tsv` and each dataset's own README.
5. **People first.** Accessibility, health research, nature, repair, learning, heritage.

## Formats (one story, three lengths)
| Cut | Length | Use |
|---|---|---|
| Full | about 45 min, four acts | event, launch |
| Short | about 12 min (scenes marked ★) | social, press |
| Walk-through | live, no slides | investors, collaborators, scientists |

## The four acts
### ACT 1 — "Every file becomes a graph" (10 min)
| # | Scene | On screen | Real file | Gate |
|---|---|---|---|---|
| 1 ★ | Cold open: one question across everything | blank canvas fills as graphs appear | — | host up |
| 2 ★ | **A painting** — Vitruvian Man, Monet, Vermeer: composition, colour, symmetry as measured data | image graph + art study | image set | ran live 12-01 |
| 3 ★ | **A voice** — a Wikimedia spoken article → words, timing, speaker → graph | speech graph | wc_m105 | ran live 12-01 |
| 4 | **Music and film sound** — Sintel audio: structure, beats | audio graph | Sintel wav | ran live 12-01 |
| 5 | **A film** — Sintel video: shots, scenes, sound track synchronised to the audio graph | video + link | Sintel mp4 | ran live 12-01 |
| 6 | **The call graph** — the request flowing through every stage, every modality it used | call-graph deck (regenerate) | — | host up |

### ACT 2 — "For people" (13 min)
| # | Scene | On screen | Real file | Gate |
|---|---|---|---|---|
| 7 ★ | **Contactless heart and breathing** — a 60 GHz radar recording beside a finger reference: the signal, the rates, where they agree and where they do not | radar graph + chart | radar S1 sessions (CC BY 4.0) | needs radar reader run |
| 8 ★ | **Brain and language** — EEG epochs and heard speech on one timeline; "research layer, not diagnosis" | EEG + speech link | KaraOne + LibriSpeech | EEG ran live; link needs build |
| 9 | **Hearing for everyone** — speech in 11 languages (ar, de, es, fr, hi, ja, pt, ru, zh, en×2) as measured sound and text | speech_lang | speech_lang | needs LID / lexicons |
| 10 | **Accessibility switch** — one graph rendered as sound, as touch pattern, as large print | any graph → audio / haptic | any | needs build (sonification) |
| 11 | **Movement** — UCI HAR walking / sitting / standing / laying as measured motion (with the stated columns) | IMU graph | UCI HAR CSVs | blocked 12-01; needs stated columns |
| 12 | **Medicine as links** — haemoglobin protein, its DNA, a drug-like molecule (caffeine), a literature text, all linked | proteomics + DNA + chemistry + text | P69905, PhiX174, caffeine | queued; needs run |

### ACT 3 — "For the planet" (10 min)
| # | Scene | On screen | Real file | Gate |
|---|---|---|---|---|
| 13 ★ | **Crops from above** — Indian Pines hyperspectral land-cover and stress | hyperspectral graph | Indian Pines | needs run |
| 14 ★ | **A sheep's udder health** — thermal images from the TIDS dataset arranged by animal; the farmer's view | thermal graph | TIDS (CC BY 4.0) | needs run |
| 15 | **The map and the terrain** — countries, a DEM, a watershed, a viewshed | geospatial | Natural Earth (+ a DEM to fetch) | needs DEM |
| 16 ★ | **The animal kingdom as sound** — a bird, a whale, a bat, a bee, an elephant: call, spectrogram, measured profile, range | sound graphs + map | animal clips to fetch | files needed (07) |
| 17 | **Who is calling?** — a night of forest audio → species list on a map | sound + geospatial | field recording to fetch | files needed |
| 18 | **Radio and the air** — NTIA aerial RF measurements as a map of exposure | EM graph | NTIA ptr | needs run |
| 19 | **Evolution** — primate tree from Open Tree of Life | biology graph | otl_primates | ran live 12-01 |

### ACT 4 — "For makers" and "the future" (12 min)
| # | Scene | On screen | Real file | Gate |
|---|---|---|---|---|
| 20 ★ | **Fix it, don't bin it** — scan (3D bunny / duck), CAD ball bearing, a KiCad board, linked | 3D + CAD + PCB | mesh, 608ZZ, pic_programmer | PCB ran live; others need run |
| 21 | **A robot's body** — R2-D2 URDF as a kinematic model | kinematics | R2-D2 URDF | queued; check arm against register |
| 22 | **A network** — Zachary karate club graph; the Ozone graph analysed by its own tools | network | karate.gml | blocked 12-01 (route) |
| 23 | **Control** — a drive's input-output data and a model recovered from it | control | ced_all | needs run |
| 24 | **NanoFlowSIM** — the open precision-medicine platform as a reading-and-linking case: its 110 documents graphed and questioned; its device families mapped; body-map levels | text graph + slide | the NanoFlowSIM repo text | partner decision (05) |
| 25 ★ | **The voice we are building** — the v2.3 progression with the honest word-error numbers and a real human beside it | the existing voice page | LibriSpeech | exists; re-run after build |
| 26 ★ | **What it could become** — a short, clearly labelled vision montage from the 500+ ideas (files 01–05): speech banking, wildlife census, body map, repair, heritage | slides only | none | design only |
| 27 ★ | **Honesty and credits** — what runs, what does not, how it is tested, every source and licence | slide | manifest | always |

## Per-scene checklist (run for every scene before the show)
1. Real file present; checksum matches the manifest; licence shown.
2. Run through the built host; graph id recorded; graph contents read back (nodes, edges, one example question answered).
3. Z.ai register check: every arm used is REAL.
4. Narration written to describe only what the graph contains.
5. Fallback: a recorded capture of the run (screenshots + audio) for each scene, in case the live host fails.
6. Accessibility: captions, alt text, a transcript, readable colours, no flashing.
7. Privacy: no personal data; the radar participants are anonymised in the dataset (P01–P03); keep it that way.

## Narration
Recommended: a **human narrator** for the show (the operator or a person chosen for accessibility), with Ozone's own voice as scene 25 and a sonification moment in scene 10. Ozone's own voice is not yet intelligible enough to narrate a full show (about half the words wrong on the measured ruler); revisit after Z.ai's build and a re-run of the gate.

## The "wow" reel (30 seconds of the vision, drawn from files 01–05; labelled design-only)
A forest night becomes a species list; a whale call crosses a map; a heartbeat appears from a radar; a scanned broken part becomes a new one; a genome becomes music; a painting becomes touch; a body map glows where a sensor reads; a child hears a lost language. Each frame has a caption naming the idea ID (e.g. SN-01, RD-05, 3D-02, CM-123, CM-119, CM-001, SP-06).

## What I need from the operator before building anything
1. Go for building the deck once Z.ai confirms the build.
2. Narrator choice and format (live demo versus recorded captures inside slides).
3. Audience and length (full, short, walk-through).
4. NanoFlowSIM's role (partner act, appendix slide, or omitted) and whether its text may be shown.
5. Whether the animal-and-nature scenes may use fetched public clips (each licence checked and credited).
6. Medical wording (research and organisation only is recommended).
7. Whether to show the "none yet" capabilities as design-only slides, or leave them out.

## What I will do while waiting (read-only)
Nothing in the repo. I can, when asked, keep this folder current as Z.ai's commits land (which scenes are now unblocked), and prepare the exact narration text per scene from the real graph contents once they exist.
