# Fork B — edit rows (numbering starts #213; none made; all parse/read-level review)
| # | Edit | Where | Finding | Pri | State |
|---|------|-------|---------|-----|-------|
| 213 | Unparseable consciousness store file ⇒ rename aside + OperatorActionNeeded; never overwrite with empty | consciousness/store.rs load_from_disk 169–268 | FORK_B §66 | P1 | not made |
| 214 | Same for assistant_followups.json (dup follow-ups) and i_loop_state.json (unreadable ⇒ busy/unknown) | assistant.rs 445; store.rs 700 | §66 | P2 | not made |
| 215 | Remove 1000/100 caps (archive instead), incremental persistence, per-update trigger list | store.rs 282–340, 500–570 | §67 | P2 | not made |
| 216 | Drop literal significance/intensity/valence constants; stop writing as ml_prediction_weight | store.rs 442/521–536; assistant.rs 878/887 | §67 | P3 | not made |
| 217 | Migration: missing experience_type ⇒ unknown; no default significance; keep unparsable rows | store.rs 1186–1250 | §68 | P3 | not made |
| 218 | Durable retry queue for experience→graph mirror failures; sort+dedup keywords | store.rs 349–383, 413 | §69 | P2 | not made |
| 219 | Assistant digest: drop max_tokens 350; no dedup-hash on failed digest; hold when no meta model | assistant.rs 599/643/683–694 | §70 | P2 | not made |
| 220 | Assistant policy thresholds into config | assistant.rs 67–78 | §70 | P3 | not made |
| 221 | keyword_settle: omit max_tokens 1500, drop 200-item cap, halve-and-retry failed chunks | keyword_settle.rs 366/385/546 | §71 | P2 | not made |
| 222 | Replace modality take(N)/MAX_KEYFRAMES with chunked passes over all items; note "N of M" where cut | video/biology/BCI/haptic/control/3D/IMU/network main.rs | §72 | P2 | not made |
| 223 | Fold modality llm_zero_shot max_tokens into #109 removal | modalities/*/main.rs, text 13 sites | §72 | P2 | not made |
| 224 | Network resilience metrics: real algorithms or omit | network/main.rs 1200–1245 | §73 | P1 | not made |
| 225 | Haptic KNN: real ranked distances, no literal 0.8/0.7 | haptic/main.rs 2123–2145 | §74 | P1 | not made |
| 226 | IMU harmonics: rank by power | IMU/main.rs 1241–1248 | §75 | P2 | not made |
| 227 | Text modality: char-boundary-safe slices at 8093 and 5533; wire/remove overlap skip | text/main.rs 8093/5533/4741 | §76 | P1 | not made |
| 228 | Delete unreachable fabricated EEG channels block | eeg/main.rs 1040–1075 | §77 | P3 | not made |
| 229 | UI: no invented 1/1 or 0/0 identity; ids only from session | useChatSession.ts 99–112; pipeline-ui.tsx 456 | §78 | P1 | not made |
| 230 | UI chat: host is source of truth, merge by turn id, server ids as keys | useChatSession.ts 114–185 | §78 | P2 | not made |
| 231 | Gate /pipeline/ui-component by session, hash-verify, sandbox iframe instead of new Function | pipeline-ui.tsx 183–225; grpc/mod.rs 5862 | §79 | P1 | not made |
