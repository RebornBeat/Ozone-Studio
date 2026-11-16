# Graph reach vs keyword search — findings, where it applies, the hybrid, and the ML question (2026-11-16)

Operator asks: "evidence it is more accurate and faster … can we do a full transition and have keyword search work ON TOP of the graph reach, not graph instead of keywords … identify all the places it can benefit … hits and ML training … can an ML be made on this hybrid and beat 0.16 ms by 6x". All numbers below were read from the real local store by the meta loop (`graph_coverage_report.json`, `retrieval_reach_report.json`, written each pass) and are reproducible; what is NOT shown is marked.

## 1. What was measured (local DR host, 2026-11-16)
| Measure | Value | Source |
|---|---|---|
| Methodologies with at least one relationship edge | **2 of 79** (one real pair: 40146 "Local First Then Sync to the EU" ↔ 40173 "Changing Live Data") | graph_coverage_report |
| Other types with edges | JurisdictionRuleSet 131 of 132 (graph-native already), Blueprint 1 of 17, Category 0 of 39, Pipeline 0 of 55 | same |
| Keyword search from a methodology's OWN keywords finds its edge neighbour | **0 of 2** (it returns only itself) | retrieval_reach_report.per_methodology (verified by hand with `GetMethodologiesByKeywords`) |
| Time: keyword search (store call) | ≈ **10,800 µs** (10–26 ms across runs) | retrieval_reach_report |
| Time: read a methodology's edges from its stored container | ≈ **93 µs** (91–291 µs across runs) | same |
| Time: read edges from an in-memory index | ≈ **0.3 µs** (295 ns) | same (microbenchmark inside the pass) |
| Keyword hit funnel, Methodology (sum over containers) | returned **1,829** → kept 202 (11%) → packed 120 → applied **6** | graph_coverage_report.keyword_hit_funnel |
Correction recorded: a first version of this measurement showed 122 edges because auto-synthesized duplicates share a name (six "Version Control and History"); those 120 spurious edges were removed (ledger `method_graph_repair_ledger.jsonl`) and same-name targets are never references now.

## 2. What the numbers support, and what they do not
* **Faster: shown.** An edge read is ~100× faster than a keyword search; an indexed edge lookup is ~35,000× faster than keyword search and ~300× faster than the container read. Beating "0.16 ms by 6×" needs no ML: the ~0.16 ms was dominated by reading and parsing the stored container; a cached adjacency index (kept fresh by the same pass that writes edges) is ~0.0003 ms in this measurement (in-process lookup only; the cost of keeping the index current is not included).
* **Reaches what keywords miss: shown on 2 of 2 real edges.** A hand-written methodology's own keywords do not retrieve the methodology it cites; the edge does.
* **Keyword search is a flood: shown.** 1,829 methodology hits returned, 202 kept by the relevance filter, 6 applied. Precision of the keyword path as a standalone retriever is low; the relevance filter (strength-N votes) is what makes it usable, and each flooded candidate costs votes.
* **More accurate: NOT shown.** There is one real pair, so no accuracy claim can stand on it. Accuracy needs labelled outcomes (below) and many more edges.

## 3. The hybrid: keyword search ON TOP of graph reach
Today: keywords seed Stage 3 and the graph is an afterthought (span-out widens context from seeds). Target order for any retrieval of related knowledge:
1. **Graph first when a seed exists.** If the request already touches a container (an AMT branch, a prior blueprint, a methodology reached last step, a file's graph), expand from it through relationship edges (indexed lookup, weighted by relation class as `span_out` already does, no confidence scores).
2. **Keyword search on top.** Keywords find the entry containers when no seed exists, and add candidates the edges do not name; their results are the ADDITION, ranked below edge-reached items unless hits say otherwise.
3. **One relevance filter for the union** (unchanged: strength-N yes/no; an add needs no unanimity, a drop does), so the graph widens candidates and never decides relevance.
4. **Provenance on every candidate** (`seed:keyword`, `edge:References hops 1`, …) — already printed in the span-out context ("reached: … hops N"), so a walk's thinking log shows which path found what.
Keywords are not removed: they remain the bootstrap (before the AMT and before much is captured), the fallback when no edge exists, and the entry for new containers until they are linked.

## 4. Every place that can benefit (verified in the code)
| Place | Today | Gain from graph-first |
|---|---|---|
| Stage 3 methodology gather (`amt.rs` ~3518, `search_by_keywords(.., "Methodology")`) | keywords only, then relevance votes | edges from already-gathered methodologies add their cited neighbours without a keyword hit; fewer flooded candidates need votes |
| Blueprint reuse (`amt.rs` ~3606, `stages.rs` ~688 `search_by_keywords(.., "Blueprint")`) | keywords | blueprints linked to the methodologies/AMT branches they came from are reachable from those |
| Modality methodologies (`amt.rs` ~3659) and domain → methodology (`amt.rs` ~4134) | keyword per modality/domain | category/domain nodes with edges to their methodologies |
| Tool / MCP / provider retrieval ("12 of 14 registered shown", `stages.rs` ~2438 `search_ranked`) | ranked keywords | rule → required provider edges (the per-rule `requires` already declared) as real edges; capability ↔ tool relations |
| Span-out (`span_out.rs`) | already follows edges, but methodologies had none | now reaches cited methodologies (ReferencedBy weighted like References) |
| Jurisdiction (`load_jurisdiction_rules`, rule sets) | graph-native (131 of 132 linked, EU/global baselines via RelatedTo) | add legal text graphs behind each rule set (J1), requirements ↔ jurisdiction edges |
| Legal review queue | rule files + log | captured text graph ↔ rule set edge (built: `graph_container_id`), source URLs as edges |
| Methodology duplicates / refinement | name matching, separate tool | `SimilarTo` edges between same-name auto-synthesized copies; refinement candidates follow edges |
| Marketplace offer review (`offer_review.rs`) | name+hash, then one vote | offers linked to the local items they would duplicate or refine |
| Keyword settlement / hit ledger | per container | hits on edge-reached items count as graph hits, so a neighbour that keeps being applied earns its own keywords |
| AMT neighbourhood merge, I-loop signals, assistant digest | keyword / recency | cluster by edges (a finding about X reaches the methodology and pipeline that cite X) |
| Call graphs | static asset | the same graph containers; live overlays already ride them |
| Categories (0 of 39 linked) | created per request topic | the natural hubs: methodologies sharing a topic link to its category; request topics reach them in one hop |

## 5. Hits and ML on the hybrid
* **Data that exists:** per container `keyword_meta[kw].hits {returned, kept, packed, applied, dropped, human}` (the funnel above) plus `keyword_hits.jsonl` (2,990 rows: created / search / gathered / kept / packed / applied). That is labelled outcome data for "was this candidate kept / packed / applied".
* **Can an ML be made on the hybrid? Yes, as a RANKER, not as a faster lookup.** Features per (request, candidate): path (seed keyword, edge type, hops), keyword score from the existing token ranker, hotness, past kept/packed/applied rates of the candidate and of its edge, relation-class weight. Label: kept (and applied) by the relevance filter / plan. Per the keyword/ML doctrine it is a pipeline (not core code), trained continuously and warm-started, never gating a drop on its own (a drop still needs unanimity).
* **Speed:** the ranker does not make retrieval faster than the index (it adds a scoring pass); its job is fewer, better candidates, hence fewer relevance votes and model calls. The 0.16 ms question is answered by the index (≈0.0003 ms measured), not by ML.
* **Not yet viable:** with 6 applied methodology hits and 2 edges the training set is too small. First grow edges (references, categories, tool requirements) and let the funnel fill; evaluate offline on held-out walks before any use.

## 6. Transition plan and the measurement that will show "more accurate"
1. Graph the bodies and relations: categories as hubs; rule `requires` → tool edges; same-name duplicates `SimilarTo`; backfill references from drafts (explicit full-name references only; same-name excluded). *(references: built; others: not built.)*
2. Add an in-memory adjacency index refreshed by the meta pass (the measured 0.3 µs path). *(not built; measured only.)*
3. Stage 3 gather: seeds → edge expansion → keyword top-up → one relevance filter, with provenance on each candidate. *(not built.)*
4. A/B on the same walks: share of candidates kept/applied by the relevance filter, number of relevance votes per walk, wall time of the gather stage, for keyword-only vs hybrid; report in `retrieval_reach_report.json`. "More accurate" is claimed only when kept/applied rate per candidate rises and nothing applied before is lost.
5. Then train the ranker (§5) offline, shadow it for a while, and let it order candidates.
