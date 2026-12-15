# What the earlier implementation and specifications still give us (2026-12-14)
Source list: DELETED_HISTORY_NOT_YET_REVIEWED_2026-12-14.md. Read at OUTLINE level (every file's headings or types / operations) plus the sections named below read directly. Not line by line: that is in the full pass. Nothing is restored as code; ideas are captured against what exists today.

## 1. Verdicts by group
| group (lines) | what it was | today | verdict |
|---|---|---|---|
| shared-protocols (47k) | protocols between separate apps (SPARK, NEXUS, BRIDGE, ZSEI) | one host with pipelines, P2P | code superseded. IDEAS worth keeping: graceful degradation, health monitoring per component, instance / device coordination, zero-shot capability discovery, external-service definitions |
| consciousness core, self-control, human partnership (≈54k, 75 files) | very large type catalogues for self-governance and partnership | consciousness pipelines 39–54, monitor | code superseded (and score-based, against the no-confidence rule). IDEAS below |
| methodology from human guidance (9k) | guidance -> requirements -> iterative refinement with feedback -> quality assurance | methodology_create | FITS: worth carrying (see §2) |
| task orchestration (3k) | adaptive / interruptible orchestration | orchestrator, pause / resume | mostly covered; keep "universal interruption with safe resume" as a check |
| utils, scribe (10k) | helpers, basic text primitives | text pipeline | superseded |
| FORMAL_SPECIFICATION_v0.3, v0.3 TODO | the full design incl. consciousness pipelines 39–54 | ids 39–54 are all registered | the current system follows it; open deltas in §2 |
| Updates_Review(.md / _Cleaned) | list of modalities to build | 28 built | MISSING list in §3 |
| deployment, security, device-pairing guides (4k) | PKI, pairing, roles | auth, pairing, vault (part) | check in the full pass: certificate hierarchy, device-compromise response, multi-user roles |
| outdated prompt / readme / examples (8k) | 35 methodology examples | methodologies | the examples are a usable methodology test set |

## 2. Ideas to make work with today's system (register, then build)
| idea | from | fit today |
|---|---|---|
| Methodology from human guidance: extract requirements, refine in rounds with the person's feedback, check against quality standards | methodology runtime | rounds = judged loop with pause judge; standards = yes/no rules; feedback recorded as graph nodes |
| I-loop question bank by category and frequency (safety, belonging, …; ~100 questions) | v0.3 TODO 1.7 | today a short static list nothing calls (register row 142): load the bank as graph nodes, the I-loop picks by judgment |
| Consensus for changes to global knowledge | v0.1 / v0.3 TODO 1.18 | P2P marketplace and global graph writes: proposals + yes/no votes |
| Selective intervention: act only when it helps, keep each component's autonomy | consciousness core | a yes/no gate before the consciousness layer interrupts a walk |
| Human agency and decision authority: what may be delegated | partnership | approval gates exist; make delegation patterns explicit, user-set |
| Transparency provider: explain why something was done | partnership | each run already has spans; a plain explanation view over them |
| Suggestion processor: a person's suggestion enters the running work | partnership | chat as a scoped graph entity -> AMT branch |
| Graceful degradation and component health | protocols | route fallbacks exist; per-component health state and what still works without it |
| Zero-shot capability discovery | protocols | tool-creation on identified need (exists); discovery across devices |
| 35 worked methodology examples | examples | acceptance walks once the host runs |

## 3. Modalities planned then and not built now
Medical imaging (113), olfactory / chemical sensing (115), sensor time series & IoT (130), finite-element meshes (132), manufacturing process planning (133), blockchain ledgers (150), smart-contract traces (151), cryptographic protocol traces (152), spectroscopy / analytical chemistry (170, part covered by hyperspectral), crystallography beyond PDB (171), climate / environment model data (172), financial time series and transaction graphs (173), consciousness memory stream (190), self-reflection trace (191), multi-agent interaction trace (192), ethical-reasoning graph (193), cross-domain analogy graph (194).
Operator decides which to build. 190–194 overlap the consciousness store: would be graph views of it, not new pipelines (one owner per capability).
