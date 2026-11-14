# Design → implementation audit and full state capture (2026-11-13, first pass)

Operator ask: "review not just this design but ALL other designs and anything left never implemented; identify all open items, all superseded, and a full state capture." Docs/data only. No build, no tests. Everything marked BUILT below is **parse-only unless stated** (EU runs build8 from 2026-11-10; nothing after it is compiled).

## 0. Method and honest coverage
- Read in full or in their open-lists: `DESIGNED_NOT_BUILT_REGISTRY`, `MASTER_REMAINING_WORK_GUIDE`, `STATE_CAPTURE`, `FINAL_REVIEW_2026-10-31`, `OPEN_WORK_2026-10-06`, `UI_UX_FORK_PLAN`, `STATUS_2026-11-10`/`-11-12`, `ZERO_SHOT_EXPANSION_GUIDE` (E-table), `ACTING_LOOP_GUIDE`, `SCREEN_OVERLAY_ASSISTANT_GUIDE`, `METHODOLOGY_BLUEPRINT_TOOLS_REVIEW`, `MCP_TOOLS_MODALITY_ARCHITECTURE_REVIEW`, `REVIEW_ALIGNMENT_2026-11-05`, `REVIEW_UI_PROGRESS_2026-11-06` (via the "not built / not started / unbuilt / designed-not / unwired" sweep over all 124 docs: 149 hits, every hit triaged below or listed in §6).
- Tag **V** = verified in this pass against the code (grep/read); **D** = from the document only (not re-verified: do not trust blindly); **S** = superseded by a later ruling/implementation (the superseder is cited).
- NOT covered in depth: the 2026-09/10 per-modality guides (MODALITY_EXPANSION, GEOMETRY, LOCALIZATION_TRAVERSAL, DOMORPHER_*, VERDADX_CEREBRIX, BUILDING_GRAPH_AGI_HARNESSES, BROWSER_AUTOMATION, REVERSE_ENGINEERING) beyond their "not built" lines; `technical_documentation.md` and `OZONE_STUDIO_SPECIFICATION.md` (the spec itself) were not diffed against the code. §7 lists the follow-up pass.

## 1. Designed and NOT built (open)
| # | Item | Source | Evidence | Decision / next |
|---|---|---|---|---|
| 1 | Marketplace LISTING classification: `jurisdiction_tags[]` and `requires{device,credential,platform}` on tool (and methodology/other) listings ("offers" is a retired term — the operator calls them listings) | METHODOLOGY_BLUEPRINT_TOOLS_REVIEW §manifest (L210) | V: no `jurisdiction_tags` anywhere in src/ui/tools | DECIDED 2026-11-13 (operator): listings DO carry a jurisdiction classification; mostly per TOOL, also methodologies/other kinds; each instance's operator fills in the jurisdiction requirements per listing. Enforcement side exists (`applies.destinations`). TO BUILD: classification + requirements fields on listings, instance-filled requirements per tool/methodology, marketplace UI display + review-before-download. Rename 'offer' → 'listing' in docs/UI/routes where still used (code: peer_import.rs, offer_review.rs, /marketplace/offers…). |
| 2 | Ozone Vault (accounts/notes/anything; lease-only tool access; HTTP reveal refused) | DESIGNED_NOT_BUILT §5; MASTER_REMAINING §vault; MASTER_TEST S6 | V: no vault in src/ui; only `tools/browser-farm-mcp` plaintext vault pattern | OPEN — security-relevant; build next after the build gate (operator decision on scope). |
| 3 | Farm lens (browser-farm in the engine UI) | DNB §2 | V: no FarmLens | OPEN (UI). |
| 4 | ~~PDF/DOCX pipeline~~ — **CORRECTED 2026-11-13: NOT open; SUPERSEDED/BUILT.** PDF/DOC/DOCX/RTF/ODT/ODS/ODP/PPT/PPTX are TEXT-modality inputs: `file_reader.rs` / `modality_ext.rs` route them to pipeline 100, and the text pipeline extracts through the `document-mcp` tool (`document_extract`, `document_info`, `document_images`, `document_formats`; tools/document-mcp :3282) via the metered `/mcp/call` (`text/main.rs` ~L8460); a missing tool is a real failure (pause/retry). The first-pass audit wrongly listed it open (the grep matched `text/main.rs` and I misread it). | DNB §6 | V (read file_reader.rs, modality_ext.rs, text/main.rs, document-mcp/server.mjs) | Operator ruling 2026-11-13: it IS text, tools aggregated under the modality (like image); no new modality or pipeline. Remaining: a real run, and the tool-per-modality aggregation view in the Marketplace/UI. |
| 5 | Modality → tool auto-run registry | DNB §7b (2026-10-30) | V: no code | NEEDS OPERATOR DECISION: probably superseded by methodology provider bindings + tool routing (`tool_binding.rs`, `tool_routing.rs`); keep only if auto-run on graph build is wanted. |
| 6 | In-world indicators (per-node/per-relation live indicators) | DNB §4; GRAPH_NATIVE_UIUX §4.4 | V: partial — `graphkit/indicators.tsx` + engine HUD/pulses landed; the full list is not | PARTIAL. |
| 7 | Screen-overlay assistant (second always-on-top window, hover-to-interact) | SCREEN_OVERLAY_ASSISTANT_GUIDE | V: no overlayWindow/OverlayApp | OPEN (design only). |
| 8 | UI animation set: `span_out` frame, trace/step ids on frames (E2), Fan-out Lens, `run_state` (E3), missing markers (E4), AMT growth (E5), blueprint "forge" finale, step wave; one honest live feed for the whole walk | UI_ANIMATION_DESIGN_2026-11-03; REVIEW_UI_PROGRESS §5–6 | V: ui has none of span_out/run_state frames | PARTIAL-SUPERSEDED: `walk_feed.rs` + `/callgraph/events|meta|runs` + trace_id on node events + engine visual cover the live-feed/trace part; Fan-out Lens, AMT growth, forge finale, step wave remain OPEN. |
| 9 | Latency candidates: reorder-by-health flag, kill subprocesses on timeout, per-lane retry | LATENCY_AUDIT §3; OPEN_WORK 3.29 | V: no `reorder_by_health` / kill-on-timeout symbols | OPEN (small, mechanical). |
| 10 | Provider-step call-time argument derivation (`input_schema`, `timeout_ms`, `provider`, `modality`), context-mirror ripple for `call_global`, modality-first affinity / 3D owner | REVIEW_ALIGNMENT F5/F6; MODALITY_TOOL_AFFINITY "new findings … not built" | D (V: `input_schema` exists on pipeline types only) | OPEN. |
| 11 | Marketplace: coalescing many publishes into one push; local classification beyond what `classify_offer` labels; activating a staged offer; UI still says "turn on auto_broadcast_sync" in two places (MarketplacePanel ~207/~410) | STATUS_2026-11-10 §C/L192 | V (classify_offer exists in peer_import.rs; coalescing absent) | OPEN small; the UI text fix is mechanical (point at `exchange.publish_*`). |
| 12 | P2P: notes/claims mirrored as ZSEI containers; §5.6.4 first scoped step; content replication | P2P_AND_SHARED_MCP guide L505/526/682 | D; the guide §7 is STALE (approve-peer/review exist) | OPEN-designed; correct the stale guide text. |
| 13 | Pretrained-encoder runtime + weights (operator action); removing marker tags from `keywords` (readers must migrate first) | DNB 2026-11-08 sections; KEYWORD_CAPTURE_AND_ML_GUIDE | D | OPEN (operator-gated). |
| 14 | E23 request-side keyword validation | ZERO_SHOT_EXPANSION E23 | V: no request-side validation pass | OPEN (decision: ephemeral keywords — leave unvalidated unless the operator asks). |
| 15 | E28 principles-only methodologies (38) + 5 `{methodology, steps}`: regeneration | ZERO_SHOT_EXPANSION E28; STATUS L47/70 | V: modify pass + audit EDITED, not executed | Runs after deploy (meta loop, ~43 free-tier calls); consistent with methodology-final apply order. |
| 16 | Sensor modality raw-input path; modality shells (video, EEG, sound, haptic, thermal, EM, BCI, radar, sonar, hyperspectral) | FINAL_REVIEW 10-31; checklist L133 | V: shells fail honestly (FABRICATED_OUTPUT_AUDIT) | DEFERRED by the operator ("sensor modalities no … yes ensure captured"). |
| 17 | Voice V2–V5 / transcription (Whisper) | VOICE_BOX_GUIDE; MODALITY_EXPANSION | D: a `voice` pipeline exists; guide says V2–V5 unbuilt — status unverified (REVIEW_ALIGNMENT A6) | VERIFY with a real `voice` E2E before editing the guide. |
| 18 | Fabricated-output items still marked: `run_modality_refinement` / `run_deduplication` TODO bodies in `src/task/mod.rs` (daemon never started) | FABRICATED_OUTPUT_AUDIT H5 | V: the TODO bodies still exist; `start_refinement_daemon` has no caller (lib.rs L1165 note) | Dead-code rule: NOT superseded (modality detection of new data patterns is not covered by `meta_loop::act_on_refinement_candidates`, which refines methodologies) → leave for review / or implement. |
| 19 | Graph relationship variants possibly never constructed (the registry's per-modality edge types Exports/DependsOn/References/TypeOf; container `RelationType` variants with zero constructor sites: CallsTo/CalledBy?, ImportsFrom, ExportsTo, DepictsSameEntity, DerivedFrom…) | GRAPH_RELATIONSHIP_REGISTRY | V (partial): a quick count of `RelationType::<Variant>` construction sites shows Contains 1, DependsOn 1, ForkOf 2, ContinuedBy 1, Renders 1, SimilarTo 2 and 0 for the others — but construction may go through helper tables, so the count is a hint only | RE-VERIFIED in the 2026-11-13 full code review (docs/evidence/full-review/). OPEN by design (schema-only); registry doc stale for Calls/Defines (code cross-file structural layer landed 4d8ac59). |
| 20 | Merge-back v2: graft fork branches into the main AMT | STATE_CAPTURE L284/300; docs/AMT_EXPANSION.md | V: partial — expansion grafts into the work-order tree (amt_loop.rs L409/L455); fork-branch merge not found | OPEN-designed. |
| 21 | ACTING_LOOP: Security/Coordination/TaskFailed actors, ripple dispatch | ACTING_LOOP_GUIDE §6 | V: `src/orchestrator/actors.rs` + lib.rs wiring exist | BUILT (parse-only) — guide still says "queued, not started" (stale). The open design question (global project-less candidates) is D/unverified. |
| 22 | UiDocument engine work queue; DOM observer; farm/android | UIDOCUMENT_ENGINE_REVIEW §5; FINAL_REVIEW row 127 | D (pipeline 127 + ingest route landed uncompiled) | OPEN until the build gate. |
| 23 | Crates/pipelines never built: `sync`, `auth`, and "18 unbuilt pipelines" | FINAL_CAPTURE_2026-11-08 #9; REVIEW_OPTIMIZATION L187 | D | Operator ruling: no action; L1 gate (`cargo check` every crate) is the proposed fix — OPEN with the build gate. |
| 24 | `mmap:false` cross-mode index rebuild | STATE_CAPTURE L305 | D | DEFERRED (layouts identical). |
| 25 | W11 single oversize item (one node larger than a window) text-splitting policy | REVIEW_WINDOWING W11 | D | S by the chunking doctrine ("never refuse by size, chunk") — implement as chunking where `assemble` still trims. VERIFY. |
| 26 | REVIEW_OPTIMIZATION "proposed design (to review, not built)" L256 and suggested order | REVIEW_OPTIMIZATION_2026-11-06 | D | NEEDS operator review. |
| 27 | Operator ops (not code): rotate the OpenRouter key; EU SSH hardening (76k failed logins); stale tasks/fixtures cleanup (C7); push | EDIT_MANIFEST 11-04 #27; REVIEW_ALIGNMENT C7 | D | Operator-gated. |

## 2. Built since the designs (design rows that are now closed — docs still say open)
- `capability_ids` (stage 4/7), tools per methodology rule: **S** by provider bindings (`tool_binding.rs`: rule `requires[]` → provider → blueprint provider step; capability gaps → binding proposals → Marketplace WANTED) and tool routing (`tool_routing.rs`, default ON). V.
- E26/E29 refinement consumer, E27 offer review, E30 tool creation, P2P end to end (publish/pull/fetch/verify/import/stage): BUILT parse-only (STATUS_2026-11-10 §B2). V (symbols present).
- 3D call-graph lens: BUILT 2026-11-12/13 (engine visual: call-graph layer, per-modality sites, task selector, Meta icons, loops plane). V.
- Hit tracking / custom ML ranker, typed scope, envelope fix: EDITED (DNB 2026-11-08 sections). D.
- ContextRecord per model call (OPEN_WORK 3.4): `context_budget.rs::ContextRecord` + `capture/context_records.jsonl`. V.
- Screenshot → ingest hook: route `POST /capture/ingest_image` + `OZONE_BROWSER_INGEST_URL` hook in browser-mcp exist (default OFF as designed). V.
- Native history store, bridges break-off, MCP as a model, key approval, per-jurisdiction requirements, usage limits (opt-in), credentials matrix: all 2026-11-12/13 (see STATUS §F/G2 and docs/evidence/*/REPORT*.md).

## 3. Superseded (do not build; cite the superseder)
| Design | Superseded by |
|---|---|
| Per-rule containers; "rule gate drops inapplicable rules" | Sound methodology: all rules apply; inapplicable = refine/split signal (memory `project_sound_methodology_all_rules_apply`; E25/E26/E29) |
| Fixed caps/limits, `max_tokens` literals, truncation, 300-char reasons | No-caps doctrine + chunking (R1 removed the last peer-reason cap) |
| Confidence scores / thresholds (`TraversalMLModel.confidence_threshold`, `GateResult.confidence`, edge `confidence`) | No self-reported confidence; yes/no strength-N votes (removed 2026-11-11) |
| Opt-in `OZONE_MCP_DAILY_LIMIT` env quota | Operator-established `usage_limits` (default none; held when reached) |
| `auto_broadcast_sync` policy decision | `exchange.publish_*` + "notify and gate, never auto-apply" (alias kept) |
| Tool gaps filled from marketplace offers | Tool creation automatic on an identified need; offers never fill gaps (STATUS §S) |
| Paired-device sync "no-action" applied to P2P | Sync no-action covers paired devices only; P2P gets full work |
| Console providers (tools/bridges control-plane/web proxy) | Host provider layer (VENDOR_PRESETS, `cli`/`mcp` transports) + vendored engine bridge |
| In-memory integrity version index / full-copy snapshots / beacon `file_history` | `src/history` chunked store (legacy imported, originals kept) |
| "Not built: approve-peer / peer review" (P2P guide §7) | Both exist (`/network/approve-peer`, review) — guide text STALE |

## 4. Built but never compiled (EDITED / PARSE-ONLY waves since build8)
Every wave listed in STATUS_2026-11-12 §A/§F/§G2 and docs/OPEN_ITEMS_FINAL_2026-11-13 (≈111 Rust files changed since 93ee8ec parse clean under rustfmt; 54 TS/TSX transpile clean; all changed JS passes `node --check`). Nothing is verified until the build gate (cargo check → build → lib tests → pipelines → `npm run typecheck`).

## 5. Operator-gated data/ops
Methodology-final apply (57 drafts), container-coherence runbook (6 merges, 7-draft delete after canonicals 40396/40125 are live and citers repointed), 248 keyword validations, tag backfills, strict-search flip, rule-fix `--apply` (needs crate ≥ 88d700a), key rotation, EU SSH hardening, TOFU first-key check, marketplace two-host test, push.

## 6. Stale docs to correct (claims contradict the code)
FIXED 2026-11-13 (state notes/replacement paragraph added, additive): README "Still open"; DESIGNED_NOT_BUILT_REGISTRY; MASTER_REMAINING_WORK_GUIDE; STATE_CAPTURE; ACTING_LOOP_GUIDE (already had a 2026-10-23 correction; actors verified); P2P guide §7 (already had a 2026-11-04 note); GRAPH_RELATIONSHIP_REGISTRY. STILL TO FIX in code/UI: MarketplacePanel text "turn on auto_broadcast_sync" (two places), the term "offer" → "listing".

## 7. Follow-up pass (not yet done)
Per-item verification of every **D** row above, and a full read of the guides listed under "NOT covered" in §0 plus a spec-vs-code diff of `OZONE_STUDIO_SPECIFICATION.md` / `technical_documentation.md`. Recommended as parallel forks per document cluster once usage allows; each returns a table row per designed item with V/S/open and the evidence line.


## 8. CORRECTIONS 2026-11-14 (parent, inline verification — supersede the rows above)
- Row 9 (latency candidates): C3 gate, C4 reorder-by-health, C6 kill-on-abandon, C7 per-lane retry are BUILT; C5 superseded by the progress-aware ceiling. See docs/evidence/full-review/FINDINGS_INLINE.md §1.
- Row 20 (merge-back v2): BUILT as `AMT::merge_back_to_main` (amt.rs ~546, tested).
- Row 11 (auto_broadcast_sync text): fixed for hosts that report `exchange`; only the offer→listing rename remains.
- Rows 4/1: see §1 and DECISIONS_2026-11-13.
- Consolidated edit list: docs/evidence/full-review/ALL_EDITS.md; how it comes together: FINAL_SUMMARY.md.
