# Craft knowledge → modality measurements (operator 2026-11-18)

Principle: how people TEACH a craft (drawing, painting, modelling, music…) is a ready-made list of what a modality should be able to SEE. Each guide concept is mapped to a measurement computed from the data (never a label guessed), or listed as not yet computed. Open items stay visible.

## 1. Image — drawing and painting (researched this session)
Sources (web, 2026-11-18; they overlap heavily and differ on whether edges/light-shadow are their own heading): [Milan Art Institute — drawing fundamentals](https://blog.milanartinstitute.com/drawing-fundamentals/), [Sessions — Painting I preliminary drawing](https://documents.sessions.edu/eforms/courseware/coursedocuments/painting_i/lesson1.html), [Fiveable — drawing study guide](https://library.fiveable.me/art-and-literature/unit-7/drawing/study-guide/iZpcrQ3g8KPOOqnv), [Virtual Art Academy — notan](https://www.virtualartacademy.com/notan/), [Draw Paint Academy — notan](https://drawpaintacademy.com/notan/), [Portraits by NC — lost and found edges](https://portraits-by-nc.com/blogs/news/lost-and-found-edges), [Evolve Artist — fundamentals of painting](https://evolveartist.com/blog/how-to-make-realistic-paintings-fundamentals/).
Guide vocabulary: observation (draw what is there), line / contour, shape & proportion, form, value & shading, perspective (1-/2-point, atmospheric), gesture, composition; painting adds the "four fundamentals" values / edges / perception / colour, the notan (light-dark harmony, fewer values = stronger structure), the 3-value simplification (light / mid / dark), edge types hard / soft / lost-and-found, warm light & cool shadow.
| guide concept | measurement | status |
|---|---|---|
| value structure, key | luminance histogram, key (high/mid/low), tonal range | BUILT `ArtStudy` |
| notan | Otsu two-value split + dark share | BUILT |
| light / mid / dark | 3-class k-means (mean + area share) | BUILT |
| hard / soft edges | Sobel strength shares over edge pixels | BUILT |
| line & contour direction | gradient-orientation histogram (strength-weighted); horizontal / vertical / diagonal share | BUILT |
| colour temperature, warm light / cool shadow | warm-cool balance overall, in lights, in shadows | BUILT |
| direction of light | plane fit to a 16×16 luminance map: direction + directionality, or "diffuse" | BUILT |
| lost-and-found edges | needs contour tracing (edge continuity along a contour) | OPEN |
| perspective / vanishing points / atmospheric perspective | needs line-segment fitting; atmospheric = value/saturation vs depth (depth tool exists) | OPEN |
| proportion, gesture, form | structure/pose/depth (visual-mcp `pose_detect`, `depth_estimate`, `yolo_segment` cover parts) | OPEN (compose existing tools) |
| composition (thirds, balance, rhythm) | partly in the existing composition analysis | EXISTS, extend |
| colour harmony / palette relationships | hue relationships from the colour analysis | OPEN |
Built: pipeline 102 `ArtStudy` action (`assets/pipelines/modalities/image/art_study.rs`, 4 tests; also run on a real image) and the `art_study` tool in visual-mcp (screen, ingested image or a consented camera frame). Learning loop (how the system gets BETTER at seeing like an artist): the held-out-gated training pattern from docs/EARS_AS_TOOL_ARCHITECTURE_2026-11-17.md §3 — the measurements are features, human/consciousness labels ("this is a hard edge", "this light is warm") are the supervision. NOT built.

## 2. Other active modalities — same method, NOT yet researched
3D (assets/pipelines/modalities/3D), CAD, audio/sound (music theory: pitch, rhythm, timbre, harmony; speech: prosody), video, geospatial, etc. For each: find how the craft is taught (3D modelling: topology/edge-flow, silhouette, proportion, UV/texel density; CAD: dimensioning, tolerancing, constraints, design-for-manufacture; music: scales, rhythm, form), list the concepts, map each to a computed measurement, mark built / open. These searches have NOT been done; this section is the queue, not findings.

## 3. Camera / Ears live analysis (state)
Camera: capture pipeline verified (consent-gated, throw-away instance), but `/dev/video0` returns an all-zero frame in both MJPEG and YUYV even with a 2 s warm-up and 60 frames (max pixel 0, not even sensor noise) — a dead/IR-only sensor, a hardware/BIOS switch, or a driver issue; the operator says the lens is uncovered and the room dark with them faintly visible, which a working sensor would show as noise at least. OPEN: try another app (e.g. `cheese`) to tell hardware from software. Ears: mic capture verified (quiet room, no class heard); self-hearing identifies `Speech` through the tool. Live analysis loops (continuous camera/mic with consent) are not built.
