# Generation models and cross-modality conversion — full plan (2026-12-14)
Starts AFTER the current list (docs/OZONE_STATE_CAPTURE_2026-12-14.md §3–§5) is complete. Nothing here is built. Source: operator, state capture §7 (confirmed by the operator 2026-12-14: Seedance).

## 1. Goal
Generate images and video with external / local models, break every result down natively into its modality graph, refine on the graph, and convert between all modalities in both directions (image <-> 3D, 3D -> 2D, video -> breakdown -> video, and every other pair), with the graph as the source of truth.

## 2. Model roles (confirm versions, access, licence and cost at start; none checked yet)
| role | candidates | note |
|---|---|---|
| video generation | Seedance (ByteDance) | confirmed by the operator; hosted API |
| image generation | Seedream (ByteDance's image model) or a local model | which one: operator |
| detection / segmentation / pose (breakdown side) | YOLO family and others | does not generate; several releases are AGPL |
| depth, masks, mesh from images, speech, audio | chosen per step | only where no native method exists; each labelled as model output |
Every model is a ROUTE in the existing model chain (not a new path): call site registered, privacy indicator states that content leaves the device, keys in the vault, downloads via download_check, fit on the 7.6 GB machine or run remotely.

## 3. The loop
1. REQUEST as a graph node: prompt, references, constraints (size, duration, style), requested outputs.
2. GENERATE: model call; store the file plus model, version, parameters, seed, cost, time. Never presented as captured reality: generated = marked on every derived node.
3. BREAK DOWN natively into the modality graph: image (regions, edges, colour, composition, detected objects), video (transitions, shots, keyframes, tracks, motion), audio (measures, events), text, 3D (mesh, parts, materials).
4. JUDGE against the request: yes/no strength-N per stated requirement, with the evidence shown to the judge. No scores.
5. REFINE: a failed requirement names the graph nodes concerned; edit on the graph (native edit where possible: crop, recolour, retime, move, replace a part) else regenerate only that part with the graph as conditioning. Loop while progress is made; a no-progress round is judged, then pauses.
6. KEEP every version (nothing dropped), with what changed and why.

## 4. Conversions (each: inputs, native part, model part, how it is checked)
| from -> to | method | check |
|---|---|---|
| 3D -> 2D image | native renderer (camera, light, material from the graph) | re-read silhouette / depth against the mesh |
| 3D -> video | native render of a camera or rig path | frame count, motion against the stated path |
| 2D -> 3D | depth / multi-view model, native meshing and measures | re-render from the source view and compare; unseen sides marked as model-invented |
| video -> 3D / motion | tracking, pose, multi-frame geometry | reprojection error on held-out frames |
| video -> images, audio, text | native split, keyframes, transcript | against the source |
| images / text -> video | Seedance, conditioned from the graph | breakdown of the result against the request |
| image <-> text | description from the breakdown; generation from the graph | round trip keeps the stated facts |
| audio / speech <-> text, image, video | existing voice and audio modalities | transcripts, event timings |
| CAD / PCB / geo / chemistry / charts <-> image, 3D | native renderers from the graph; image -> structure needs a model | measures against the graph |
Round trips are the main test: A -> B -> A, reporting what was preserved, changed or lost.

## 5. Graph form
One asset graph per item; `GeneratedFrom`, `DerivedFrom`, `RefinedFrom`, `ConvertedTo`, `DepictsSameAs` edges between modality graphs (check the existing relation types first); node-level provenance: captured | generated | converted | model-inferred. Editing uses the graph-segment editing already started for code, extended per modality.

## 6. Prerequisites (from the current list)
Graph conversion of every reader (§27); 3D component extraction, camera and material values; mesh bounding box / tessellation / booleans for CAD; object detection for image and video (none today); transcription chain; sound detectors; a native renderer (check what the 3D and UI parts already draw before writing one).

## 7. Phases, each done only when measured on real files
P0 decide models, access, licences, cost limits; register routes and call sites.
P1 breakdown: detector / segmenter in image and video, compared with labelled public data.
P2 native 3D -> 2D / video renderer, round-trip checks.
P3 image generation loop (generate, break down, judge, refine).
P4 Seedance video loop.
P5 2D / video -> 3D.
P6 all remaining pairs; marketplace / methodology entries so walks use them.

## 8. Operator decisions before P0
Image model (Seedream or local); hosted or local for each role; spend limit; which content may leave the device; AGPL acceptable or not; keys into the vault (operator does this).

## 9. Rules
Operator doctrine applies: yes/no judging, no confidence numbers, nothing invented or dropped, no caps, never refuse for size, no mocks, no real person's likeness altered or faked.
