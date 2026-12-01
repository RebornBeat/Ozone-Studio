# `to_emit_next` triage (2026-12-01) — 96 types after radar `LocatedAt`

Method: for each type, is the data its derivation needs ALREADY on the builder's nodes / analysis structs (then it can be built now), or must the extractor / reader carry it first (then the extractor work is the open item; the type stays in `to_emit_next`, never faked)?

**Built from data already present:** radar `LocatedAt` (target.geo_location → GeographicLocation node).

**Probed and kept (data present but the semantics are not settled; building would invent a meaning):**
- sonar `ShadowedBy` — the enum says "target casts acoustic shadow" while the only shadow data is the propagation model's shadow-zone rectangles (not nodes, empty at ProcessPing); needs shadow-zone nodes + the direction decided.
- radar `DetectedAtRange` — no range-bin nodes exist (only the map node); needs range-bin nodes or a decision to point at the map.
- radar `InterferesWith` — targets carry no frequency; needs interference-source detections.

**Needs the extractor / reader to carry the data first (by modality):**
- 3D (9): rig / skin weights, drivers, animation clips + channels, keyframes, cache refs, shader node links, UV sets; `CollidesWith` needs bounding boxes (spatial.rs) to nominate + a yes/no.
- CAD (7): feature-tree parameters, assembly mates, GD&T / PMI, datums, material assignment.
- biology (14), proteomics (7), dna (2): pathway / annotation / interaction database rows, expression matrix (the biology reader must expose them; the E10 pathway-membership leftover is the same gap).
- network (8): routing tables / CAM / LLDP / BGP / DNS / tunnel / firewall rows.
- electromagnetic (5), thermal (2), haptic (5), hyperspectral (2), geospatial (3), control (4), depth (4), kinematics (3), math (2), code (1), sound (3), radar (6 left), sonar (9): per-type reasons in `reserved_edge_types.json` `to_emit_next_reasons`.

**Next action per group:** extractor carriage first (a reader that exposes the rows), then the builder emits; where the relation is a judgement (CollidesWith, ReflectsFrom, CommunicatesWith, CorrelatesWith, HomologousTo, BioKinematicToMecha) a strength-N yes/no decides after a measured nomination.
