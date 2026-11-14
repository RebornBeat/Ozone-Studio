| # | edit | where | ref | pri | status |
| 501 | Pipeline 39 Evaluate refuses un-wrapped execution (ReviewFailed), no simulation | decision_gate/main.rs | FP-1 | P2 | not made |
| 502 | Remove literal importance/confidence/quality in consciousness pipelines; serde default first | consciousness/* | FP-1 | P2 | not made (operator decision) |
| 503 | text_analysis similarity / context_aggregation coverage computed or removed | text_analysis:1212, context_aggregation:713–741 | FP-2 | P2 | not made |
| 504 | zsei_write snapshot: propagate write errors, durable writes | zsei_write/main.rs 96–143, 673 | FP-3 | P1 | not made |
| 505 | Host passes data root in envelope; no relative ./ defaults | sync, context_viewer, methodology_fetch, zsei_query, traversal_ml, zsei_write | FP-3 | P2 | not made |
| 506 | task_manager: single tasks.json owner, no `let _ =` writes | task_manager/main.rs | FP-4 (+#57) | P1 | not made |
| 507 | Shared visibility-aware in-flight-guarded poller | ui/src (43 intervals) | FP-5 | P3 | not made |
| 508 | UI shows host-unreachable after consecutive poll failures | PairingPanel etc. | FP-5 | P3 | not made |
| 509 | Pipeline /execute requires host-issued credential; reject browser-origin requests | shared/ozone_serve.rs ~95–106 | FP-6 | P1 | not made |
| 510 | Malformed envelope → 400, not empty-action | ozone_serve.rs | FP-6 | P2 | not made |
| 511 | Credential file created with mode 0600 (no write-then-chmod window) | ozone_serve.rs save_cred | FP-6 | P1 | not made |
| 512 | Durable capture append + monotonic span id; honest HTTP status | shared/capture.rs:132, ozone_serve.rs write_response | FP-6 | P3 | not made |
