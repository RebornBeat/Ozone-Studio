# Past designs against today's code (2026-12-14)
Checked: DESIGNED_NOT_BUILT_REGISTRY, DESIGN_IMPLEMENTATION_AUDIT_2026-11-13 (its open rows), CROSSWALK_DESIGN_FINAL, the deleted-history review (§4). Method: a search for each item's symbols plus reading where found; "not found" means no file names it. The other ~210 documents are NOT re-read: full pass.
| design | today | verdict |
|---|---|---|
| YOLO as a tool on image | visual-mcp, affinity rows | BUILT (fixed to run; measured) |
| modality -> tool affinity table | assets/modality_affinity + /modality/affinity | BUILT (read side) |
| affinity AUTO-RUN (scan / mcps) | every row autostart none | NOT BUILT; audit says maybe superseded by provider bindings + tool routing: operator decision |
| 3D call-graph lens, vault (phase 1), PDF via document-mcp, hit tracking + ML | present | BUILT / superseded |
| screenshot -> visual ingest hook | files mention it | partly: verify live |
| in-world indicators | partial (graphkit indicators, HUD) | PARTIAL, fits, keep |
| farm lens; capture pillar | not found | NOT BUILT (UI); fits, keep |
| screen-overlay assistant | not found | NOT BUILT; design only |
| UI animation set (span_out / run_state / fan-out lens / forge) | not found | NOT BUILT; fits the live feed, keep |
| marketplace listing jurisdiction_tags / requires{} | not found | NOT BUILT; fits, keep |
| latency: reorder-by-health | not found | NOT BUILT; kill-on-timeout part CONFLICTS with never-kill-for-time |
| provider step argument derivation | input_schema used | partly: verify |
| merge-back of fork branches into the main AMT | partial | OPEN, fits |
| cross-walk mechanism 1 (prior blueprint content) | load_prior_design_context | BUILT |
| cross-walk mechanism 2 (recency ring) | not found | NOT BUILT, fits |
| run_modality_refinement, run_deduplication | empty TODO bodies, daemon not started | NOT BUILT: refinement likely covered by capability gaps + meta loop (decide); deduplication fits (nominate by similarity, judge, merge without loss) |
| sense of direction study | docs only | DEFERRED by design |
| Voice V2–V5 | voice pipeline, transcription measured | verify pronunciation live |
| confidence thresholds, caps, per-rule containers, env quotas | removed | SUPERSEDED, do not build |
