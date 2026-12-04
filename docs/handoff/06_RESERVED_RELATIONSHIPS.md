# Reserved relationship types: declared, deliberately not emitted

Ledger: `assets/pipelines/modalities/reserved_edge_types.json`. Totals: {'declared': 671, 'emitted': 543, 'reserved_with_reason': 121, 'derived_by_rule': 7, 'to_emit_next': 0}.
To "make a reserved type work": satisfy its reason, emit it (recipe A), delete it from `reserved`, then run the audit. The "kind of work" column is sorted by keywords in the
reason, so read the reason itself before acting.

The last column says whether the type's NAME appears in the cross-link tool, the host (`src/`) or the shared pipeline files. A reason that says another pass writes the type, with **no** in
that column, is a claim to treat as false until checked. A name appearing is not proof that it is written (it may be a list or a label).

**121 reserved types.**

| kind of work | count |
|---|---|
| needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | 44 |
| written by another pass: CHECK whether that pass writes it; if not, add it there | 42 |
| needs a judged site (recipe C) over a stated nomination | 17 |
| read the reason | 15 |
| retired on purpose (a more specific type replaced it): leave it unless the owner wants it back | 3 |

## 3D (8)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| ExportsToMJCF | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout_edge_names.rs |
| MaterialFrom126 | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout_edge_names.rs |
| ModifiesAnimation | needs F-curve modifiers; not exposed by the readers | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| NLABlends | needs NLA strips; no reader exposes them | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| SimilarTo | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. shape-descriptor neighbours nominate; yes/no judges | needs a judged site (recipe C) over a stated nomination | semantic_relations.rs, similarity.rs, cross_modal_index.rs… |
| SoundDescribes | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout_edge_names.rs |
| TextureUses | means a shader node uses a texture; needs shader-node → texture ids (MaterialInfo.texture_ids is material-level, not faked into this relation) | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| VertexGroupWeights | needs per-vertex weight data the mesh analysis does not carry | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |

## BCI (10)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| CognitiveStateFrom | needs feature provenance on the state estimate | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| CommandsRobotJoint | written by the cross-modal command pass as CommandsKinematicJoint | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout_edge_names.rs |
| DrivesMotorAction | needs decoded-to-action tie | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| EncodesTuning | needs unit tuning results tied to units | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| ErrorRelated | needs ERN-to-epoch tie | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| ExtendedFromEEG | superseded by ExtendedFromEEGGraph (emitted) | retired on purpose (a more specific type replaced it): leave it unless the owner wants it back | graph_fanout.rs, graph_fanout_edge_names.rs |
| PhaseLockedTo | needs LFP phase-locking results | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| PhysiologicallyConnects | needs BrainRegion nodes | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| SSVEPDetectedAt | needs SSVEP-to-frequency node tie | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| SpatialFilterOf | needs CSP-to-class assignment in the analysis | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |

## CAD (2)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| ConstraintLimitsDeformation | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. a constraint and a deformation nominate; judged (engineering judgement) | needs a judged site (recipe C) over a stated nomination | graph_fanout_edge_names.rs |
| ToleranceAffectsAssemblyFit | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. tolerance chain + mate nominate; judged | needs a judged site (recipe C) over a stated nomination | graph_fanout_edge_names.rs |

## audio (5)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| DescribedBy | written by the text cross-modal pass | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout.rs, graph_fanout_edge_names.rs |
| RelatesTo | generic; superseded by the typed relations | retired on purpose (a more specific type replaced it): leave it unless the owner wants it back | mod.rs, amt.rs, amt_loop.rs… |
| SimilarTo | similarity is a judgment/embedding result, not a derivation from time ranges | needs a judged site (recipe C) over a stated nomination | semantic_relations.rs, similarity.rs, cross_modal_index.rs… |
| SynchronizedWith | written by the pairing pass (EEG/video) when a pairing exists | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout.rs, graph_fanout_edge_names.rs |
| TranscribedTo | written by the speech_links / text cross-modal pass (needs a transcript graph) | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout.rs, graph_fanout_edge_names.rs |

## biology (6)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| CausesDisease | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged (causal claim) with evidence | needs a judged site (recipe C) over a stated nomination | graph_fanout_edge_names.rs |
| Differentiates | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. cell-type lineage: judged from the cluster markers | needs a judged site (recipe C) over a stated nomination | graph_fanout_edge_names.rs |
| DrivesProcess | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. pathway → biological process: judged | needs a judged site (recipe C) over a stated nomination | graph_fanout_edge_names.rs |
| InhibitsProcess | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | graph_fanout_edge_names.rs |
| PathologyOf | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | graph_fanout_edge_names.rs |
| RegulatesOrgan | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | graph_fanout_edge_names.rs |

## chemistry (3)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| DescribedBy | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout.rs, graph_fanout_edge_names.rs |
| ImplementedBy | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): text / code that implements the molecule model: crosslink pass | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout.rs, graph_fanout_edge_names.rs |
| SimilarTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for chemistry | written by another pass: CHECK whether that pass writes it; if not, add it there | semantic_relations.rs, similarity.rs, cross_modal_index.rs… |

## code (4)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| AlternativeTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for code | written by another pass: CHECK whether that pass writes it; if not, add it there | mod.rs, code_relations.rs, graph_fanout.rs… |
| Refactors | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for code | written by another pass: CHECK whether that pass writes it; if not, add it there | mod.rs, code_relations.rs, graph_fanout.rs… |
| RelatesTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for code | written by another pass: CHECK whether that pass writes it; if not, add it there | mod.rs, amt.rs, amt_loop.rs… |
| SimilarTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for code | written by another pass: CHECK whether that pass writes it; if not, add it there | semantic_relations.rs, similarity.rs, cross_modal_index.rs… |

## control (2)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| GainScheduledBy | needs the scheduling variable; not exposed | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| OutputToZero | needs a regulation target; not in the model files | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |

## depth (4)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| AbovePlane | needs the scene's up-axis convention, which the analysis does not declare (normal sign is ambiguous) | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout.rs, graph_fanout_edge_names.rs |
| BelowPlane | same: up-axis convention not declared | read the reason | graph_fanout.rs, graph_fanout_edge_names.rs |
| NormalField | needs per-point normals stored on the graph | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| ScanCoverage | needs sensor poses | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |

## dna (5)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| DescribedBy | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout.rs, graph_fanout_edge_names.rs |
| ImplementedBy | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): text describing the sequence: crosslink pass | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout.rs, graph_fanout_edge_names.rs |
| RegulatedBy | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for dna | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout_edge_names.rs |
| Regulates | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for dna | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout_edge_names.rs |
| SimilarTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for dna | written by another pass: CHECK whether that pass writes it; if not, add it there | semantic_relations.rs, similarity.rs, cross_modal_index.rs… |

## eeg (4)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| CausesChange | needs a causal/effective-connectivity result | needs a judged site (recipe C) over a stated nomination | graph_fanout_edge_names.rs |
| ConnectedTo | needs electrode positions (montage), not in the analysis | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout.rs, graph_fanout_edge_names.rs |
| DescribedBy | written by the eeg_trials / text link pass | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout.rs, graph_fanout_edge_names.rs |
| RecordedBy | needs a Device/Subject node the analysis does not carry | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |

## electromagnetic (2)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| DiffractsAround | needs edge geometry + frequency model | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| TDOALocalizes | needs ≥ 3 synchronised receivers | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |

## geospatial (6)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| Adjacent | synonym of Borders without a distance rule | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | amt.rs, graph_fanout.rs, graph_fanout_edge_names.rs |
| ChangedTo | needs two dated versions of a feature | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout.rs, graph_fanout_edge_names.rs |
| DerivedFromTerrain | needs the DEM the feature was derived from | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout.rs, graph_fanout_edge_names.rs |
| GeocodedFrom | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout_edge_names.rs |
| Intersects | on bounding boxes it equals Overlaps ∪ Borders ∪ Within (not duplicated); exact polygon intersection needs geometry | retired on purpose (a more specific type replaced it): leave it unless the owner wants it back | graph_fanout.rs, graph_fanout_edge_names.rs |
| NeighborOf | needs a distance rule not in the analysis | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout.rs, graph_fanout_edge_names.rs |

## hyperspectral (5)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| Precedes | nodes carry no time (chunk index only) | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | recognize.rs, semantic_relations.rs, graph_fanout.rs… |
| SpatiallyAdjacentTo | nodes carry no spatial extent | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout.rs, graph_fanout_edge_names.rs |
| StressIndicatorOf | no explicit id from a stress indicator to the health node | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| TemporalChangeFrom | needs two dated cubes | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout.rs, graph_fanout_edge_names.rs |
| VegetationIndexOf | no explicit id from an index to the assessed region/health node | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |

## image (5)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| DescribedBy | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout.rs, graph_fanout_edge_names.rs |
| Describes | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): caption text → image: crosslink | written by another pass: CHECK whether that pass writes it; if not, add it there | mod.rs, graph_fanout.rs, graph_fanout_edge_names.rs… |
| ImplementedBy | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): code that renders it: crosslink | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout.rs, graph_fanout_edge_names.rs |
| Represents | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): image ↔ entity: crosslink / judged | written by another pass: CHECK whether that pass writes it; if not, add it there | mod.rs, graph_fanout.rs, graph_fanout_edge_names.rs… |
| SimilarTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for image | written by another pass: CHECK whether that pass writes it; if not, add it there | semantic_relations.rs, similarity.rs, cross_modal_index.rs… |

## kinematics (2)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| GRFAppliesAt | needs ground-reaction-force data | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| TransmittedThrough | needs the transmission chain | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |

## math (8)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| Contradicts | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for math | written by another pass: CHECK whether that pass writes it; if not, add it there | semantic_relations.rs, mod.rs, amt.rs… |
| Derives | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for math | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout.rs, graph_fanout_edge_names.rs |
| Generalizes | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for math | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout.rs, graph_fanout_edge_names.rs, mod.rs… |
| ImplementedBy | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): code implementing it: crosslink | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout.rs, graph_fanout_edge_names.rs |
| Implies | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for math | written by another pass: CHECK whether that pass writes it; if not, add it there | semantic_relations.rs, mod.rs, graph_fanout.rs… |
| RepresentedBy | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): expression ↔ rendering: crosslink | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout.rs, graph_fanout_edge_names.rs |
| SimilarTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for math | written by another pass: CHECK whether that pass writes it; if not, add it there | semantic_relations.rs, similarity.rs, cross_modal_index.rs… |
| Specializes | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for math | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout.rs, graph_fanout_edge_names.rs, hooks.rs |

## network (4)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| AuthenticatedBy | needs an authentication product from the traffic analysis | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | semantic_relations.rs, graph_fanout_edge_names.rs |
| EncapsulatedIn | needs packet-level data | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| MirroredBy | needs SPAN config | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| NAT_ted_To | needs NAT table | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |

## proteomics (1)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| ColocalizesWithProtein | needs localisation data | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |

## radar (16)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| AssociatedWeather | no weather-cell ↔ target id in the analysis (VelocityVector.associated_target_id is a velocity association) | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| CausedBy | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | semantic_relations.rs, graph_fanout_edge_names.rs |
| Contradicts | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | semantic_relations.rs, mod.rs, amt.rs… |
| Elaborates | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | amt.rs, graph_fanout.rs, graph_fanout_edge_names.rs… |
| Enables | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | semantic_relations.rs, amt.rs, graph_fanout_edge_names.rs |
| ForkedFrom | no fork concept in a radar capture | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout.rs, graph_fanout_edge_names.rs |
| FormsImageOf | needs SAR image → scene/target ids; RadarPoint3D.source_sar_image_id links points, not targets | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout_edge_names.rs |
| FunctionalRole | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | semantic_relations.rs, graph_fanout_edge_names.rs |
| Implies | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | semantic_relations.rs, mod.rs, graph_fanout.rs… |
| InstanceOf | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | semantic_relations.rs, graph_fanout.rs, graph_fanout_edge_names.rs |
| PartOf | membership is carried by Contains/TracksTarget | read the reason | semantic_relations.rs, mcp_graph.rs, amt.rs… |
| Performs | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | semantic_relations.rs, graph_fanout_edge_names.rs |
| Prevents | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | semantic_relations.rs, graph_fanout_edge_names.rs |
| Summarizes | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | amt.rs, graph_fanout.rs, graph_fanout_edge_names.rs |
| Supports | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | cli.rs, mod.rs, mcp_graph.rs… |
| TemporalPrecedes | same relation as Precedes under another name; Precedes (+ TemporalFollows inverse) is emitted | read the reason | semantic_relations.rs, graph_fanout.rs, graph_fanout_edge_names.rs |

## sonar (4)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| FormsImageOf | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout_edge_names.rs |
| GeoreferencedAt | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout.rs, graph_fanout_edge_names.rs |
| PartOf | membership is carried by Contains | read the reason | semantic_relations.rs, mcp_graph.rs, amt.rs… |
| SpeciesSignature | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. target spectrum → species: judged | needs a judged site (recipe C) over a stated nomination | semantic_relations.rs, graph_fanout_edge_names.rs |

## sound (3)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| AmplitudeModulatedBy | needs the modulation analysis | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout_edge_names.rs |
| ExpressesState | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. call → behavioural state: judged | needs a judged site (recipe C) over a stated nomination | graph_fanout_edge_names.rs |
| SameIndividualAs | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. the sound-grouping site (E9) — emit its joined groups as edges | needs a judged site (recipe C) over a stated nomination | graph_fanout.rs, graph_fanout_edge_names.rs |

## thermal (7)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| AdjacentColdRegion | needs region geometry | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout.rs, graph_fanout_edge_names.rs |
| AffectsBiologicalProcess | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | semantic_relations.rs, graph_fanout_edge_names.rs |
| CausesContraction | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | graph_fanout_edge_names.rs |
| CausesExpansion | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | semantic_relations.rs, graph_fanout_edge_names.rs |
| EvolutionOf | needs a time series of fields | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | graph_fanout.rs, graph_fanout_edge_names.rs |
| GradientBetween | needs a gradient product between regions | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | semantic_relations.rs, graph_fanout_edge_names.rs |
| IsothermEncloses | needs isotherm contour geometry | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | semantic_relations.rs, graph_fanout_edge_names.rs |

## video (5)
| type | recorded reason | kind of work | name appears in |
|---|---|---|---|
| AppearsIn | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): entity (image / text) → video shot: crosslink | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout_edge_names.rs |
| DescribedBy | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout.rs, graph_fanout_edge_names.rs |
| SimilarTo | judgement, not derivation: written by the container-level relationship_judgement pass (graph_link / evidence_review, strength-N yes/no over candidates from shared/similarity.rs) — the in-crate builder has no model call site for video | written by another pass: CHECK whether that pass writes it; if not, add it there | semantic_relations.rs, similarity.rs, cross_modal_index.rs… |
| SynchronizedWith | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | crosslink.mjs, graph_fanout.rs, graph_fanout_edge_names.rs |
| TranscribedAs | written by a cross-modal pass (crosslink / speech_links / pairing, exact handles): speech transcript graph: crosslink / speech_links | written by another pass: CHECK whether that pass writes it; if not, add it there | graph_fanout.rs, graph_fanout_edge_names.rs |

## Derived by rule (not emitted by a pipeline: the graph derivation engine `src/graph_derive.rs` adds them)
Rules file: `assets/graph_derivation_rules.json`; run with `POST /graph/derive`.

- IMU: ExperiencesForce
- control: SetPointFor
- depth: DistanceTo
- haptic: CausesVibration, ContactLocatedAt
- sound: MaskingOf, HarmonicOf
