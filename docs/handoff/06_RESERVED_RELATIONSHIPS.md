# Reserved relationship types: declared, deliberately not emitted

Ledger: `assets/pipelines/modalities/reserved_edge_types.json`. Totals: {'declared': 671, 'emitted': 601, 'reserved_with_reason': 63, 'derived_by_rule': 7, 'to_emit_next': 0}.
To "make a reserved type work": satisfy its reason, emit it (recipe A), delete it from `reserved`, then run the audit. The "kind of work" column is sorted by keywords in the
reason, so read the reason itself before acting.

The last column lists the ways this type CAN be written today (checked in the code):
* **cross-link rule**: a typed rule in `tools/graph-mcp/crosslink.mjs`, applied when the cross-link tool joins two graphs.
* **model-proposed (pipeline)**: the modality has a name → edge row, so its model relation path (`OnInferRelationships`) can emit it.
* **judged sidecar**: code only; written to `graphs/code_semantic_<project>__<relation>.json`, not into the graph.
* **nominate + judge script**: `tools/voicebox-presentation/nominate_similar.py` / `nominate_relations.py` propose pairs, `judge_relationships.py` decides; accepted pairs go into a REVIEW graph, never into the modality graph. None of these scripts has been run on real graphs.
* **none**: nothing can write it; the work is real.
`src/orchestrator/graph_fanout*.rs` only classifies edge names; it writes nothing.

**63 reserved types.**

| kind of work | count |
|---|---|
| written by another pass: CHECK whether that pass writes it; if not, add it there | 29 |
| needs a judged site (recipe C) over a stated nomination | 14 |
| read the reason | 14 |
| needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | 4 |
| retired on purpose (a more specific type replaced it): leave it unless the owner wants it back | 2 |

## 3D (3)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| ExportsToMJCF | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| MaterialFrom126 | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| SoundDescribes | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |

## BCI (2)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| CommandsRobotJoint | written by the cross-modal command pass as CommandsKinematicJoint | written by another pass: CHECK whether that pass writes it; if not, add it there | model-proposed (pipeline) |
| ExtendedFromEEG | superseded by ExtendedFromEEGGraph (emitted) | retired on purpose (a more specific type replaced it): leave it unless the owner wants it back | model-proposed (pipeline) |

## audio (5)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| DescribedBy | written by the typed DescribedBy rule of tools/graph-mcp/crosslink.mjs when the cross-link tool joins this graph with a text graph on an exact handle (audio / eeg rule added 2026-12-03) | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| RelatesTo | generic; superseded by the typed relations | retired on purpose (a more specific type replaced it): leave it unless the owner wants it back | **none** |
| SimilarTo | no automatic writer: nominate_similar.py (chemistry fingerprint, or `features` over measured node properties) proposes pairs, judge_relationships.py decides into a REVIEW graph | needs a judged site (recipe C) over a stated nomination | nominate + judge script |
| SynchronizedWith | written by the typed video → audio SynchronizedWith rule of tools/graph-mcp/crosslink.mjs when the cross-link tool joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| TranscribedTo | no automatic writer (an earlier reason said a cross-modal pass writes it; no such rule exists). Candidate pairs: tools/voicebox-presentation/nominate_relations.py `names`, decided by judge_relationships.py into a REVIEW graph, never into the modality graph | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |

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
| DescribedBy | written by the typed DescribedBy rule of tools/graph-mcp/crosslink.mjs when the cross-link tool joins this graph with a text graph on an exact handle (audio / eeg rule added 2026-12-03) | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| ImplementedBy | no automatic writer (an earlier reason said a cross-modal pass writes it; no such rule exists). Candidate pairs: tools/voicebox-presentation/nominate_relations.py `names`, decided by judge_relationships.py into a REVIEW graph, never into the modality graph | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| SimilarTo | no automatic writer: nominate_similar.py (chemistry fingerprint, or `features` over measured node properties) proposes pairs, judge_relationships.py decides into a REVIEW graph | needs a judged site (recipe C) over a stated nomination | nominate + judge script |

## code (4)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| AlternativeTo | written by the code pipeline's judged project relations to graphs/code_semantic_<project>__<relation>.json (SimilarTo and Refactors automatic; AlternativeTo and RelatesTo on request), not into the graph | written by another pass: CHECK whether that pass writes it; if not, add it there | judged sidecar |
| Refactors | written by the code pipeline's judged project relations to graphs/code_semantic_<project>__<relation>.json (SimilarTo and Refactors automatic; AlternativeTo and RelatesTo on request), not into the graph | written by another pass: CHECK whether that pass writes it; if not, add it there | judged sidecar |
| RelatesTo | written by the code pipeline's judged project relations to graphs/code_semantic_<project>__<relation>.json (SimilarTo and Refactors automatic; AlternativeTo and RelatesTo on request), not into the graph | written by another pass: CHECK whether that pass writes it; if not, add it there | judged sidecar |
| SimilarTo | written by the code pipeline's judged project relations to graphs/code_semantic_<project>__<relation>.json (SimilarTo and Refactors automatic; AlternativeTo and RelatesTo on request), not into the graph | written by another pass: CHECK whether that pass writes it; if not, add it there | judged sidecar, nominate + judge script |

## dna (2)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| DescribedBy | written by the typed DescribedBy rule of tools/graph-mcp/crosslink.mjs when the cross-link tool joins this graph with a text graph on an exact handle (audio / eeg rule added 2026-12-03) | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| ImplementedBy | no automatic writer (an earlier reason said a cross-modal pass writes it; no such rule exists). Candidate pairs: tools/voicebox-presentation/nominate_relations.py `names`, decided by judge_relationships.py into a REVIEW graph, never into the modality graph | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |

## eeg (1)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| DescribedBy | written by the typed DescribedBy rule of tools/graph-mcp/crosslink.mjs when the cross-link tool joins this graph with a text graph on an exact handle (audio / eeg rule added 2026-12-03) | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |

## geospatial (2)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| Adjacent | synonym of Borders without a distance rule | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| GeocodedFrom | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |

## image (5)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| DescribedBy | written by the typed DescribedBy rule of tools/graph-mcp/crosslink.mjs when the cross-link tool joins this graph with a text graph on an exact handle (audio / eeg rule added 2026-12-03) | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| Describes | no automatic writer (an earlier reason said a cross-modal pass writes it; no such rule exists). Candidate pairs: tools/voicebox-presentation/nominate_relations.py `names`, decided by judge_relationships.py into a REVIEW graph, never into the modality graph | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| ImplementedBy | no automatic writer (an earlier reason said a cross-modal pass writes it; no such rule exists). Candidate pairs: tools/voicebox-presentation/nominate_relations.py `names`, decided by judge_relationships.py into a REVIEW graph, never into the modality graph | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| Represents | no automatic writer (an earlier reason said a cross-modal pass writes it; no such rule exists). Candidate pairs: tools/voicebox-presentation/nominate_relations.py `names`, decided by judge_relationships.py into a REVIEW graph, never into the modality graph | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| SimilarTo | no automatic writer: nominate_similar.py (chemistry fingerprint, or `features` over measured node properties) proposes pairs, judge_relationships.py decides into a REVIEW graph | needs a judged site (recipe C) over a stated nomination | nominate + judge script |

## math (2)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| ImplementedBy | no automatic writer (an earlier reason said a cross-modal pass writes it; no such rule exists). Candidate pairs: tools/voicebox-presentation/nominate_relations.py `names`, decided by judge_relationships.py into a REVIEW graph, never into the modality graph | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| RepresentedBy | no automatic writer (an earlier reason said a cross-modal pass writes it; no such rule exists). Candidate pairs: tools/voicebox-presentation/nominate_relations.py `names`, decided by judge_relationships.py into a REVIEW graph, never into the modality graph | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |

## network (1)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| AuthenticatedBy | needs an authentication product from the traffic analysis | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |

## radar (14)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| CausedBy | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| Contradicts | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | **none** |
| Elaborates | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | **none** |
| Enables | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| ForkedFrom | no fork concept in a radar capture | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | **none** |
| FunctionalRole | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| Implies | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| InstanceOf | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| PartOf | membership is carried by Contains/TracksTarget | read the reason | model-proposed (pipeline) |
| Performs | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| Prevents | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | model-proposed (pipeline) |
| Summarizes | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | **none** |
| Supports | template-inherited discourse type (copied from the text enum); radar relations are physics-typed (range, pulse, interference). Only reachable through the validated zero-shot path if a model proposes it with verbatim evidence | read the reason | **none** |
| TemporalPrecedes | same relation as Precedes under another name; Precedes (+ TemporalFollows inverse) is emitted | read the reason | model-proposed (pipeline) |

## sonar (3)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| FormsImageOf | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule, model-proposed (pipeline) |
| GeoreferencedAt | written by graph_crosslink's TYPED rule (tools/graph-mcp/crosslink.mjs, 2026-11-25) when an exact-handle / Lexeme-hub link joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| PartOf | membership is carried by Contains | read the reason | model-proposed (pipeline) |

## sound (2)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| ExpressesState | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. call → behavioural state: judged | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |
| SameIndividualAs | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. the sound-grouping site (E9) — emit its joined groups as edges | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |

## thermal (3)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| AffectsBiologicalProcess | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |
| CausesContraction | model-proposed only: the thermal pipeline's relation path can emit it (name → edge row and prompt entry added 2026-12-03); no deterministic construction | needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B) | model-proposed (pipeline) |
| CausesExpansion | judgement: emitted only through the validated zero-shot relation path (accepted relations with verbatim evidence + domain edge mapping); no deterministic construction. judged | needs a judged site (recipe C) over a stated nomination | model-proposed (pipeline) |

## video (5)
| type | recorded reason | kind of work | can be written by |
|---|---|---|---|
| AppearsIn | no automatic writer (an earlier reason said a cross-modal pass writes it; no such rule exists). Candidate pairs: tools/voicebox-presentation/nominate_relations.py `names`, decided by judge_relationships.py into a REVIEW graph, never into the modality graph | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |
| DescribedBy | written by the typed DescribedBy rule of tools/graph-mcp/crosslink.mjs when the cross-link tool joins this graph with a text graph on an exact handle (audio / eeg rule added 2026-12-03) | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| SimilarTo | no automatic writer: nominate_similar.py (chemistry fingerprint, or `features` over measured node properties) proposes pairs, judge_relationships.py decides into a REVIEW graph | needs a judged site (recipe C) over a stated nomination | nominate + judge script |
| SynchronizedWith | written by the typed video → audio SynchronizedWith rule of tools/graph-mcp/crosslink.mjs when the cross-link tool joins the two graphs | written by another pass: CHECK whether that pass writes it; if not, add it there | cross-link rule |
| TranscribedAs | no automatic writer (an earlier reason said a cross-modal pass writes it; no such rule exists). Candidate pairs: tools/voicebox-presentation/nominate_relations.py `names`, decided by judge_relationships.py into a REVIEW graph, never into the modality graph | written by another pass: CHECK whether that pass writes it; if not, add it there | nominate + judge script |

## Derived by rule (not emitted by a pipeline: the graph derivation engine `src/graph_derive.rs` adds them)
Rules file: `assets/graph_derivation_rules.json`; run with `POST /graph/derive`.

- IMU: ExperiencesForce
- control: SetPointFor
- depth: DistanceTo
- haptic: CausesVibration, ContactLocatedAt
- sound: MaskingOf, HarmonicOf
