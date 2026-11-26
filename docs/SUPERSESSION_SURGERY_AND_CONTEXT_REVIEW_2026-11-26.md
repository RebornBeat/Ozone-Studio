# Full review: every removal today, the live surgery, context flow, tests (2026-11-26)

> **Operator:**
> - "why was zsei write and text analysis removed completely?"
> - "review status all superseded, capture full status of all, also review all tests and the live surgery: what was it doing with context flow, span out and graph search and fan out; why was the context aggregation pipeline redundant? Do a full review and capture first … update test and live surgery based on all findings."

Everything here is read from git, the evidence ledgers and the code. Nothing was built or tested.

## 1. Why ZSEIWrite (4) and TextAnalysis (20) were removed, and what that missed

**The instruction:** the operator's message: "28/30-32 55 33 25 1 and 20 16 11 and 13 and 3 4 all have been superseded but just ensure nothing is lost".

**What I checked before removing:** static callers (none in host, UI, tools or pipelines) and 11 days of runtime spans (0 calls).
- **ZSEIWrite:**
  - It wrote container files DIRECTLY, beside the host store: no audit row (`zsei_writes.jsonl`), no ripple, no keyword gate, no cache eviction.
  - It wrote global state to `zsei_data/global/<id>.json`, a layout the host does not read (the host uses `global.mmap`; `zsei_data/global/` is empty).
  - It was a second, partly wrong writer.
- **TextAnalysis:** the text engine (100) covers analysis.

**What I ported first:**
- ZSEIWrite → MoveContainer (cycle checks, three-container cache eviction); the rest maps to Create / UpdateContainer and `/history/restore`.
- TextAnalysis → Readability + NormalizeWhitespace into the text engine.

**What I MISSED (the gap in my review):** I did not read the surgery ledgers (`docs/evidence/full-review/`) before removing. Surgery prep (2026-11-14) had put real work into both crates:

| edit | in | what it was | state now |
|---|---|---|---|
| **#504** (P1, FP-3) | zsei_write | `atomic_write`: temp + **fsync** + rename + **directory fsync**; a snapshot returns an id only when its files exist | **PORTED NOW** to the host store's writer (`src/zsei/storage.rs::apply_local_op`): the host wrote temp + rename with NO fsync, so a power loss could leave a renamed-but-empty file. The snapshot rule's equivalent is the integrity monitor's blake3 snapshot + `/history`. Test row T-S2 retargeted (§5) |
| **#503** (P2, FP-2) | text_analysis + context_aggregation | fabricated `similarity_score 0.8` / `coverage_score 0.9` made `Option`, None | text_analysis half is moot (the crate is gone); the context_aggregation half is in place |
| **#537** | text_analysis + context_aggregation | build-gate compile fixes | moot for text_analysis |
| **#505** (P2, not made) | sync, context_viewer, methodology_fetch, zsei_query, zsei_write, traversal_ml | "host passes the data root in the envelope; no relative ./ defaults" | five of the six crates are removed. **#505 now applies to traversal_ml only** (+ every remaining crate that defaults to `./`) |

**Not ported, by reason:**
- TextAnalysis `detect_language`: a five-language word list defaulting to English (an invented default; LID = the Lexicon path).
- `detect_methodology_hints` / `detect_topics`: fixed word lists mapped to hard-coded ids 1–8 and ten invented topics. These are static rules standing in for a judgement; the host methodology search and the text engine's ExtractTopics do this. Recorded as call-site candidates.
- Overlap chunking (the text engine deliberately has none).
- Its keyword stoplist (doctrine).
- `update_text_index` wrote `indices/text_index.json`, which nothing reads.

**"Completely":** the crates are deleted from the tree, not from history. `git show d1eb0db:assets/pipelines/general/zsei_write/main.rs` (and `…/text_analysis/main.rs`) restores either one exactly.

## 2. Status of EVERY removal today

| removed | approval | static callers / 11-day runtime | ported to | not ported (why) | surgery / test refs found | recover from |
|---|---|---|---|---|---|---|
| 51 modality blocks (18 crates) | NOT approved (my call) | — | reverted; salvaged per block (SALVAGE_LEDGER) | — | — | — (back in the tree) |
| 15 PipelineCreation | operator | 0 / 0 | tool_creation, methodology_create, /pipelines/register … (review §3) | templates (none existed) | none | `6f0f1a9^` |
| 19 PackageContext | operator | 0 / 0 | package_link; security-mcp design | canned body | none | `6a723f9^` |
| 22 GraphVisualization | operator | 0 / 0 | native engines + UI graph views | canned | GRAPH_TEST_PLAN T-I1 cites "CodeAnalysis" only as an edge provenance label (historical) | `6a723f9^` |
| 23 TaskRecommendation | operator | 1 host call, failing ("Suggest") / 1 call, 0 success | dynamic tabs, proposals, task steps | canned; "similar past tasks" = gap | none | `6a723f9^` |
| 37 LogViewer | operator | 0 / 0 | callgraph routes; security-mcp | canned | none | `6a723f9^` |
| 1 Auth | operator | 0 / 0 | host auth + NEW `/auth/logout` + UI bridge | its own in-process session map | none | `d1eb0db` |
| 2 ThemeLoader | my decision | 0 / 0 | UI themes, `/pipeline/ui-component`, `/pipeline/registry` | code_editor theme (UI gap) | none | `d1eb0db` |
| 3 ZSEIQuery | operator | 0 / 0 | host query (+ GetFileReferences / GetExternalReferences / GetWorkspaceContext implemented) | canned GetContextForTask | **#505** | `d1eb0db` |
| 4 ZSEIWrite | operator | 0 / 0 | host query + MoveContainer; **#504 fsync now in the host writer** | its second writer | **#504, #505, T-S2** | `d1eb0db` |
| 11 MethodologyFetch | operator | 0 / 0 | host query + GetMethodologiesByTopics + ListContainersByType | read a non-existent index | **#505** | `d1eb0db` |
| 13 BlueprintSearch | operator | 0 / 0 | host query + ListContainersByType | legacy index | none | `d1eb0db` |
| 16 ZeroShotSimulation | operator | 0 / 0 (the host stage-4 call site is named `zero_shot_simulation`, but it is not the pipeline) | host stage 4, validators, capability gaps | canned PreviewOutput | **MASTER_TEST_GUIDE T-ROUTE-5** (retarget, §5); egress arm removed | `d1eb0db` |
| 18 CodeAnalysis | my decision | 0 / 0 | code engine + ParseBuildLog | unsandboxed `sh -c` build | none | `d1eb0db` |
| 20 TextAnalysis | operator | 0 / 0 | text engine + Readability + Normalize | §1 | **#503, #537** | `d1eb0db` |
| 24 Reordering | my decision | 0 / 0 | stored hints; SemanticSearch gap | — | none | `d1eb0db` (rebuild `6f0f1a9`) |
| 25 BrowserNavigation | operator | 0 / 0 | browser-mcp | Xvfb + VNC (gap) | egress arm removed; jurisdiction test updated | `d1eb0db` |
| 26 IntegrityCheck | my decision | 0 / 0 | VerifyIntegrity, integrity monitor, history | wrong layout | none | `d1eb0db` |
| 27 Consensus | my decision | 0 / 0 | marketplace notify-and-gate | — | MASTER_TEST_GUIDE AG8 names "decision_review+consensus" for multi-pass (consensus there = the strength-N concept, not pipeline 27) | `d1eb0db` |
| 28 ExternalReference | operator | 0 / 0 | 30–32, file beacon, GetExternalReferences | side registry | none | `d1eb0db` |
| 29 PackageRelationship | my decision | 0 / 0 | moved INTO package_link | — | none | `d1eb0db` |
| 33 Sync | operator | 0 / 0 | host libp2p network | bootstrap-peer list (gap) | **#505** | `d1eb0db` |
| 34 DeviceRegister | my decision | 0 / 0 | host key profile, `/devices/keys/profile`, `/devices/current` | — | none | `d1eb0db` |
| 38 DeviceStatus | my decision | 0 / 0 | `/health`, monitor, security-mcp | canned | none | `d1eb0db` |
| 55 ContextViewer | operator | 0 / 0 | AMT views, cross-modal pairs, graph index | side indices | **#505** | `d1eb0db` |
| rows 35 / 36 | my decision | no crate | — | — | none | — |
| 21's keyword path (ForStep) | NOT approved (my call) | live | — | — | — | **REVERTED**: it is training signal |

**No training signal was lost from the removed crates:** none had a runtime call in the 11 recorded days, so none wrote `keyword_hits.jsonl` rows.

## 3. The live surgery and the context flow: what it did and found (from the records)
- **11-02** (`SPAN_OUT_AND_RESUME_2026-11-02.md`):
  - Span-out was built as THE context fan-out (best-first along captured relationships, token budget, whole items).
  - `stages.rs` records that "the pipeline's keyword path still runs beside it". Running both was a DESIGN CHOICE, not leftover code.
- **11-03** (`PER_MODALITY_FANOUT_GUIDE`, `graph_fanout.rs`): per-modality fan-out; graph digests read entries → flow → structure inside span-out.
- **11-04** (`DOCTRINE_VIOLATIONS_AUDIT`): flagged 21's fixed counts (4 seeds / 8 containers / 1,600-byte coordination layer) "still running beside span-out". FIXED by removing the counts (token-budget stop). The path was KEPT.
- **11-06** (`REVIEW_CONTEXT_FLOW`): the coordination budget unit bug was fixed (tokens × 4); 21's ForStep is listed as context source 9, "span_out_for_step: yes".
- **11-08** (`STATE_CAPTURE_2026-11-08`):
  - Walk 1152 was killed at step 0 by the flat 300 s orchestrator watchdog on `context_aggregation` (no model calls, so the progress-aware layers could not save it). Fixed by concurrent host calls (bounded at 16, order preserved): median 1.01 s, max 1.42 s over 30 runs.
  - Span-out became SCOPED (walk 1155 had cited fixture graphs from other projects) and its keyword rediscovery went through hygiene, ranked.
  - Verified then: host lib 229/229; `fanout.mjs` 13/13; `fanout-coverage.mjs` 17 PASS / 13 tracked SKIP; `workspaces.mjs` 5/5; span-walk walk 1155 complete.
  - Keyword HITS (`keyword_hits.jsonl` → `traversal_ml` dataset) were built the same week (`KEYWORD_CAPTURE_AND_ML_GUIDE`).
- **11-14** (surgery prep; the direction rule): context_aggregation's consciousness layer was removed by an over-read of the direction rule and RESTORED at the operator's instruction. This is the FIRST time the pipeline was cut by mistake. Today's keyword-path removal was the second.

## 4. Why I judged 21 "redundant", and why that was wrong
- I compared only CONTEXT output. Span-out already does scoped, hygienic keyword rediscovery and relationship expansion, so 21's own search → depth-2 traversal → render looked like a second, worse copy: host-wide, not de-duplicated, cutting the last item mid-text.
- I did not trace what else it PRODUCES. Every store search writes `keyword_hits.jsonl` rows (`search.rs` → `record_search`), and 21's term set (raw prompt and step words + branch terms) differs from span-out's. That makes it separate training data for `traversal_ml`.
- I also missed that the parallel run was a recorded design choice (11-02) and that 21 is the step-context assembler and the per-scope entry point.
- **Correct verdict:** NOT superseded. Its context side can be improved (scope what is rendered, de-duplicate, whole-or-nothing) without changing a single search. Plan: `CONTEXT_FLOW_SPANOUT_FANOUT_AGGREGATION_REVIEW_2026-11-26.md` §5.

## 5. Test and surgery updates from today's findings (rows added; nothing deleted)

**Retargeted:**
- **T-S2:** was "induced snapshot write failure in zsei_write → returns failure (pre-#504)". Now:
  - (a) host store write with the data dir read-only → the write is retried / reported, never a phantom success (durable_write);
  - (b) kill power / `sync`-less crash simulation is not testable here. Instead verify by `strace -e fsync,rename` that `apply_local_op` issues fsync(tmp) → rename → fsync(dir) (#504-port).
- **T-ROUTE-5:** was "the zero_shot_simulation PIPELINE LLM call goes through the prompt binary". Now: the stage-4 `zero_shot_simulation` CALL SITE goes through `metered_execute_resilient` → pipeline 9 (limiter line), with no direct provider POST.
- **T-G1:** "written through `/zsei/write`". That route does not exist; writes are `/zsei/query` write variants (audited in `zsei_writes.jsonl`).
- **#505:** now traversal_ml (+ any remaining crate with a `./` default).

**New rows (not RUN):**
- **T-CTX1** 21 keeps its keyword path: one step writes ≥ 2 `search` rows to `keyword_hits.jsonl` (span-out's and 21's), with different term sets.
- **T-CTX2** ForProject spans out from the project's references, scoped: no item from another project; `success:false` with a reason when the project has no references.
- **T-CTX3** workspace_tab GetProjectContext with a ZSEI Project container id → context text; without `token_budget` → refusal (no default).
- **T-CTX4** span-out `out_of_scope` > 0 when a keyword hits another project's container; that container is absent from the packed items.
- **T-ZQ1** GetFileReferences / GetExternalReferences / GetWorkspaceContext answer (were "Unsupported query type") and ozone-mcp `ozone_query` accepts them.
- **T-ZQ2** MoveContainer: refuses root / self / missing parent / cycle; after a move both parents' child lists and the moved container read correctly with NO stale cache (read immediately after).
- **T-ZQ3** ListContainersByType "Blueprint" equals the blueprint containers; an unknown type is an error. GetMethodologiesByTopics matches stored topics only.
- **T-AUTH1** `/auth/logout` → the token is refused by `/pipeline/execute`; the UI logout calls it.
- **T-DEV1** `/devices` lists users beyond id 999; `/devices/keys/profile` (operator only) persists name / type / primary across a host restart (primary is unique); `/devices/current` with a session.
- **T-JUR1** `pipeline_egress(25)` is now unaudited (freed id), `pipeline_egress(5)` local, modality ids local.
- **T-PKG1** package_link GetDependents / FindConflicts / GetRelationshipGraph read the link store; GetDependencies names the data source.
- **T-TXT1** text Readability (4 unit tests in `readability.rs`) and NormalizeWhitespace keep paragraph breaks.
- **T-CODE1** code ParseBuildLog (2 unit tests in `build_log.rs`); CodeModalityOutput Default compiles.
- **T-VOICE1** voice StartListening / StopListening / StopSpeaking return `success:false` with the reason; ArchiveInteraction appends once and refuses a duplicate; GetTranscripts with no limit returns all.
- **T-STORE1** = T-S2(b).

**Surgery waves:** Wave A's durable-writes list keeps #504 under its new location (the host writer). The removed crates drop out of Wave 0's compile set (the generator scans folders; no DEP_TABLE change).

## 6. All edits left (full state; detail in FULL_STATE §13)
1. **Context flow plan** (`CONTEXT_FLOW…REVIEW` §5):
   - 21 ForStep context-side fixes keeping its searches;
   - ForQuery / ForTask / Custom / ForBlueprint on span-out;
   - workspace scope;
   - one budget allocation;
   - the coordination layer reports what it omits;
   - session reconstruction chunks instead of dropping.
   - DONE now: ForProject real; workspace_tab through 21.
2. **ZSEI declared-but-unhandled variants:** SemanticSearch (the reordering relevance basis), GetPackageInfo, GetURLContext, GetContextForTask, Link* / UnlinkFile / Rollback. Each is implement-or-decide.
3. **Live fake-success arms** in the modality crates: StreamToUI × 16, 3D, depth, geospatial, sound export, the CAD CheckInterference label.
4. **security-mcp** tools (package / supply chain, security logs).
5. **Modality list** (FULL_STATE §13.4): convergence, awaiting-extractor readers, capless OPEN rows, sidecar, CAD, parsers, chemistry, CAP-diar / track.
6. **Voice** (§13.5): Y17, the run order, levers.
7. **Feedback / relationships / identity / judgement** (§13.6).
8. **Gaps recorded today:** bootstrap peers, browser-mcp Xvfb, similar past tasks, code_editor theme, the plain log list UI, device profile UI.
9. **Consciousness:** the full capture, then review (last; untouched).
10. **The build pass** (operator go), then the surgery waves with the updated rows.
