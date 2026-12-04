# Reserved relationship types: declared, deliberately not emitted

Ledger: `assets/pipelines/modalities/reserved_edge_types.json`. Totals: {'declared': 671, 'emitted': 543, 'reserved_with_reason': 121, 'derived_by_rule': 7, 'to_emit_next': 0}.
To "make a reserved type work": satisfy its reason, emit it (recipe A), delete it from `reserved`, then run the audit. The "kind of work" column is sorted by keywords in the
reason, so read the reason itself before acting.

The last column lists the ways this type CAN be written today (checked in the code):
* **cross-link rule**: a typed rule in `tools/graph-mcp/crosslink.mjs`, applied when the cross-link tool joins two graphs.
* **model-proposed (pipeline)**: the modality has a name → edge row, so its model relation path (`OnInferRelationships`) can emit it.
* **judged sidecar**: code only; written to `graphs/code_semantic_<project>__<relation>.json`, not into the graph.
* **nominate + judge script**: `tools/voicebox-presentation/nominate_similar.py` / `nominate_relations.py` propose pairs, `judge_relationships.py` decides; accepted pairs go into a REVIEW graph, never into the modality graph. None of these scripts has been run on real graphs.
* **none**: nothing can write it; the work is real.
`src/orchestrator/graph_fanout*.rs` only classifies edge names; it writes nothing.

**121 reserved types.**

| kind of work | count |
|---|---|
| needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | 44 |
| written by another pass: CHECK whether that pass writes it; if not, add it there | 42 |
| needs a judged site (recipe C) over a stated nomination | 17 |
| read the reason | 15 |
| retired on purpose (a more specific type replaced it): leave it unless the owner wants it back | 3 |

## 3D (8)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| ExportsToMJCF | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| MaterialFrom126 | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| ModifiesAnimation | needs F-curve modifiers; not exposed by the readers | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| NLABlends | needs NLA strips; no reader exposes them | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| SimilarTo | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. shape-descriptor neighbours nominate; yes/no judges | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline), nominate + judge script |
| SoundDescribes | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| TextureUses | means a shader node uses a texture; needs shader-node → texture ids (MaterialInfo.texture_ids is material-level, not faked into this relation) | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| VertexGroupWeights | needs per-vertex weight data the mesh analysis does not carry | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |

## BCI (10)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| CognitiveStateFrom | needs feature provenance on the state estimate | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| CommandsRobotJoint | written by the cross-modal command pass as CommandsKinematicJoint | written by another pass: CHECK whether that pass writes it; if not, add it there | model-proposed (pipeline) |
| DrivesMotorAction | needs decoded-to-action tie | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| EncodesTuning | needs unit tuning results tied to units | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| ErrorRelated | needs ERN-to-epoch tie | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| ExtendedFromEEG | superseded by ExtendedFromEEGGraph (emitted) | retired on purpose (a more specific type replaced it): leave it unless the owner wants it back | model-proposed (pipeline) |
| PhaseLockedTo | needs LFP phase-locking results | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| PhysiologicallyConnects | needs BrainRegion nodes | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| SSVEPDetectedAt | needs SSVEP-to-frequency node tie | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| SpatialFilterOf | needs CSP-to-class assignment in the analysis | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |

## CAD (2)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| ConstraintLimitsDeformation | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. a constraint and a deformation nominate; judged (engineering judgement) | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |
| ToleranceAffectsAssemblyFit | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. tolerance chain + mate nominate; judged | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |

## audio (5)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| DescribedBy | written by the text cross-modal pass | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| RelatesTo | generic; superseded by the typed relations | retired on purpose (a more specific type replaced it): leave it unless the owner wants it back | **none** |
| SimilarTo | similarity is a judgment/embedding result, not a derivation from time ranges | needs a judged site (recipe C) over a stated nomination | nominate + judge script |
| SynchronizedWith | written by the pairing pass (EEG/video) when a pairing exists | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| TranscribedTo | written by the speech_links / text cross-modal pass (needs a transcript graph) | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |

## biology (6)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| CausesDisease | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged (causal claim) with evidence | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |
| Differentiates | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. cell-type lineage: judged from the cluster markers | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |
| DrivesProcess | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. pathway → biological process: judged | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |
| InhibitsProcess | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |
| PathologyOf | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |
| RegulatesOrgan | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |

## chemistry (3)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| DescribedBy | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| ImplementedBy | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): text / code that implements the molecule model: crosslink pass | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| SimilarTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for chemistry | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |

## code (4)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| AlternativeTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for code | written by another pass: CHECK whether that pass writes it; if not, add it there | judged sidecar |
| Refactors | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for code | written by another pass: CHECK whether that pass writes it; if not, add it there | judged sidecar |
| RelatesTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for code | written by another pass: CHECK whether that pass writes it; if not, add it there | judged sidecar |
| SimilarTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for code | written by another pass: CHECK whether that pass writes it; if not, add it there | judged sidecar, nominate + judge script |

## control (2)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| GainScheduledBy | needs the scheduling variable; not exposed | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| OutputToZero | needs a regulation target; not in the model files | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |

## depth (4)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| AbovePlane | needs the scene's up-axis convention, which the analysis does not declare (normal sign is ambiguous) | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| BelowPlane | same: up-axis convention not declared | read the reason | model-proposed (pipeline) |
| NormalField | needs per-point normals stored on the graph | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| ScanCoverage | needs sensor poses | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |

## dna (5)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| DescribedBy | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| ImplementedBy | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): text describing the sequence: crosslink pass | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| RegulatedBy | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for dna | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| Regulates | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for dna | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| SimilarTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for dna | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |

## eeg (4)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| CausesChange | needs a causal/effective-connectivity result | needs a judged site (recipe C) over a stated nomination | **none** |
| ConnectedTo | needs electrode positions (montage), not in the analysis | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| DescribedBy | written by the eeg_trials / text link pass | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| RecordedBy | needs a Device/Subject node the analysis does not carry | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |

## electromagnetic (2)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| DiffractsAround | needs edge geometry + frequency model | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| TDOALocalizes | needs ≥ 3 synchronised receivers | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |

## geospatial (6)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| Adjacent | synonym of Borders without a distance rule | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| ChangedTo | needs two dated versions of a feature | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| DerivedFromTerrain | needs the DEM the feature was derived from | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| GeocodedFrom | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| Intersects | on bounding boxes it equals Overlaps ∪ Borders ∪ Within (not duplicated); exact polygon intersection needs geometry | retired on purpose (a more specific type replaced it): leave it unless the owner wants it back | model-proposed (pipeline) |
| NeighborOf | needs a distance rule not in the analysis | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |

## hyperspectral (5)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| Precedes | nodes carry no time (chunk index only) | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| SpatiallyAdjacentTo | nodes carry no spatial extent | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| StressIndicatorOf | no explicit id from a stress indicator to the health node | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| TemporalChangeFrom | needs two dated cubes | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| VegetationIndexOf | no explicit id from an index to the assessed region/health node | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |

## image (5)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| DescribedBy | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| Describes | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): caption text → image: crosslink | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| ImplementedBy | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): code that renders it: crosslink | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| Represents | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): image ↔ entity: crosslink / judged | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| SimilarTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for image | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |

## kinematics (2)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| GRFAppliesAt | needs ground-reaction-force data | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| TransmittedThrough | needs the transmission chain | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |

## math (8)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| Contradicts | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for math | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| Derives | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for math | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| Generalizes | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for math | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| ImplementedBy | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): code implementing it: crosslink | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| Implies | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for math | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| RepresentedBy | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): expression ↔ rendering: crosslink | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| SimilarTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for math | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| Specializes | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for math | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |

## network (4)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| AuthenticatedBy | needs an authentication product from the traffic analysis | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| EncapsulatedIn | needs packet-level data | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| MirroredBy | needs SPAN config | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| NAT_ted_To | needs NAT table | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |

## proteomics (1)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| ColocalizesWithProtein | needs localisation data | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |

## radar (16)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| AssociatedWeather | no weather-cell ↔ target id in the analysis (VelocityVector.associated_target_id is a velocity association) | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| CausedBy | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| Contradicts | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | **none** |
| Elaborates | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | **none** |
| Enables | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| ForkedFrom | no fork concept in a radar capture | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| FormsImageOf | needs SAR image → scene/target ids; RadarPoint3D.source_sar_image_id links points, not targets | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule, model-proposed (pipeline) |
| FunctionalRole | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| Implies | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| InstanceOf | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| PartOf | membership is carried by Contains/TracksTarget | read the reason | model-proposed (pipeline) |
| Performs | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| Prevents | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| Summarizes | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | **none** |
| Supports | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | **none** |
| TemporalPrecedes | same relation as Precedes under another name; Precedes (+ TemporalFollows inverse) is emitted | read the reason | model-proposed (pipeline) |

## sonar (4)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| FormsImageOf | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule, model-proposed (pipeline) |
| GeoreferencedAt | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| PartOf | membership is carried by Contains | read the reason | model-proposed (pipeline) |
| SpeciesSignature | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. target spectrum → species: judged | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |

## sound (3)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| AmplitudeModulatedBy | needs the modulation analysis | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| ExpressesState | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. call → behavioural state: judged | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |
| SameIndividualAs | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. the sound-grouping site (E9) — emit its joined groups as edges | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |

## thermal (7)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| AdjacentColdRegion | needs region geometry | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| AffectsBiologicalProcess | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |
| CausesContraction | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | **none** |
| CausesExpansion | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |
| EvolutionOf | needs a time series of fields | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| GradientBetween | needs a gradient product between regions | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| IsothermEncloses | needs isotherm contour geometry | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |

## video (5)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| AppearsIn | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): entity (image / text) → video shot: crosslink | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| DescribedBy | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| SimilarTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for video | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| SynchronizedWith | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| TranscribedAs | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): speech transcript graph: crosslink / speech_links | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |

## Derived by rule (not emitted by a pipeline: the graph derivation engine `src/graph_derive.rs` adds them)
Rules file: `assets/graph_derivation_rules.json`; run with `POST /graph/derive`.

- IMU: ExperiencesForce
- control: SetPointFor
- depth: DistanceTo
- haptic: CausesVibration, ContactLocatedAt
- sound: MaskingOf, HarmonicOf
