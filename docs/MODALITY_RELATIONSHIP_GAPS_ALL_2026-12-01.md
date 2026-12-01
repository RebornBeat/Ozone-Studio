# Per-modality relationships: ALL declared types vs emitted vs reserved vs GAPS, every doc reviewed (2026-12-01, CC)

**Operator (2026-12-01):** review all docs, root and older, for anything missing per modality (relations and all); nothing omitted; no builds, no tests.

**Method:** `tools/relationship_audit/audit_relationship_emission.py` (declared `*EdgeType` variants vs call sites) minus `assets/pipelines/modalities/reserved_edge_types.json` (intentional reserves with reasons) = the GAPS below. Each gap is classified: **reach** = `no code path` (declared only) or `model-string only` (a model-proposed relation of that name would be built, validation permitting, but nothing derives it); **class** = `judged` (a relationship-judgement site), `cross-modal pass` (written by crosslink / speech_links / pairing), or `domain` (derivable from measured structure where the data holds it, else needs data: decide per type). Static scan caveat as in the 2026-11-25 audit: a type built through another file or helper is a lead, verify at the call site.

## 1. Totals

| modality | declared | emitted | reserved | GAPS |
|---|---|---|---|---|
| 3D | 37 | 20 | 5 | 12 |
| BCI | 22 | 12 | 10 | 0 |
| CAD | 30 | 21 | 0 | 9 |
| IMU | 19 | 18 | 0 | 1 |
| audio | 13 | 8 | 5 | 0 |
| biology | 43 | 23 | 0 | 20 |
| chemistry | 12 | 9 | 1 | 2 |
| code | 14 | 7 | 0 | 7 |
| control | 31 | 24 | 0 | 7 |
| depth | 22 | 13 | 2 | 7 |
| dna | 15 | 8 | 1 | 6 |
| eeg | 10 | 6 | 4 | 0 |
| electromagnetic | 23 | 16 | 0 | 7 |
| geospatial | 33 | 24 | 4 | 5 |
| haptic | 20 | 13 | 0 | 7 |
| hyperspectral | 21 | 14 | 4 | 3 |
| image | 15 | 10 | 1 | 4 |
| kinematics | 30 | 25 | 0 | 5 |
| math | 18 | 8 | 0 | 10 |
| network | 27 | 15 | 1 | 11 |
| proteomics | 45 | 37 | 0 | 8 |
| radar | 38 | 15 | 4 | 19 |
| sonar | 25 | 12 | 3 | 10 |
| sound | 22 | 14 | 0 | 8 |
| text | 51 | 51 | 0 | 0 |
| thermal | 22 | 13 | 3 | 6 |
| video | 12 | 7 | 2 | 3 |

**Total gaps: 177** (text: 51 / 51 emitted after this session's edits; audio / EEG / BCI gaps are all reserved with reasons — J2–J4).

## 2. The gaps, per modality (type · class · reach)

### 3D (12)
`BoundTo` (domain; model-string only), `DrivenBy` (domain; model-string only), `Animates` (domain; model-string only), `Drives` (domain; model-string only), `KeyframeAt` (domain; model-string only), `NLABlends` (domain; model-string only), `ModifiesAnimation` (domain; no code path), `CollidesWith` (domain; model-string only), `CachedAs` (domain; model-string only), `ShaderConnectsTo` (domain; model-string only), `UVLayerOf` (domain; no code path), `SimilarTo` (judged; model-string only)

### CAD (9)
`ParametricDrivesFeature` (domain; model-string only), `ConstrainsComponent` (domain; no code path), `ToleranceChain` (domain; model-string only), `GDTAppliesTo` (domain; model-string only), `DatumOf` (domain; no code path), `RequiresMaterial` (domain; no code path), `ConstraintLimitsDeformation` (domain; model-string only), `ToleranceAffectsAssemblyFit` (domain; model-string only), `MatesWidth` (domain; model-string only)

### IMU (1)
`ExperiencesForce` (domain; model-string only)

### biology (20)
`CatalyzedBy` (domain; model-string only), `UpstreamOf` (domain; model-string only), `DownstreamOf` (domain; model-string only), `SubstrateOf` (domain; model-string only), `ProductOf` (domain; model-string only), `BoundTo` (domain; model-string only), `Transcribes` (domain; model-string only), `ExpressedIn` (domain; model-string only), `DrivesProcess` (domain; model-string only), `InhibitsProcess` (domain; model-string only), `OccursIn` (domain; model-string only), `Differentiates` (domain; model-string only), `CommunicatesWith` (domain; model-string only), `LigandReceptorOf` (domain; model-string only), `LocatedIn` (domain; model-string only), `PathologyOf` (domain; model-string only), `RegulatesOrgan` (domain; model-string only), `CorrelatesWith` (domain; model-string only), `CausesDisease` (domain; model-string only), `PhenotypeOf` (domain; model-string only)

### chemistry (2)
`SimilarTo` (judged; no code path), `ImplementedBy` (cross-modal pass; no code path)

### code (7)
`DependsOn` (judged; no code path), `References` (judged; no code path), `RelatesTo` (judged; no code path), `SimilarTo` (judged; no code path), `AlternativeTo` (judged; no code path), `Refactors` (judged; no code path), `Tests` (judged; no code path)

### control (7)
`Stabilizes` (domain; model-string only), `OutputsTrajectory` (domain; model-string only), `FeedforwardTo` (domain; model-string only), `NoisyFrom` (domain; model-string only), `OutputToZero` (domain; no code path), `SetPointFor` (domain; model-string only), `GainScheduledBy` (domain; no code path)

### depth (7)
`DistanceTo` (domain; model-string only), `SurfaceGeometryOf` (domain; model-string only), `FillsVolume` (domain; model-string only), `RegisteredTo` (domain; model-string only), `ReconstructedFrom` (domain; model-string only), `ScanCoverage` (domain; no code path), `NormalField` (domain; no code path)

### dna (6)
`TranscribesTo` (domain; no code path), `RegulatedBy` (domain; no code path), `Regulates` (domain; no code path), `HomologousTo` (domain; no code path), `SimilarTo` (judged; no code path), `ImplementedBy` (cross-modal pass; no code path)

### electromagnetic (7)
`ObstructedBy` (domain; model-string only), `ReflectsFrom` (domain; model-string only), `DiffractsAround` (domain; no code path), `TDOALocalizes` (domain; no code path), `AntennaPatternOf` (domain; model-string only), `TemporallyCorrelatedWith` (domain; model-string only), `PropagationModelOf` (domain; model-string only)

### geospatial (5)
`LocatedAt` (domain; model-string only), `ServedBy` (domain; model-string only), `ChangedTo` (domain; no code path), `DerivedFromTerrain` (domain; no code path), `OnRoute` (domain; model-string only)

### haptic (7)
`CausesVibration` (domain; model-string only), `CharacterizesMaterial` (domain; model-string only), `CorrelatesWithNormal` (domain; model-string only), `SlidesOn` (domain; model-string only), `IdentifiesMaterial` (domain; model-string only), `DeformsUnder` (domain; model-string only), `ContactLocatedAt` (domain; model-string only)

### hyperspectral (3)
`SimilarSpectralCurve` (domain; model-string only), `TemporalChangeFrom` (domain; model-string only), `ClassifiedAs` (domain; model-string only)

### image (4)
`SimilarTo` (judged; no code path), `Describes` (cross-modal pass; no code path), `ImplementedBy` (cross-modal pass; no code path), `Represents` (cross-modal pass; no code path)

### kinematics (5)
`DrivesJoint` (domain; model-string only), `GearMatesTo` (domain; model-string only), `TransmittedThrough` (domain; no code path), `BioKinematicToMecha` (domain; model-string only), `GRFAppliesAt` (domain; no code path)

### math (10)
`Derives` (judged; no code path), `Requires` (judged; no code path), `Implies` (judged; no code path), `References` (judged; no code path), `Generalizes` (judged; no code path), `Specializes` (judged; no code path), `Contradicts` (judged; no code path), `SimilarTo` (judged; no code path), `ImplementedBy` (cross-modal pass; no code path), `RepresentedBy` (cross-modal pass; no code path)

### network (11)
`RoutedThrough` (domain; model-string only), `ConnectedViaSwitch` (domain; model-string only), `LoadBalancedBy` (domain; model-string only), `AdvertisesPrefix` (domain; model-string only), `ResolvedBy` (domain; model-string only), `ForwardedBy` (domain; model-string only), `TunneledThrough` (domain; model-string only), `EncapsulatedIn` (domain; no code path), `MirroredBy` (domain; no code path), `BlockedBy` (domain; model-string only), `NAT_ted_To` (domain; no code path)

### proteomics (8)
`Catalyzes` (domain; model-string only), `Inhibits` (domain; model-string only), `ColocalizesWithProtein` (domain; no code path), `InhibitedBy` (domain; model-string only), `ActivatedBy` (domain; no code path), `SubstrateOf` (domain; no code path), `CoexpressedWith` (domain; model-string only), `DerivedFromGene` (domain; no code path)

### radar (19)
`DetectedAtRange` (domain; model-string only), `InterferesWith` (domain; model-string only), `DerivedFromPulse` (domain; model-string only), `LocatedAt` (domain; model-string only), `Performs` (judged; model-string only), `Implies` (judged; model-string only), `Contradicts` (judged; no code path), `Elaborates` (judged; no code path), `Summarizes` (judged; no code path), `Supports` (judged; no code path), `CausedBy` (judged; model-string only), `Enables` (judged; model-string only), `Prevents` (judged; model-string only), `FunctionalRole` (domain; model-string only), `InstanceOf` (domain; model-string only), `DerivedFrom` (domain; model-string only), `VersionOf` (domain; model-string only), `RefinesTo` (domain; model-string only), `ForkedFrom` (domain; no code path)

### sonar (10)
`DetectedAtRange` (domain; model-string only), `ReconstructsTo` (domain; model-string only), `PenetratesTo` (domain; model-string only), `SpeciesSignature` (domain; model-string only), `MovingWithVelocity` (domain; model-string only), `BeamformedFrom` (domain; model-string only), `ShadowedBy` (domain; model-string only), `PropagatesThrough` (domain; model-string only), `ScatteredBy` (domain; model-string only), `RefractedBy` (domain; model-string only)

### sound (8)
`ReconstructsTo` (domain; model-string only), `DerivedFromRawWaveform` (domain; model-string only), `ExpressesState` (domain; model-string only), `SameIndividualAs` (domain; model-string only), `PropagatesVia` (domain; model-string only), `MaskingOf` (domain; model-string only), `AmplitudeModulatedBy` (domain; no code path), `HarmonicOf` (domain; model-string only)

### thermal (6)
`AffectsBiologicalProcess` (domain; model-string only), `CausesExpansion` (domain; model-string only), `CausesContraction` (domain; no code path), `ThermalBridgeTo` (domain; model-string only), `HeatFluxThrough` (domain; model-string only), `EvolutionOf` (domain; model-string only)

### video (3)
`AppearsIn` (cross-modal pass; no code path), `SimilarTo` (judged; no code path), `TranscribedAs` (cross-modal pass; no code path)

## 3. What to do with each class (design; nothing built yet)

- **judged** (29): through the strength-N relationship judgement (the same primitive as E10: the static / extracted candidates nominate, a yes/no with evidence decides). Pairs come from the modality's own windows (E9 `windows_for`).
- **cross-modal pass** (9): written by `graph_crosslink` / speech_links / pairing passes (reserved list already says so for audio / EEG / BCI); the same handle-matching passes for image, video, chemistry, DNA, math, code.
- **domain** (139): per type, derive from the measured structure when the extracted data holds it (e.g. CAD `DatumOf`, `ToleranceChain`; 3D `KeyframeAt`, `UVLayerOf`; network `RoutedThrough`, `ForwardedBy`; radar `DetectedAtRange`; sonar `ShadowedBy`; biology `UpstreamOf` / `DownstreamOf` from the pathway graph), else add to `reserved_edge_types.json` WITH the reason (needs data X). **No type may stay silently declared-only.** The 61 with NO code path are the first to decide.
- The `RESERVED_EDGE_TYPES` Rust ratchet test (J1) exists as a file; it fails when a declared type has no call site and no reserve entry. The 177 are exactly what it would flag today.

## 4. J-ledger (2026-11-25) status, re-verified against the current code
J1 audit script ✔ (run today, output above) · J2 audio ✔ edited (`Follows/Overlaps/ContainedBy/BelongsToSection`; the rest reserved) · J3 EEG ✔ edited (6/10 emitted, 4 reserved) · J4 BCI ✔ edited (12/22, 10 reserved) · J5 `eeg_trials` extractor ✔ · J6 Lexeme link ✔ (`link_prompt_words.py`) · J7 pairing verifier ✔ · J8 `graph_link` + lineage ✔ · J9 satisfied by J8 · J10 entry_points ✔ · J11 EEG Measure ✎ (Welch band power edited) · J12 PARTLY (per-modality real graphs are a run step: audit lists 14 fixture dirs without a recorded graph) · J13 `fit_eeg_trials.py` ✔ · J14 Lexeme-hub join ✔ · J15 finding (legit) · J16 UI **captured, not built** (§5 of this doc).

## 5. Still captured-only (UI, last)
Graph query console, cell explorer, profile page, gate timeline, corpus / speaker comparison (J16, audit §8) — not built. Text graph renderers extended today (Paragraph, GrammarVerb, GrammarModifier, ModalityReference, Coreferences, Follows, Precedes, SubjectOf, ObjectOf, ModifiedBy, ReferencesModality); the other 25 modalities' renderers should add their newly emitted types the same way when the gaps close.

## 6. Every document reviewed for relationship content (by density of relationship / edge / cross-modal / span-out references)

| doc | lines | relationship refs |
|---|---|---|
| `docs/technical_documentation.md` | 4334 | 572 |
| `CHECKLIST.md` | 8036 | 351 |
| `OZONE_STUDIO_SPECIFICATION.md` | 10084 | 168 |
| `docs/RELATIONSHIP_CAPTURE_AUDIT_EEG_WORD_LINKING_AND_ALL_MODALITIES_2026-11-25.md` | 140 | 74 |
| `README.md` | 1776 | 72 |
| `docs/developer/ZSEI_ARCHITECTURE_DEEP_DIVE.md` | 1201 | 62 |
| `docs/developer/UI_UX_DEVELOPMENT_GUIDE.md` | 1962 | 53 |
| `docs/UI_ANIMATION_DESIGN_2026-11-03.md` | 222 | 44 |
| `docs/guides/RELATIONSHIP_GUIDE.md` | 372 | 42 |
| `docs/CONTEXT_FLOW_SPANOUT_FANOUT_AGGREGATION_REVIEW_2026-11-26.md` | 97 | 41 |
| `docs/philosophy/beyond-agents:why-true-AGI-uses-methodologies-instead-of-fixed-behaviors.md` | 584 | 40 |
| `docs/GRAPH_RELATIONSHIP_REGISTRY.md` | 273 | 33 |
| `docs/LIVING_GRAPH_STATUS.md` | 188 | 31 |
| `docs/ZERO_SHOT_CALL_REGISTRY.md` | 1038 | 29 |
| `docs/PER_MODALITY_FANOUT_GUIDE_2026-11-03.md` | 94 | 29 |
| `text_modality_guide.md` | 1008 | 28 |
| `docs/GRAPH_NATIVE_FANOUT_SPANOUT_SEARCH_FOR_ALL_TRAINING_2026-11-25.md` | 127 | 28 |
| `docs/STATE_CAPTURE_2026-11-08.md` | 150 | 27 |
| `docs/FULL_STATE_CAPTURE_AND_ALL_GAPS_2026-11-25.md` | 707 | 27 |
| `MASTER_ALIGNMENT_REPORT.md` | 1316 | 26 |
| `docs/MASTER_TEST_GUIDE.md` | 713 | 25 |
| `docs/GRAPH_G1_G24_EDIT_LEDGER_2026-11-25.md` | 65 | 25 |
| `docs/MODALITY_ENGINES_STACKING_AND_VIEWERS_2026-11-18.md` | 78 | 23 |
| `docs/GRAPH_TEST_PLAN.md` | 160 | 23 |
| `docs/EDIT_CAPTURE_2026-11-07.md` | 96 | 23 |
| `docs/SUPERSESSION_SURGERY_AND_CONTEXT_REVIEW_2026-11-26.md` | 142 | 21 |
| `docs/UI_UX_FORK_PLAN.md` | 345 | 20 |
| `docs/KEYWORD_CAPTURE_AND_ML_GUIDE.md` | 306 | 19 |
| `docs/DOCTRINE_VIOLATIONS_AUDIT_2026-11-04.md` | 301 | 19 |
| `docs/CAPABILITY_EXPANSION_REVIEW.md` | 140 | 19 |
| `docs/ALL_REMAINING_WORK_2026-11-26.md` | 343 | 18 |
| `docs/EDIT_MANIFEST_2026-11-04.md` | 102 | 17 |
| `docs/ZERO_SHOT_EXPANSION_GUIDE.md` | 511 | 16 |
| `docs/TEXT_RELATIONSHIPS_AND_GRAMMAR_REVIEW_2026-12-01.md` | 42 | 16 |
| `docs/REVIEW_WINDOWING_2026-11-06.md` | 179 | 16 |
| `docs/developer/STORAGE_INTEGRITY_GUIDE.md` | 528 | 15 |
| `docs/SPAN_OUT_AND_RESUME_2026-11-02.md` | 71 | 15 |
| `docs/REVIEW_CONTEXT_FLOW_2026-11-06.md` | 57 | 14 |
| `docs/GRAPH_NATIVE_UIUX_GUIDE.md` | 436 | 14 |
| `docs/GRAPH_FIRST_TRAINING_AND_TESTING_ALL_MODALITIES_2026-11-24.md` | 46 | 14 |
| `docs/TOP_DOWN_REVIEW_GUIDE.md` | 542 | 13 |
| `docs/JURISDICTION_REVIEW_REDESIGN_2026-11-15.md` | 62 | 13 |
| `docs/GRAPH_FEEDBACK_LOOPS_AUDIT_ALL_MODALITIES_2026-11-25.md` | 58 | 13 |
| `docs/BUILDER_REGISTRY.md` | 555 | 13 |
| `docs/guides/CONSCIOUSNESS_GUIDE.md` | 401 | 12 |

**Docs that carry per-modality relationship designs (read in full or by section for this review):** `text_modality_guide.md` (root; text — reviewed + built, see TEXT_RELATIONSHIPS_AND_GRAMMAR_REVIEW), `OZONE_STUDIO_SPECIFICATION.md` (root), `docs/GRAPH_RELATIONSHIP_REGISTRY.md` (code / math / text / image / cross-cutting; §3 stale, addendum written), `docs/RELATIONSHIP_CAPTURE_AUDIT_EEG_WORD_LINKING_AND_ALL_MODALITIES_2026-11-25.md` (the J-ledger, re-verified in §4), `docs/MODALITY_EXPANSION_GUIDE.md`, `docs/PER_MODALITY_FANOUT_GUIDE_2026-11-03.md`, `docs/GRAPH_FEEDBACK_LOOPS_AUDIT_ALL_MODALITIES_2026-11-25.md`, `docs/ALL_MODALITIES_GAP_ANALYSIS_AND_TRAINING_PLAN_2026-11-24.md`, `docs/MODALITY_TOOL_AFFINITY_GUIDE.md`, `docs/guides/RELATIONSHIP_GUIDE.md` (NOT a graph doc: it is the human↔OZONE relationship / trust guide — nothing to capture per modality), `docs/guides/amt-grafting-vs-claude-code-forks.md` (grafts, E12), `docs/guides/living-graph-field-guide.md`.

## 7. Spec-level relationship designs (`OZONE_STUDIO_SPECIFICATION.md`) not in the code (captured; nothing built)
| Spec section | Design | Code state (2026-12-01) |
|---|---|---|
| §8 Code analysis | `CallGraph` with `fan_in` / `fan_out` / `call_count` / `is_recursive` per node and edge | `Calls` edges exist (same-file + the structural call layer); no fan-in / fan-out / call-count / recursion flags |
| §8 | `DataFlowGraph` (Variable / Parameter / Return / Property / External nodes; Assignment / Transformation / PassThrough / Conditional edges) | **not built** (schema names only, outside the code pipeline) |
| §8 | `TypeDependency` (Inheritance / …) | `Extends` / `Implements` same-file only; the spec's typed dependency set not built |
| §8 | `DesignPattern` (Singleton … MVVM) + `ArchitecturalLayer` | **not built**: judgement sites (a pattern / layer is a judgement over the structure) — fits the E10 yes/no family |
| §8 | `QualityMetrics` (cyclomatic, cognitive, maintainability, test coverage, documentation coverage) | cyclomatic only in the code pipeline; the rest not built (measurements, derivable) |
| §8 / §26 | `PackageRelationType` (Direct / Transitive / Dev / Peer dependency) + `PackageUsageAnalysis` (imported items, usage patterns, version constraints, `breaking_if_changed`) | types declared (`src/types/external.rs`); **no builder**: package usage analysis is not run; code emits `Imports` but not `DependsOn` / `References` |
| §23 | External references (URL / package) without copying content | schema + registry present; link-time use partial |
| §27 | UI connection display (peers, sync, contribution, ZSEI depth) | partly: P2P chip + new Privacy chip; the contribution / depth display not built |
| §9 | Text document analysis | reviewed and built this session (TEXT_RELATIONSHIPS_AND_GRAMMAR_REVIEW) |

These fold into the code modality's 7 gaps (§2: `DependsOn`, `References`, `RelatesTo`, `SimilarTo`, `AlternativeTo`, `Refactors`, `Tests`) and the code graph-tool extractors (`codegraph.py`, `code_symbols.py`).

## 8. Landed-edit check (this session; all EDITED, not compiled)
Verified present in the working tree and committed: privacy.rs + /privacy/status + PrivacyChip; graft provenance + UI; review store + stalls / vote-retry rows; `OZONE_READING_WINDOW`, `window_batch.rs`, `all_pairs_plan`, host spans (gate, compliance, simulation, rule gate, blueprint, previous outputs, rechunk); `judge.rs` + `model_call.rs` and the 18 call sites; S20 local-CLI lock; compliance backoff; Path 3 (`process_chunk_path3`, `text_paragraph_boundaries`); tool selection judge + proposal; branch coverage; graph-first methodology gather; step-time capability identification; seeded doctrine gaps; text graph structure (paragraphs, hierarchy, Follows / Precedes, Coreferences, ModalityReference, grammar structure) + UI renderers. Ledgers: NOT_BUILT_REGISTER, TEST_ROWS_PER_EDIT, FULL_STATE §8–§12, ZERO_SHOT registry §42–§43, CALL_SITE review, CHECKLIST (additive).

## 9. Left (all edits first; then build + tests)
1. Decide each of the 61 no-code-path gaps: build (derive) or reserve with a reason; classify the 116 model-string-only ones the same way; write the Rust ratchet so the count can only fall.
2. The spec-level code designs in §7.
3. Per-modality UI renderer entries as types start being emitted; J16 UI (query console, cell explorer, profile page, gate timeline).
4. Everything in FULL_STATE §8.3 / §12; then build + tests.
