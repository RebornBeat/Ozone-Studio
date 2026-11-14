| # | Edit | Files | Finding | Pri | Status |
|---|------|-------|---------|-----|--------|
| 313 | Proof analysis: is_valid/confidence absent unless a verifier ran; populate gaps or report not performed; FAIL verify:true with no verifier | math/main.rs 2460–2570 | FORK_C §66 | P1 | not made |
| 314 | Option<f32>/remove confidence for "0.0 = not computed" fields | audio, image, math types | §67 | P2 | not made |
| 315 | Audio Transcribe/Diarize → Err (route to ASR tool) instead of Ok-empty | audio/main.rs 943–968, 2018–2050 | §68 | P2 | not made |
| 316 | Code modality: propagate graph write errors; file before container; UpdateGraph success:false on failed write; atomic write | code/main.rs 176–195, 2705–2719 | §69 | P1 | not made |
| 317 | control + geospatial: windows_for instead of take(25)/80 chars; propagate llm label failures (6 sites) | control 1171–1180, geospatial 1040–1056, 3D 1688, CAD 1173, depth 967, hyperspectral 2198, kinematics 1227 | §70 | P2 | not made |
| 318 | Delete 54 dead fabricated bodies behind early returns; guard test on allow(unreachable_code | 20 modality files | §71 | P3 | not made |
| 319 | Shared durable (temp+fsync+rename) graph writer for 16 save_graph copies | modalities/*/main.rs, shared/ | §72 | P2 | not made |
| 320 | One shared async llm_zero_shot (tokio::process, watchdog, typed retry) replacing 18 blocking copies | modalities/*/main.rs, shared/ | §72 | P2 | not made |
| 321 | Remove graph-construction take(N) caps (hyperspectral 200, EM 50, CAD 50, PNG tEXt); honor joint_ids; "N of M shown" on prompt samples | hyperspectral 1579, EM 1209, CAD 2036–2043, image 1618–1620, biology 1321–1341 | §73 | P2 | not made |
| 322 | Per-modality capability table (implemented / provider-only / not implemented) in docs and a surface; verify chem-mcp/dna-mcp are registered as aggregated tools | docs, /modalities | §74 | P3 | not made |
