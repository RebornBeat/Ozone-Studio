PURPOSE: call sites registered by the single edit-only fork and the follow-up edits of 2026-12-16 (numbers 190+; the shared review file CALL_SITE_EXPANSION_REVIEW_2026-11-17.md holds 1-185). Merge into it when the passes run. Nothing here is compiled or measured yet.

| # | where | rule today | disposition |
|---|---|---|---|
| 190 | math create_graph: a proof step References an axiom / theorem / definition the proof names | the step's statement contains the cited item's name (case-insensitive substring) | NOMINATES. A substring is a guess about meaning (a short name such as "A" or "f" occurs inside words). Written today with `basis` stated and NO judge: needs the relationship_judgement site (both nodes' content shown) before it is trusted; empty names are skipped. Known-answer set: a step that names the axiom vs a step that merely contains its letters. |
| 191 | eeg HomologousTo between mirror electrodes | the 10-20 / 10-10 numbering convention (odd = left, next even = right, same letters, same region) | KEEP STATIC: the convention IS the definition (shared/electrodes.rs `homologue`, 2 tests). Names outside the system have none. |
| 192 | video AppearsIn (track -> scene) | the track's appearance spans intersect the scene's time span (shared seconds > 0) | KEEP STATIC: a fact of two stated intervals; `shared_seconds` carried. Scene boundaries themselves are a call site elsewhere. |
| 193 | kinematics COMTrajectoryNode / C3D markers as Links | a series is ONE node; a marker is a point carried as a Link (BVH precedent) | decision, not a judgement: recorded in NODE_TYPE_DECISIONS. |
| 194 | residual < 0 means "point not observed" (C3D) | the format's stated convention | KEEP STATIC; the position is ABSENT (null), never 0. |
| 195 | netCDF fill value | the variable's own `_FillValue`; none stated = none assumed | KEEP STATIC; stated, never defaulted. |
