# Edits actually MADE in the surgery-preparation phase (2026-11-14) — parse-checked with rustfmt only; NOT compiled, NOT run
Operator direction: "continue with all edits, no build no tests, to prepare for surgery protocol". Direction rule: meta may call non-meta; non-meta may not call into meta.
| edit | what changed | files | state |
|---|---|---|---|
| #509 | pipeline `/execute` requires the host call token (`x-oz-call`, constant-time compare), refuses any request carrying an `Origin` header; serve-mode generates a 256-bit OS-RNG token, hands it to the host in the registration body, refuses to serve without OS randomness; host stores it in memory per pipeline id and sends it on dispatch | assets/pipelines/shared/ozone_serve.rs, src/pipeline/remote.rs, src/grpc/mod.rs (RemotePipelineRegisterRequest.call_token + set_call_token) | made, uncompiled |
| #510 | malformed JSON body → 400 (was: empty action run through the handler) | ozone_serve.rs | made |
| #511 | credential file created with mode 0600 from the first byte (OpenOptions mode) | ozone_serve.rs save_cred/write_secret_file | made |
| #512 (part) | honest HTTP status (401/400/500), serialization failure no longer an empty 200 | ozone_serve.rs write_response_status | made (capture.rs append + span id NOT yet) |
| #504 | zsei_write: atomic_write (temp+fsync+rename+dir fsync) for state, snapshots, embeddings; snapshot returns an id only when its files were written; absent state = legit, read/parse/write failure = error; no `.ok()` | zsei_write/main.rs | made |
| #506 (part) | task_manager: write_json_durable replaces 7 `let _ = fs::write(..unwrap_or_default())` (a serialization failure no longer writes an empty file); single-owner design (#57) NOT done | task_manager/main.rs | made |
| #503 | similarity_score / coverage_score are `Option<f32>`, now None (no fabricated 0.8/0.9/1.0) | text_analysis/main.rs, context_aggregation/main.rs | made |
| #513 | `/consciousness/` added to the protected-route list (reads were open). Consider the UI: reads go through hostGet (bridge/device session) | src/grpc/mod.rs PROTECTED | made — operator may veto (it was a judgment call) |
| (reverted) | task_manager consciousness hooks + context_aggregation consciousness reads were removed then RESTORED at the operator's instruction | — | net: no change |
Not yet made from Wave A: #93/#94 (/ws Origin+ticket, exact-origin CORS), #95, #57, #59 rest, #110 slug, #90 slices, #108/#114/#115 AMT, #129, #415, #413, #86 identity, #77 credential scope.
