# All edits to make (consolidated 2026-11-14) — NOT yet made; each needs the operator's go (builds/tests still locked)

Priority: P1 = do right after the build gate is green; P2 = next wave; P3 = later. "Doctrine": no caps, no confidence, no skips (hold = pause/retry), chunk never refuse, local first then EU.

| # | Edit | Where | Why / source | Pri |
|---|---|---|---|---|
| 1 | Marketplace LISTINGS: jurisdiction classification (declared + classified + requires) on tool/methodology/pipeline/rule-set listings; per-instance filled requirements store `listing_requirements.json` feeding `requirements.rs`; routes; UI display + fill-in; review-before-download shows unaccepted requirements and blocks install while held | network/mod.rs, peer_import.rs, offer_review.rs, requirements.rs, grpc/mod.rs, MarketplacePanel.tsx | operator 2026-11-13; FINDINGS §6 | P1 |
| 2 | Rename "offer" → "listing" (UI strings, docs, routes with compat aliases, file names read under both) | grpc/mod.rs, peer_import.rs, ui, docs | operator 2026-11-13 | P1 |
| 3 | Provider-step argument derivation: store `input_schema` per tool from MCP `tools/list`; one registered zero-shot call fills args against the schema (single-string-param shortcut; failure pauses) | mcp_supervisor.rs, tool_routing.rs, ZERO_SHOT_CALL_REGISTRY | FINDINGS §4 | P1 |
| 4 | Record link-time rejections (unsupported extension/modality) as capability gaps kind `modality`; then remove `run_modality_refinement` citing modality_ext.rs + record_capability_gaps | file_reader.rs/graph_on_link.rs, task/mod.rs | FINDINGS §3 | P1 |
| 5 | Meta duplicate detector (proposal + awaiting item, never auto-merge); then remove `run_deduplication` citing it | meta_loop.rs, task/mod.rs | FINDINGS §3 | P2 |
| 6 | Relationship constructors: Supersedes (AMT versions, methodology update/merge, blueprint bumps), SourcedFrom (peer import, file link), DocumentedAt (code↔docs); decide JurisdictionScope (tag namespacing) and mark inverse variants schema-only | amt.rs, peer_import.rs, graph_on_link.rs, container.rs docs | FINDINGS §5 | P2 |
| 7 | `order_for_search`: do not hold MODEL_CACHE across ranking; cache the registry stamp; read OZONE_KEYWORD_BACKENDS once | keyword_program.rs | FINDINGS §8 | P1 (small) |
| 8 | Show awaiting jurisdiction RequireConfirmation reviews in the work-order tree/held-calls view with an explicit "awaiting your confirmation" state; resolve or clear the old local `aw-4d801ff9cc9d574c` | WorkOrderTree.tsx, HeldCallsPanel.tsx, local data | FINDINGS §2 | P2 |
| 9 | Ozone Vault per spec (encrypted store, lease-only access, no HTTP reveal, audit, UI, farm-vault migration, methodology rule) | new src/vault/, grpc, ui, tools/browser-farm-mcp | FINDINGS §7 | P2 |
| 10 | Document-extraction real run (document-mcp registered on the EU? pdf/docx E2E) + a per-modality tool aggregation view (which tools expand which modality) in Marketplace/UI | tools/document-mcp, ui | operator 2026-11-13 (PDF/DOCX = text via tools) | P1 (verify) |
| 11 | Regenerate `system_call_graph.json` after the gate; add the drift check to the suite | tools/call-graph, third-party-verify | FINDINGS §9 | P1 |
| 12 | Marketplace: coalescing many publishes into one push | network/mod.rs, i_loop/ripple | STATUS §C | P3 |
| 13 | UI designs: Fan-out Lens, AMT growth, blueprint forge finale, step wave, run_state/span_out frames, Farm lens, in-world indicators remainder (screen overlay deferred) | ui/graphkit | UI_ANIMATION_DESIGN, REVIEW_UI_PROGRESS | P3 |
| 14 | Docs: LATENCY_AUDIT.md candidate statuses (C3/C4/C6/C7 built; C5 superseded), GRAPH_RELATIONSHIP_REGISTRY rewrite after #6, TOOLS_PIPELINES guide, README items; refresh OPEN_ITEMS and the audit rows 9/11/20 | docs | FINDINGS §1 | P1 (docs) |
| 15 | Re-run the seven area reviews (A1–A7) for the unreviewed code; each returns FINDINGS + EDITS_NEEDED | docs/evidence/full-review/ | FINDINGS §10 | P1 |
| 16 | Training readiness verification at the first real run: dataset groups > 0, held-out evaluation, promotion yes/no, warm-started rolling candidate, pretrained-encoder weights (operator) | keyword_program.rs, models dir | FINDINGS §8 | P1 (run) |
