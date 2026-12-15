# Cross-modal edge links and auto-run: what exists, what is missing, the plan (2026-12-15)

Supersedes the "auto-run is not built" statements in DESIGNED_NOT_BUILT_REGISTRY section 7 and in my own earlier captures. Read with CROSS_MODAL_AND_DUPLICATE_CAPABILITY_REVIEW_2026-12-14.md (duplicates, one owner per capability) and GENERATION_AND_CROSS_MODAL_PLAN_2026-12-14.md (image <-> 3D <-> video conversions).

## 1. What exists today (checked in the code)
1. **Affinity table** (assets/modality_affinity/default.json, GET/POST /modality/affinity): 16 rows (image, audio, text, 3D, CAD, electronics, video, geospatial, dna, proteomics, chemistry, kinematics, network, signal, code, math), each row = the modality's own pipeline, then the tools that run ON TOP as guests; every `autostart` is `none`. Carries `chains` (vfx_integration_check, cinema_review, blender_to_cad_to_pcb ...) as prose with a `not_built` list. NO rows for EEG, BCI, radar, sonar, thermal, IMU, haptic, hyperspectral, electromagnetic, depth, control, biology, sound.
2. **The auto-run pass IS built**: tools/affinity-runner/server.mjs (port 3287): `affinity_status`, `affinity_run {path, modality?, tools?}`, `affinity_job`, and a background `scan` that, only when `<data_dir>/tool_settings/affinity-runner.json` has `enabled:true` and a row/tool has `autostart:"scan"`, runs new files through the row's tools via the host's metered, jurisdiction-gated `/mcp/call` (max_per_tick, spacing_s). Default: nothing runs unasked; camera and microphone sources are never auto-run. So the earlier statement "auto-run not built" was wrong: what is missing is the rows, the switching on, and the cross-modal linking of what the tools produce.
3. **Tool routing / provider bindings** (src/tool_routing.rs, tool_binding.rs): how a methodology rule reaches a tool. Auto-run must go through this, not beside it.
4. **Per-crate cross-modal edge types**: 67 declared across 24 modalities (3D FusedFromDepth / FusedFromRadar / FusedFromSonar; thermal FusedWithVisible / EmissivityCorrelatesWithHSI / PlottedOnGeoMap; geospatial OverlaysRadarCoverage / OverlaysSonarBathymetry / OverlaysEMCoverage; haptic CorrelatesWithSurface3D / CorrelatesSoundEvent / CorrelatesWithThermal / MaterialCrossValidatedWithSpectral; hyperspectral LinkedToVegetationBiology / TissueLinkedToProteomics / MaterialCrossValidatedWith{Radar,Sonar}; kinematics MapsToArmatureIn3D / FeedsControlSystem; BCI FeedsControlSystem / CorrelatesWithIntent; network ImplementedByCode; depth RegisteredTo / FusedWith{Thermal,Radar,Sonar} ...). They are written as an edge from the graph root (or a node) to a **CrossModalRef placeholder node inside the same graph**, carrying the other side's description in properties (thermal FusedWithVisible: visible path, sizes, scale, method). Some are self-loops (from == to): 22 constructions flagged by a text heuristic (IMU, depth, electromagnetic, geospatial, haptic, hyperspectral, kinematics, network, sound, thermal), each to be checked. They link NOTHING in another graph. 11 declared types (audio / chemistry / dna / eeg / image / video DescribedBy, chemistry / dna / image / math ImplementedBy, 3D ExportsToMJCF) are never constructed.
5. **Host link hook** (src/zsei/hooks.rs on_cross_modality_link / process_cross_modality_link): asks a model to list links between two graphs, given only the NODE COUNT and the KEY NODE TYPES of each (not their content), and returns free-listed pairs. It has NO caller anywhere in src. It also breaks two doctrines: a judge must see the evidence, and judgements are yes/no strength-N, not a free list.
6. **CrossModalIndex** (src/cross_modal_index.rs, GET /cross-modal-pairs): a derived read model over `context.relationships` of containers whose modalities differ. It works, but only reads relationships that something has written; nothing writes cross-modal relationships between modality containers today.
7. **graph_on_link** (src/orchestrator/graph_on_link.rs): a linked file runs its pipeline's CreateGraph with `link_to_existing`; this is where a new graph could be offered to the link step.

## 2. The decision (taking the best of both, nothing dropped)
- The affinity table stays THE declarative registry (what can run on a modality, what chains exist); it is extended to every modality and to cross-modal chains as data.
- The affinity runner stays THE executor of table rows, and it executes only through host tool routing / `/mcp/call` (metered, gated). It is not a second runner and not superseded.
- Cross-modal LINKS are not a tool output: they are a host step after graphs exist: **rule nominates, judge confirms, edge is written on both containers' relationships, the placeholder ref node resolves to the target node.**
- Superseded and kept as legacy: the free-list hook (until the new step is built, run and gated); the per-crate placeholder edges stay as the statement of intent and become the nomination signal ("this graph wants a link of this kind").

## 3. Plan: cross-modal edges as real graph edges
**Step A, nominators from STATED evidence (no model)** per pair; a nomination carries its evidence:
| pair | what states the link |
|---|---|
| video <-> image | a frame at a timestamp = the image's keyframe; same file hash |
| video <-> audio | the video's audio track, same duration and clock |
| image <-> text | OCR text inside an image; caption / alt text; a document's embedded images |
| image <-> 3D | a render's source scene, camera pose; a texture file |
| 3D <-> CAD | export of a CAD body (same name, same bounding box, same volume); STEP / FCStd source |
| CAD <-> electronics | a PCB outline against a CAD face |
| 3D <-> kinematics | armature joints named like URDF / MJCF joints |
| kinematics <-> IMU / video | joint angles measured by IMU; pose estimated per frame |
| geospatial <-> radar / sonar / EM / thermal / sound / IMU | coordinates inside the region, same time interval |
| thermal <-> image | registered visible image (size, scale, method already stated) |
| hyperspectral <-> thermal / geospatial | same footprint / acquisition |
| depth <-> 3D / geospatial | registration result, same extent |
| chemistry <-> proteomics | a ligand's SMILES / identifier in a binding site; metabolite table row to a molecule |
| proteomics <-> biology | accession, gene name, pathway id shared |
| dna <-> proteomics | an ORF's translation equals a protein's sequence |
| dna <-> biology | gene id / locus |
| EEG <-> BCI <-> control | the decoded command and the controller input of the same session |
| code <-> network | a service's port / protocol and the code that implements it |
| text <-> math / code | formulas and code blocks inside a document |
| audio <-> sound | the same recording analysed two ways |
**Step B, judge**: the two nodes' real content is put to the yes/no strength-N judge ("does this frame show the same moment as that keyframe"); no evidence, no judgement; one asymmetric removal gate.
**Step C, write**: a typed edge in `context.relationships` of both containers (one writer), the CrossModalIndex then derives the pair; the per-crate CrossModalRef node is resolved to the target node (its property keeps the stated evidence).
**Step D, traversal**: span-out / fan-out / graph search may cross modality edges; the question "which frames show this object, which sound plays then, which sensor was there" becomes a traversal.
**Step E, auto-run chains**: rows for the thirteen missing modalities; the chains in the table become executable sequences (each step a routed tool call), run by the affinity runner with `autostart:"scan"` per row on the operator's switch; a produced graph is offered to Step A automatically.

## 4. Open items this creates (added to the work list)
- Extend the affinity table to EEG, BCI, radar, sonar, thermal, IMU, haptic, hyperspectral, electromagnetic, depth, control, biology, sound; give every row its own pipeline number.
- Replace the 22 self-loop placeholder constructions by ref nodes that resolve; construct or remove the 11 never-built DescribedBy / ImplementedBy / ExportsToMJCF types.
- Build Steps A-E; retire the free-list hook only after Step B-C are built, run and gated.
- Decide the switch policy (which rows may `scan`, by installation setting); camera / microphone stay never-auto.
- Judge call sites to register: one per pair above (cross-modal link confirmation), plus "is this chain step's output usable as the next step's input".
