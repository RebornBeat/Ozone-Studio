# Context flow review: span-out, fan-out and ContextAggregation (21), 2026-11-26

> **Operator:** "why are we removing? isn't that to assist per scope for project / workspace? … before removing, do a thorough review of all … span out, fan out and then context aggregation: what is superseded and not or half, and what's the plan."

**Status:** a REVIEW. Nothing is removed. **Operator, during this review:** "we train it alongside it — with span out and fan out and graph search we have graph-based search and hits and training on it". So 21's keyword path STAYS. The three context edits of this turn were REVERTED to the committed state (§6).

**Why the parallel path matters (verified):**
- Every store search is recorded by `src/zsei/search.rs:388` → `keyword_program::record_search` → `keyword_hits.jsonl` (terms, strategy, every id returned). That is the dataset `traversal_ml` (17) trains on: `keyword_program.rs` dataset builder, time-ordered, last 20 % of groups held out.
- 21's ForStep search (strategy `token`, terms = branch priority terms + the raw prompt and step words) and span-out's keyword rediscovery (`adapters.rs::search_ranked`, also `token`, terms = sanitized step terms + description content words) produce DIFFERENT rows.
- Both are training signal. "Duplicate" fan-out paths are not redundant when their hits feed the ML.

## 1. The pieces and who calls them (read from code, 2026-11-26)

| piece | where | what it does | callers (live) |
|---|---|---|---|
| **Span-out** (the one context fan-out algorithm) | `src/orchestrator/span_out.rs` (`span_out`, `span_out_scoped`, `span_out_for_step`) | Seeds with a score. Best-first along captured relationships: relation-class weight; structural children 0.85, parent 0.6. Infrastructure (Root / User / Workspace / Project …) is never rendered or expanded through. Items whole or not at all. Stops at the token budget / empty frontier / score floor. Fetch cap = runaway guard, reported. **SCOPE** (`SpanScope`, 2026-11-08): containers under a DIFFERENT project / workspace are neither rendered nor expanded; global knowledge passes; run-owned seeds are trusted | step start (`stages.rs` → `span_out_for_step`), AMT re-expansion (`amt_loop.rs`, window/8), I-Loop (`i_loop.rs`, budget/3), `POST /context/span_out` (E2E, UI context viewer) |
| **Fan-out** (per-modality reading order) | `src/orchestrator/graph_fanout.rs` | Classifies every modality edge type (Structure / Order / Flow / Spatial / Similarity / CrossModal / Provenance); entries (explicit or roots); digests a graph file entries → flow/order chain → structure / spatial / similarity / cross-modal lines | INSIDE span-out (`relation_weight`, `read_graph_digest` → `FanoutInfo`), `graph_on_link::read_digest`, `graph_index` |
| **ContextAggregation (21)** | `assets/pipelines/general/context_aggregation/main.rs` | Actions: ForStep, ForTask, ForQuery, ForProject, Custom, ForBlueprint, ReconstructAtLimit | **ForStep only**, every step: `stages.rs:3800` `metered_execute(state, 21, …)` (runtime: 21 calls 11-15 → 11-23). No caller found for the other six actions |
| Session reconstruction | `stages.rs::reconstruct_session_context` | This walk's validated sentences, scoped to the step's AMT branch (falls back to the whole walk) | step start, budget = window/8 |
| Prior design | `stages.rs::load_prior_design_context` | The matched prior blueprint's step text | step start |
| Step compaction | `stages.rs` (after 21 returns) | Model summarisation only when the assembled context exceeds the input budget (window − window/4), budgeted render if that call fails | step execution |
| Coordination mirror | `src/context_mirror.rs` | Writes CoordinationEvent containers with scope global / workspace / project (`scope:global`, `ws:N`, `proj:W-P` markers) | agents (shared context) |

## 2. ContextAggregation (21): what is superseded, what is not, and what is half

| part of 21 | verdict | evidence |
|---|---|---|
| **ForStep: layer assembly** (session → prior design → span-out text → keyword containers), budget accounting, overflow reported to the caller's compaction | **NOT superseded: live, the step's context OBJECT is built here** | `stages.rs:3772–3806` sends `span_out_context`, `session_context`, `prior_design_context` and reads `context.context_text` back |
| **ForStep: coordination layer** (scoped SharedContext: global + this workspace + this project, newest first) | **NOT superseded: the per-scope part.** Span-out has no CoordinationEvent seeds; nothing else injects agent coordination into a step | `build_coordination_layer` searches `scope:global`, `ws:<id>`, `proj:<ws>-<p>` (the context_mirror scope spine) |
| **ForStep: consciousness layer** (opt-in when the request has consciousness on; kept separate from context_text) | **NOT superseded; CONSCIOUSNESS (review last, untouched).** Findings for that review: it reads `emotional_state.json` and `experiences.json` directly; `valence 0.0` / `"neutral"` defaults when absent (invented); `take(3)` experiences (a cap, and the first three, not the relevant three); check against EDIT #513 ("nothing non-meta may call consciousness") | `call_consciousness_query`, `build_consciousness_context` |
| **ForStep: its own keyword search + depth-2 traversal + container rendering** | **KEPT (operator): a training-signal path running alongside span-out.** It was first assessed as HALF superseded: Span-out does keyword rediscovery itself (step terms, hygiene rules, ranked, SCOPED) and follows relationships with no depth limit. 21's pass searched the raw whitespace words of prompt + step HOST-WIDE (SearchContainersByKeywords has no project filter: 21's own comment says so), traversed every hit at a fixed depth 2, was not de-duplicated against what span-out packed, and cut the last container mid-text and dropped the rest (`build_context_from_containers`). BUT `stages.rs` documents (2026-11-02) that "the pipeline's keyword path still runs beside it": running both was a recorded choice, never retired by the operator | `span_out.rs:542–560` (KEYWORD HYGIENE 2026-11-08 replaced "raw whitespace tokens searched host-wide"); live walk 1155 cited fixture graphs from other projects (the reason scope was added) |
| **ForProject** (the per-PROJECT entry point) | **NOT superseded: underbuilt.** Today it returns only the project container, which span-out classifies as infrastructure (not content). Its comment waits for GetFileReferences / GetExternalReferences, which the host has now implemented (2026-11-26). This is the "assist per scope for project / workspace" role the operator named | `main.rs` ForProject arm |
| **ForQuery** (query + optional container ids + project_id) | **NOT superseded as an entry point.** Its fan-out is the old one (keyword + resolve + cut); the job maps onto span-out (keywords as seeds, project scope) | no caller today |
| **ForTask, Custom, ForBlueprint** | **NOT superseded as entry points; superseded internally** (same old render-and-cut). Each is "span out from these seeds": the task's containers, given ids, the blueprint + step | no caller today |
| **ReconstructAtLimit** | **NOT superseded:** whole texts, no mid-sentence cut | no caller today |
| Old fixed counts (4 seeds × depth 2 × 10 results × 8 containers) | **SUPERSEDED** by span-out's token budget (already removed earlier; depth 2 remains only in `traverse_from_seeds`) | `span_out.rs` header |

**Answer to "is ContextAggregation superseded?":** No, not as a pipeline. It is the step-context ASSEMBLER and the home of the per-SCOPE layers (coordination today; project / workspace through ForProject). What span-out superseded is only its own internal fan-out (keyword → fixed-depth traversal → cut rendering). That piece should be replaced BY span-out inside 21, not deleted, so every 21 action fans out the one way, scoped.

## 3. Budget picture (each step; W = the reading model's window)
- Session: W/8.
- Span-out: W/4.
- 21's share: W/4 for session + prior design + span-out + keyword containers TOGETHER. So session + span-out alone can exceed it; 21 then reports `truncated` and the stage's compaction runs.
- The coordination layer gets its own W/4 (×4 chars) on top.
- Input budget = W − W/4.

**Open questions (EDITs, not doctrine changes):**
- One allocation for all layers.
- Report what the coordination layer leaves out at its budget (today it stops silently, newest first).
- Session reconstruction DROPS units past W/8 (`session_context_trimmed` is logged). Under "never refuse for size — chunk" these should span out or chunk, not drop.

## 4. Scope (project / workspace): where it is and is not applied
- **Applied:** span-out (`SpanScope` from `state.request.project_id` / `workspace_id`; ancestry or typed `Context.scope`); the coordination layer (scope markers); `/context/span_out` (optional project_id / workspace_id).
- **Not applied:** 21's ForStep keyword pass (host-wide), and ForQuery's keyword search.
- **Id mismatch to resolve:** the UI's selected project is the ZSEI Project CONTAINER id (`projectSelection.ts`: `child_ids` of the workspace container). workspace_tab / file_link key projects by a FLAT id (with `zsei_container_id` stored beside). `ProjectWorkspaceViewer` passes the container id to pipeline 6 `GetProjectFiles` and pipeline 30 `Unlink`: VERIFY which id those receive (a likely live mismatch). My workspace_tab edit (§6.4) looks projects up by the flat id, so a UI call with a container id would not find the project.

## 5. Proposed plan (for the operator; nothing applied)
1. **Keep 21.** Its fan-out becomes span-out: one shared call to the host `/context/span_out` (seeds, keywords, project / workspace scope, budget), replacing `search → traverse_from_seeds → build_context_from_containers` in every action:
   - ForProject = span out from the project's linked references (GetExternalReferences), project scope. Workspace = the same over the workspace's projects.
   - ForQuery = query keywords as seeds, plus the given ids, scoped.
   - ForTask / Custom / ForBlueprint = their ids as seeds.
   - ReconstructAtLimit unchanged.
2. **ForStep (operator decided: KEEP the keyword path alongside span-out; it is training signal).** Its CONTEXT side can still be improved without losing a single search row:
   - search exactly as today (same terms, same strategy, so the hit rows are unchanged);
   - de-duplicate against span-out's packed ids;
   - apply the project / workspace scope to what is RENDERED (the search itself stays as is, so the training rows keep their full return sets; scope decides only what enters the window);
   - render whole-or-nothing (no mid-text cut).
   - The depth-2 traversal: a decision whether it becomes span-out from the keyword hits (relationship-weighted, scoped) or stays. Its Traverse calls are recorded too, so check what the dataset builder reads from them first.
   - Each item is an EDIT, NOT applied.
3. **workspace_tab GetProjectContext:** call 21 ForProject (the per-scope logic lives in ONE place, 21), with the budget stated by the caller. Resolve the flat-vs-container project id first.
4. **Budgets (§3):** one allocation; a report of what the coordination layer omits; session reconstruction spans out / chunks instead of dropping.
5. **Consciousness layer findings (§2):** to the consciousness review (last).

## 6. Edits made earlier in this turn: STATE
**REVERTED (2026-11-26, after the operator's ruling):** 6.1, 6.2 and 6.3 below. The working tree equals the committed `d1eb0db` for `context_aggregation/main.rs`, `span_out.rs` and `stages.rs`. They are listed so the proposals are not lost.
- 6.2 (prompt content words added to span-out's keyword seeds) remains a PROPOSAL. It would add new search rows: additive training signal, the operator's call.

**Still in the tree, pending:** 6.4 (workspace_tab).
1. **`context_aggregation` ForStep:** removed its own keyword search + traversal + container rendering. It now assembles session + prior design + span-out (coordination and consciousness unchanged). = option 2(b). Revert = restore that block (`git show d1eb0db:assets/pipelines/general/context_aggregation/main.rs`).
2. **`span_out.rs::span_out_for_step`:** added the cleaned prompt's content words to keyword rediscovery, after the step's own terms (to carry 21's prompt-word coverage). Useful under either 2(a) or 2(b); a choice.
3. **`stages.rs`:** the step-context provenance label `keyword-scan` → `layers:session/prior-design/consciousness/coordination` (follows 6.1).
4. **`workspace_tab` GetProjectContext:** now spans out through `/context/span_out` from the project's references (it was a fake: file names under an unused 4096 "budget"). Plan step 3 would route it through 21 ForProject instead, and the id question (§4) applies.

**Not context, also uncommitted this turn (fake-success audit):**
- Voice StartListening / StopListening / StopSpeaking are honest refusals.
- Voice ArchiveInteraction is real.
- The 50-row default caps on GetTranscripts / GetArchived are removed.
- The UI no longer calls the two listening no-ops.


## 7. Progress (2026-11-26, later; EDITED)
- **ForProject:** span-out from the project's references (done earlier).
- **ForTask / ForQuery / Custom / ForBlueprint:** now through the host span-out (shared `span_out_ctx`), whole items, no mid-text cut. ForQuery's words are keyword seeds, searched host-side, so they are still recorded as hits.
- **ForStep:** UNCHANGED; its keyword path is kept per the operator's ruling.
- **Coordination layer:** now states how many older events the budget left out.
- **Session reconstruction "drop" (recorded, not changed):** the units past W/8 belong to the prompt's chunk graphs, which `span_out_for_step` seeds at 0.9, so they remain reachable through span-out rather than lost.
- **Pending decision:** host-native step-context assembly (ALL_REMAINING_WORK §0).
