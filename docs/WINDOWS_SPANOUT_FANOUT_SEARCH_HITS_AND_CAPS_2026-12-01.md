# How windows / chunks / span-out / fan-out / graph search / hits work, and every cap (2026-12-01, CC; EDITED, not compiled)
**Operator:** "all gaps should be captured … modality and cross modality … windows / chunks and how it works, no caps … span out, fan out, graph search, all hits for training."

## 1. The mechanics (verified in code)
| Mechanism | How it works | Where |
|---|---|---|
| **Reading window** | the smallest context window among the base model and every model in the fallback chain, exported to pipelines as `OZONE_READING_WINDOW` (else `OZONE_CONTEXT_LENGTH`); unknown → the host's labelled 8192 default | `config/mod.rs to_pipeline_env`; `shared/semantic_relations.rs reading_window_tokens`; `shared/window_batch.rs` |
| **Chunking (text)** | `chunk_text` splits at ≈ ¼ of the window (4 chars / token); per-chunk carries (section, paragraph, sentence fragment, open modality block); per-chunk checkpoints (E2) | text/main.rs |
| **Item windows (other modalities)** | independent items → `window_batch::batches` (derived size, in order, every item sent); relations → `semantic_relations::windows_for` (token-aware, ~half overlap) or `all_pairs_plan` (every batch pair, non-recursive); grouping → windows + union-find; time series → batches with the preceding window as context (E9) | shared/*.rs, modality crates |
| **Host spans (E9 §8)** | gate / compliance / simulation / rule gate / blueprint judged per span with asymmetric merges; oversize AMT chunks re-chunked; the request is never cut; previous outputs newest first | stages.rs, amt.rs |
| **Span-out** | best-first from scored seeds along captured relationships (`context.relationships`, relation-class weights, structural children, parent) until the TOKEN BUDGET is full, the frontier is empty, or the derived fetch cap (reported, never silent); infrastructure containers are never expanded through; project / workspace scope | span_out.rs |
| **Fan-out (per modality)** | every edge type of every modality classified (Structure .90 / Order .95 / Flow .88 / CrossModal .85 / Spatial .75 / Similarity .70 / Other .60 / Provenance .35); a graph's digest walks FLOW / ORDER edges from its entries, then structure, spatial, similarity, cross-modal links, whole lines only; `span_out` packs the digest lines | graph_fanout.rs |
| **Graph search (node level)** | `graph_index`: per graph file an in-memory index (node positions, ids by type, out / in adjacency by edge type), query = select + where + steps + group_by + aggregate; "NOTHING is capped: counts and aggregates cover every match" (`row_limit` only limits returned rows, default none); cache budget `OZONE_GRAPH_INDEX_MB` (default 1 GiB, LRU, an mtime-checked rebuild — a memory budget, not a coverage limit) | graph_index.rs, `/graph/query` |
| **Search (container level)** | keyword search + SEMANTIC search (`top_k` from the caller; 0 = all) + `Traverse` (`max_results` from the caller) | zsei/query.rs, traversal.rs |
| **Methodology gather** | GRAPH FIRST (span-out from the run's captured graphs), keyword second, edge widening, relevance judgement (2026-12-01) | orchestrator/mod.rs |
| **Hits (training data)** | `keyword_hits.jsonl` (gathered / kept / dropped / packed / applied … per container + terms) and `judgment_samples.jsonl` (every yes/no verdict with its question, strength and label); NEVER rotated, truncated or limited; rolled up into containers by an offset-tracked fold | keyword_program.rs |
| **Cross-modality** | (a) in-graph: `ModalityReference` nodes + `ReferencesModality` (text), per-modality cross-modal edge classes; (b) container-level: `graph_link` / `corpus_index` / `link_lineage`, the Lexeme hub join (`crosslink.mjs`), `ReferencesModality` links text graph ↔ embedded-modality graph (`graphs.rs`); (c) span-out follows these as relations | graphs.rs, crosslink.mjs, tools/shared/graph_record.mjs |

## 2. Edits made THIS PASS (no caps / hits / measurement)
| Edit | Was | Now |
|---|---|---|
| span-out score floor | fixed `SCORE_FLOOR = 0.02`: a neighbour reached through weak edges was never queued even with budget left | 0.0 by default (bounded by the token budget, the reported fetch cap, and the empty frontier); `OZONE_SPAN_OUT_SCORE_FLOOR` override |
| hits from pipelines | only host-side `record_judgment` wrote `judgment_samples.jsonl`; pipeline-side verdicts (every text vote, every E10 judgement site) were not training samples | `k_validation::record_judgment_sample` (same row schema); `judge::verdict_record` and the text `confirm_times` call it: every verdict, kept or rejected, is a labelled hit |
| geospatial emission | rings cut at 2000 points, polygons at 64 holes (geometry silently lost) | all points, all holes |
| video keyframes | I-frame list cut at 400 | all keyframes |
| IMU harmonics | peaks cut to 5 | every peak above 10 % of the dominant |
| chemistry geometry | angles cut at 600; near contacts top 200; near-contact search SKIPPED above 5000 atoms | all angles; all near contacts, nearest first; exact cell-grid search for every size |
| network resilience | heuristic LABELS: diameter = √n, avg path = log_d n, "clustering" = density, connectivity = min degree, "single points of failure" = leaves, "betweenness" = degree / n top 5 | MEASURED: BFS distances, Brandes betweenness for every node, true mean clustering coefficient, articulation points, bridges; connectivity 0 / 1 / lower bound 2 (stated) |

## 3. Cap inventory (every candidate found; verdict)
| Where | Cap | Verdict |
|---|---|---|
| prompt/main.rs `context_length.min(8192)` (local CLI) | local runtime ctx bound | physical: the loaded model's window (BitNet 2B = 4096); documented there |
| audio `MAX_ANALYSIS_FRAMES = 40_000` | widens the hop (never beyond the window) so every sample is read | correct guard (2026-11-27 fix) |
| video `MAX_INLINE_FRAME_BYTES` | inline vs by-path delivery of one frame | not a data cut (the path is always given) |
| geospatial `MAX_CELLS_PER_ITEM` | grid-index strategy: oversize items kept in a list every query checks | not a data cut |
| text `MAX_ATTEMPTS = 2` (×7) / `MAX_*_ATTEMPTS` | retries for unreadable model replies; the failure is captured (confetti / review store), not read as "none" | retry bounds, captured; T4 covers votes |
| 3D `MAX_FILE_BYTES = 256 MiB` (glue.rs) | a file over 256 MiB is REFUSED by size | **OPEN:** against "never refuse for size — chunk"; needs a streaming reader |
| chemistry `MAX_ANGLES` / `MAX_NEAR` consts | unused now (kept as pub consts) | remove when the build pass runs |
| display samples (`take(3..10)` in summaries: biology top markers, BCI csp / outputs, CAD parameter summary, 3D `object_names_sample`, image palette top 3) | one-line summaries beside the full data | display only; the full lists are in the graph / analysis |
| voice `take(60)`, context_aggregation `values().take(3)` | legacy summaries | review in the voice / aggregation pass |
| image EXIF `take(80)/(200)/(120)` | key / value / string length | **OPEN:** metadata strings cut; keep whole |
| shared/acoustics nfft `.min(4096)` | FFT size bound | an algorithm parameter (frames still cover every sample) |
| graph_index cache `OZONE_GRAPH_INDEX_MB` | memory budget (LRU) | not a coverage limit |
| `semantic_search top_k` / `Traverse max_results` | caller-supplied | callers should pass 0 / unbounded for training sweeps (note for the training harnesses) |

## 4. Left (captured; nothing built)
1. 3D streaming reader (no size refusal); image metadata whole; voice / aggregation summaries.
2. Cross-modal `Describes*` / `TranscribedFrom` between the text graph and the OTHER modality's graph made by the link pass for EVERY embedded modality (container-level `ReferencesModality` exists; the typed per-modality relation does not).
3. The 177 per-modality relationship gaps and the spec §8 code designs (MODALITY_RELATIONSHIP_GAPS_ALL_2026-12-01.md).
4. Training harnesses: confirm they read `judgment_samples.jsonl` rows from pipelines (new `kind`s: `text_vote`, the E10 `site` names) and pass unbounded `top_k`.
5. Build + tests: network metrics on a known graph (path / star / cycle / two components), geometry emission with > 2000 points, a > 400-keyframe video, near contacts on a > 5000-atom molecule, span-out reaching a node through ≥ 6 weak hops with budget left, a text vote writing a judgment sample row.
