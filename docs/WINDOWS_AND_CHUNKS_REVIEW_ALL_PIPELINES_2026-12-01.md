# Windows and chunks: per-site review across all pipelines, host loops and tools (E9, 2026-12-01)

**Operator (2026-12-01):** "windows / chunks appropriate for ALL pipelines, MCPs and tools that traverse context" … "the window in text is specific to text handling, how it windows / chunks, so again we review to see where appropriate in others and how."

**Rule applied:** the text pipeline's windowing (paragraph / sentence windows with carries) is TEXT-SPECIFIC and is NOT copied. Each call site is classified by WHAT it sends and HOW the answer depends on the items:

| Shape | Meaning | Right chunking | Design used |
|---|---|---|---|
| A. independent per-item | each item judged alone (classify, label) | plain consecutive batches; order kept; results concatenated | `shared/window_batch.rs` (new): batch = what fits the READING window after scaffold + output reserve |
| A′. positional per-item | as A, but results keyed by POSITION | as A + shift the later batch's positions | same + offset |
| B. relationship (pairs) | pairs between items | overlapping windows so neighbouring windows share items | ESTABLISHED: `semantic_relations::windows_for` (token-aware, ~half overlap; doctrine audit #10, 2026-11-04) |
| B′. all-pairs batches | every pair of fixed batches | complete pair coverage, quadratic calls | ESTABLISHED 2026-11-27 (geospatial, CAD) |
| C. grouping across items | clusters spanning all items | overlapping windows + JOIN groups sharing a member | windows_for + union-find (new at the sound site) |
| D. set vs set | a query set judged against many sets | batch the many; the query set is the shared scaffold | window_batch with the query as scaffold |
| T. text | prose / records | text's own windows + carries | text only (unchanged) |

**The reading window (one source):**
- `semantic_relations::reading_window_tokens` reads OZONE_READING_WINDOW first, then OZONE_CONTEXT_LENGTH.
- OZONE_READING_WINDOW is new: the host's `ModelConfig::to_pipeline_env` exports the SMALLEST known window among the base model and every fallback-chain entry.
- Before this, pipelines sized windows from the base model's window only, so a smaller fallback (e.g. BitNet) could receive a window that did not fit.
- `window_batch.rs` uses the same source; unknown → the host's labelled 8192 default (run_spans::default_model_window).

## 1. Modality pipelines: every `llm_zero_shot` site with a cut, and the verdict

| Site | Was | Shape | Edit (EDITED, not compiled) |
|---|---|---|---|
| BCI infer_brain_regions | take(20) | A | window_batch |
| BCI classify_motor_imagery_epochs | take(20) | A | window_batch |
| BCI estimate_cognitive_states_llm | take(20) | A′ (index) | window_batch + index shift |
| electromagnetic classify_signals_llm | take(20) | A | window_batch |
| electromagnetic classify_emitters_llm | take(15) | A | window_batch |
| hyperspectral identify_materials_from_signatures | take(20) | A | window_batch |
| IMU classify_motion_llm | take(20) | A′ (positional, no id) | window_batch; consecutive batches keep order (see §4 boundary note) |
| network classify_hosts_llm | take(25) | A | window_batch |
| proteomics infer_protein_functions | take(20) | A | window_batch |
| proteomics infer_ptm_effects | take(30) | A | window_batch (proteins passed whole as lookup) |
| sound identify_species_llm | take(15) | A | window_batch |
| sound classify_call_types_llm | take(20) | A | window_batch |
| thermal classify_hotspots_llm / classify_material_zones_llm / interpret_biological_signatures_llm | take(20/20/10) | A | window_batch |
| depth classify_clusters_llm, haptic classify_contact_events_llm, geospatial classify_region_types_llm | fixed batches of 20 (11-27) | A | batch size from the window (window_batch on the prompt items) |
| 3D infer_spatial_relationships_validated | first 20 objects | B | windows_for wrapper + `_window` inner; accepted / rejected merged; (from,to) dedup |
| control infer_semantic_relationships | first 25 nodes | B | windows_for wrapper + `_window` inner; dedup |
| biology infer_pathway_interactions_llm | first 20 pathways | B | windows_for wrapper + `_window` inner; dedup |
| sound infer_individual_identities | first 30 | C | windows_for + union-find join of groups sharing a vocalization |
| biology compute_pathway_enrichment_llm | 30 pathways × 20 genes × 30 query genes + a model-made 0–1 score turned into `enrichment_fdr = 1 − score` (FABRICATED) | D | every pathway in window batches, full query list as scaffold, full membership; YES / NO judgement; the fabricated FDR removed |
| radar / sonar / kinematics / CAD / 3D / depth / haptic / network / biology `infer_semantic_relationships_window` | (already) | B | already windows_for: unchanged |
| geospatial relationships, CAD feature relationships | all-pairs of 12 / 15 batches | B′ | **SUPERSEDED (pass 2, §6):** built non-recursively with a window-derived batch size (`window_batch::all_pairs_plan`; single-call `_one` functions) |
| text | (own design) | T | unchanged |

**Per-FIELD cuts** (`content.chars().take(80)` inside an item, e.g. node names) are prompt-size choices per item, not item drops. They are kept, and listed for the per-field review in §5.

## 2. Host loops (src/)
- **Stages 6 / 8:** AMT renders are sized by `amt::render_within_window` (window / 8 tokens); every trim is recorded and an unknown window cuts nothing. That is a recorded CUT, not chunking.
  - For the decision gate, chunking a judgement needs a merge rule. Proposed: the gate judges each AMT span; it passes only if every span passes (asymmetric, like the removal gates).
  - Design, open (§5).
- **Loops on run_spans::input_budget_tokens + context_budget::assemble:** 6 files. Same recorded-trim model.
- **response.rs:** whole step outputs, nothing cut ("no window known at this site"). The fallback walk's context-fit pre-order defers models that cannot hold it. OK.
- **graphs.rs, run_checkpoint.rs, voice_loop.rs, amt_loop.rs, grpc:** model calls carry small, bounded content (a modality span label, checkpoint metadata, a profile confirm, one AMT node). No window concern found.

## 3. MCP servers / tools that traverse context
- The tools under `tools/*-mcp` serve tool calls. They are not model readers.
- The model-facing reader of their output is the host step that receives it, so it falls under §2.
- An MCP-as-model (agent provider, e.g. claude-code) has its own window and terms (global-only doctrine). No pipeline-side sizing is applied.
- Open: a tool whose RESULT is fed whole into a model prompt is covered by the receiving site's budget. No tool-side change.

## 4. Known limits of the edits
- **IMU / BCI time-series batches:** consecutive windows at a batch boundary lose their neighbour's context. Proposed: carry the previous window's features as read-only context (like text's carries). Open.
- **sound grouping:** two groups of one animal that never share a window stay separate. Proposed: a representatives pass over the joined groups. Open.
- **biology enrichment:** a query gene list larger than the window leaves the batch at one pathway per call with an over-window scaffold (the prompt pipeline reports `context_truncated`). Proposed: also chunk the query list (yes if ANY chunk says yes). Open.
- A REAL enrichment statistic (hypergeometric) needs pathway gene membership on the graph nodes. Data gap.

## 5. Still open (next edits)
1. B′ sites (geospatial, CAD): non-recursive all-pairs with window-derived batch size.
2. Gate / stage chunked judgement (asymmetric merge) instead of recorded trims (§2).
3. Time-series carry for A′ (IMU / BCI).
4. Sound representatives pass.
5. Biology query-list chunking + native hypergeometric once gene membership is graphed.
6. Per-field `chars().take(N)` review.

## 6. Open items: second pass (2026-12-01, EDITED, not compiled)
| # | Item | Edit |
|---|---|---|
| 5.1 | B′ geospatial / CAD | `window_batch::all_pairs_plan` (k = half of one call's fit; every pair covered; test) + NON-recursive `_one` single-call functions |
| 5.3 | time-series carry | IMU classify_motion + BCI cognitive states: in-order window batches, non-recursive; each later batch carries the PRECEDING window as read-only context. IMU answers are now KEYED by window index (positional replies misaligned every later window when a reply was short) |
| 5.4 | sound representatives | `join_groups_by_representatives`: MEASURED group summaries (mean peak freq / duration / bearing, first start, call types) in overlapping windows; pairs named as the same individual are joined (union-find) |
| 5.5 | biology query chunking | query gene list > half the window → chunks; YES if any chunk yes, NO only if every chunk no, else absent; a single chunk is never recursed on |
| 5.6 | per-field cuts (23) | **Prompt evidence → full:** control content, geospatial content, 3D names (+ size estimates). **Stored names / descriptions → full:** biology pathway name, network anomaly descriptions + zone name, kinematics joint names ×3 + the JointLimits query name, CAD description, proteomics names / complex function / reaction description. **Kept (diagnostics, full reply captured elsewhere):** audio stderr, geospatial WKT in an error, text "invalid JSON" preview. **Kept (display label; content stored full beside it):** text NodeCore label. **Text-specific (text pipeline's own review):** text analyze_sentiment reads the first 2000 chars |
| — | geospatial place references from text | was the first 2000 chars + model-guessed coordinates → whole text in window spans of whole lines; no coordinates asked (geocoder = a missing TOOL). The function has NO caller (unwired; recorded) |

**Doctrine fixes found on the way (no fabricated values / no silent defaults / measurement in the engine):**
- BCI cognitive estimates: a missing field defaulted to 0.5 / 0.5 / 0.2. Now absent.
- 3D scene function, CAD assembly function, control system description, depth scene type and kinematics robot type: a failed call became an invented label ("Generic", "General_Purpose", "Control system", "Unknown", "Custom") written into the graph and keywords. Now `Option`: the content says "unclassified (the model call failed; no label)" and no keyword is added.
- Hyperspectral absorption features were "identified" by a model from 20 sampled points, with depth / width / symmetry defaulted. Now MEASURED natively on the full spectrum (`measure_absorption_features`: convex-hull continuum removal, depth, FWHM, symmetry; test). The model only attributes compound + bond.
- Hyperspectral material name: a failed call or an empty library said "Unknown". Now says why.
- Geospatial geocode: the model-made "importance" (0.5 default; 1.0 hard-coded on reverse geocoding) is now `Option`, absent. LLM geocoding itself = model-recalled coordinates: a missing geocoder TOOL (register).

**Still open after this pass:**
- (5.2) host gate / stage chunked judgement;
- text analyze_sentiment (text-specific);
- the geocoder tool;
- wiring extract_place_references;
- the enrichment statistic data gap.

## 7. Host: the consciousness gate in spans (5.2): EDITED
- `stages.rs` stage 5 gate: an AMT larger than window / 8 is split at whole tree lines into spans. Each span carries the root intent line plus "AMT part i of k".
- Every span is judged with the same plan context, each through the existing await / backoff loop (T4-style: never fails open).
- **Merge (asymmetric):** any Decline wins (with its reasoning); else any non-Proceed (modifications / clarification / pause); else Proceed.
- One span (it fits) or an unknown window → the previous single render, unchanged. Event `gate_amt_spans` recorded.

## 8. Other host trim sites (render_within_window / render_within_budget, 23 sites): per-site verdict
| Site(s) | What the call does with it | Verdict / design |
|---|---|---|
| simulation_tree, simulation_entities, simulation_methodologies, related_names (stage 4 simulation) | one feasibility simulation over the plan | SPANS like the gate: simulate per AMT span; merge = union of step predictions; feasibility = the lowest span's |
| gate_methodologies, gate_request (stage 5) | context of the gate | the REQUEST is never cut (the gate cannot judge a partial request): give it priority, reducing the AMT span size; methodologies: rules are judged per rule by the rule gate already, so the gate sees names + rule counts when over budget |
| rule_gate_branches, blueprint_branches, methodology_rules | per-branch drafting / rule checks | per-branch calls already; over-budget branch lists → batches of branches (window_batch shape A) |
| jurisdiction_summary, file_relationships | context blocks | summaries of records already graphed; over budget → the graph is the source (span out by query), trimmed view acceptable as CONTEXT (not judged). Keep with the recorded trim |
| previous_step_outputs, tool_results, original_request (step execution) | step prompt context | previous outputs: newest first, older outputs reachable through the graph (span-out); original request: NEVER cut (priority 0) |
| compliance_output | compliance judgement of one step's output | SPANS: judge each span; any non-compliant span → non-compliant |
| pool_neighborhood_a/b, cross_modal_summary, intent_chunk, detail_chunk | AMT construction | chunks of already-chunked text; trims only when one chunk exceeds window / 4: re-chunk that chunk (text-shaped) |

Next edits in this order: compliance spans → simulation spans → original request / gate request priority → branch batches → re-chunk oversize AMT chunks.

## 9. §8 edits, first batch (2026-12-01, EDITED)
- `amt::split_into_line_spans`: the shared span helper (whole lines; optional root line heading each span; "part i of k").
- **compliance_output:** every output span judged against the rules. Any non-compliant span → non-compliant; else any unjudged → unjudged; else compliant.
- **simulation_tree:** one simulation per AMT span. `merge_simulation_spans`:
  - predictions concatenated;
  - drifted `step_N` objects unioned field by field (never renamed away from the parser);
  - clarifications unioned;
  - feasibility = the LOWEST stated.
  - Also: an omitted feasibility is now "unstated" (was an invented "medium").
- **original_request, gate_request:** NEVER cut. Over-share → `request_over_window_share` event recorded.
- **rule_gate_branches:** one rule-gate run per branch span; left out / removed only when EVERY span says so (intersection = the gate's own asymmetric rule, across spans).
- **Kept as recorded-trim CONTEXT (not judged), per §8:**
  - jurisdiction_summary, file_relationships (graph is the source);
  - simulation entities / methodologies / related names, gate_methodologies (context beside the spanned tree).
- **Next:**
  - blueprint_branches (plan per branch span, steps concatenated in branch order);
  - previous_step_outputs / tool_results (newest whole, older by graph reference);
  - oversize AMT chunk re-chunking.

## 10. §8 edits, second batch (2026-12-01, EDITED)
- **previous_step_outputs:** the old trim cut the NEWEST outputs (joined oldest-first, trimmed from the end).
  - Now newest first, each output whole while it fits window / 4 (the newest is always whole).
  - Older outputs that do not fit are NAMED as this task's stored step result. Event `previous_outputs_referenced`.
- **blueprint_branches:** drafted per branch span; `merge_blueprint_spans` concatenates steps in branch order, step_index shifted, missing capabilities unioned.
- **intent_chunk / detail_chunk:** `amt::rechunk_to_window` splits an oversize processed chunk at whole lines into sub-chunks that keep the chunk index (provenance).
- **tool_results:** KEPT as recorded-trim context. Tool output is untrusted context for one step; running the step once per tool span would change the step's meaning. If the operator wants it, the next design is tool output → graph and span-out by query.
- **pool_neighborhood_a/b, cross_modal_summary, methodology_summaries, methodology_rules, compliance_methodology_rules:** CONTEXT, kept as recorded trims. Rules are judged one by one by the rule gate, which is now spanned.
