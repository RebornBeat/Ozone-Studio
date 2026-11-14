| # | Edit | File(s) | Source | Pri | Status |
|---|------|---------|--------|-----|--------|
| 113 | Rename literal `max_tokens` hints to a non-cap field (supersedes #109: they are NOT sent by default) | amt.rs x6, stages.rs, grpc, others | FORK_A §66 | P3 | not made |
| 114 | AMT intent/pair/lane dispatch: replace flat `tokio::time::timeout` with `progress_bounded` stall budget | amt.rs 1495, 2193, 3074 | FORK_A §67 | P1 | not made |
| 115 | Lane failure → pause + full-chain retry; return LaneOutcome and gate AMT completion on it | amt.rs 3136–3230, callers 1169/1665 | FORK_A §68 | P1 | not made |
| 116 | Methodology attribution: only the named methodology; unresolved = unattributed, no methodology score | amt.rs 3300–3310, 3758 | FORK_A §68 | P2 | not made |
| 117 | get_container Err in member/rank/enrich loops → retry, not silent drop | amt.rs 2874, 2822, 3496 | FORK_A §68 | P2 | not made |
| 118 | Domain search: retry on Err; prefer exact-name match over first() | amt.rs 3978–3990 | FORK_A §69 | P1 | not made |
| 119 | Synthesized methodologies enter as drafts via refinement meta loop, not live store/state; create failure retries | amt.rs 4040–4072 | FORK_A §69 | P1 | not made |
| 120 | Record methodology gap when synthesis fails | amt.rs 4079–4086 | FORK_A §69 | P2 | not made |
| 121 | Remove `min(3)` layer cap; explicit branch→intent link; unattributed layer | amt.rs 1188, 3905–3913 | FORK_A §69 | P2 | not made |
| 122 | Record non-convergence; use id_to_idx in cross-ref loop | amt.rs 1212, 1284 | FORK_A §69 | P3 | not made |
| 123 | Verify model `source_sentence` against chunk text before setting verified/chunk evidence | amt.rs 1835–1905, 2431/2467 | FORK_A §70 | P1 | not made |
| 124 | Unresolved detail parent → re-ask/pause or explicit unattributed node; key by node_id not name | amt.rs 1861–1870, 2444, 2478, 3823 | FORK_A §70 | P1 | not made |
| 125 | Window-guard branches_summary/known_details in detail prompt | amt.rs 1717–1750 | FORK_A §70 | P2 | not made |
| 126 | Cross-ref pair selection by relevance, record pairs considered/judged, retry failures, de-dup, drop duplicate declarations | amt.rs 2051–2130, 2257 | FORK_A §71 | P2 | not made |
| 127 | Deterministic tie-break in `dominant()` | amt.rs 949–960 | FORK_A §72 | P2 | not made |
| 128 | Enrich hop: window-budgeted, retry traverse/search/get on Err, remove 12/6/5000 caps | amt.rs 3463, 3504, 3575–3625 | FORK_A §73 | P2 | not made |
| 129 | Gap/review logs: never replace on failed read/parse; JSONL append under lock | amt.rs 2703–2799 | FORK_A §74 | P1 | not made |
| 130 | Typed WalkFailure instead of substring `is_pausable_failure` | run_checkpoint.rs 168–180, mod.rs 2184 | FORK_A §75 | P1 | not made |
| 131 | I-loop wait indefinite/pausing; voice failure pauses with audio checkpointed | mod.rs 5462, 2158 | FORK_A §75 | P1 | not made |
| 132 | `validation_status` from configured strength; retry/surface load_pipeline_index and set_* failures | mod.rs 2224, 5587, 2125–2213 | FORK_A §75 | P3 | not made |
| 133 | K-registry knob for User-tier batch width; poisoned-mutex handling; single-pass JSON candidate scan | mod.rs 4859, 4850, 3380 | FORK_A §76 | P3 | not made |
