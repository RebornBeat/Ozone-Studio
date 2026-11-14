| # | Edit | Where | Source | Pri | Status |
| 413 | AMT container persist failure → retry_until_ok (no continue with amt_container_id None); tree serialize failure = hard Err before container create | amt.rs 168–200, 408–410 | FORK_D §66 | P1 | not made |
| 414 | Real blake3 content_hash (or absent) and drop literal integrity_score 1.0 for AMT container | amt.rs 296, 433–438 | FORK_D §66 | P2 | not made |
| 415 | merge_back_to_main: target container's current object_store_path (not earliest file); no unwrap_or_default overwrite; per-project serialization | amt.rs 565–655 | FORK_D §66 | P1 | not made |
| 416 | Prior-generation lookup propagates errors; reverse ContinuedBy edge retried; tree files via durable_write | amt.rs 263–289, 455–512 | FORK_D §66 | P2 | not made |
| 417 | Step retries: no literal cap of 1, retry/pause for every pipeline (confirm run_checkpoint behaviour first) | mod.rs 982/1091; stages.rs 4065–4085 | FORK_D §67 | P2 | not made |
| 418 | resolve_context_limit: unknown window for unregistered id (recorded/hold), checked cast | mod.rs 1125–1160 | FORK_D §67 | P2 | not made |
| 419 | ResponseVoiceSpec fields Option<f32>; no fabricated 0.5 | mod.rs 1465–1481; response.rs 54–61 | FORK_D §67 | P3 | not made |
| 420 | ORDERING: add #[serde(default)] to AMTNode/AMTRelation confidence BEFORE removing mirror-confidence writers; reader test over persisted AMT files | mod.rs 686–706 | FORK_D §67 | P1 | not made |
| 421 | render_within_budget: split into extra calls instead of dropping user-derived text | amt.rs 94–143 | FORK_D §68 | P2 | not made |
| 422 | TaskDetailPanel awaiting fetch error: keep last item + "could not refresh" | ui TaskDetailPanel.tsx 161–166 | FORK_D §69 | P2 | not made |
| 423 | UnifiedSearch: per-source error note; server-side capture search | ui UnifiedSearch.tsx 99–174 | FORK_D §69 | P2 | not made |
| 424 | StatusBar unknown≠0; App web-mode config-failure banner/retry; shared usePolled in-flight guard | ui StatusBar.tsx, App.tsx, pollers | FORK_D §69 | P3 | not made |
| 425 | Replace literal display caps (20/20/8/50) with paging | ui FileReferenceViewer, AmtTreeView, MarketplacePanel, ThemeArea | FORK_D §69 | P3 | not made |
