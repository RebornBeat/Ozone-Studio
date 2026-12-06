# Environment switches

## The ones added or relied on in the recent work
| Switch | Default | Meaning |
|---|---|---|
| OZONE_READING_WINDOW | smallest chain window | reading window exported to pipelines |
| OZONE_SPAN_OUT_SCORE_FLOOR | 0 | span-out score floor |
| OZONE_PRIVACY_WINDOW_SECS | 900 | privacy chip look-back |
| OZONE_GRAPH_DERIVE_RULES | assets/graph_derivation_rules.json | derivation rules file |
| OZONE_JUDGE_INJECT | on | set `judge` on judged modality actions |
| OZONE_CODE_RELATIONS_AUTO | on | automatic SimilarTo |
| OZONE_CODE_REFACTORS_AUTO | on | automatic Refactors from history |
| OZONE_CODE_PYTHON_NATIVE / OZONE_CODE_RUST_NATIVE | off | native code paths |
| OZONE_CODE_PARITY | off | log regex-vs-native differences |
| OZONE_TEXT_GRAMMAR_EDGE_VOTES | on | vote on each grammar edge |
| OZONE_TEXT_ENTITY_TRAVERSAL / OZONE_TEXT_TOPIC_TRAVERSAL | on | traversal nominators |
| OZONE_3D_MAX_FILE_BYTES | derived | 3D size bound override |
| OZONE_SOURCE_PATH | set by the text pipeline from its Analyze file path | source path on rejected-candidate rows (was never set; wired 2026-12-02) |

Switches that default ON and cost model calls: judge injection, SimilarTo, Refactors, grammar-edge votes, entity and topic traversal.


## Every `OZONE_*` name in the Rust sources (201), with where it first appears
| name | first use |
|---|---|
| `OZONE_3D_MAX_FILE_BYTES` | `assets/pipelines/modalities/3D/glue.rs:14` |
| `OZONE_ADB` | `src/mcp_supervisor.rs:266` |
| `OZONE_AFFINITY_PORT` | `src/mcp_supervisor.rs:164` |
| `OZONE_ANALYSIS_REUSE` | `assets/pipelines/modalities/text/main.rs:2485` |
| `OZONE_ANDROID_PORT` | `src/mcp_supervisor.rs:135` |
| `OZONE_ANTHROPIC_MAX_TOKENS` | `assets/pipelines/general/prompt/main.rs:903` |
| `OZONE_API_ENDPOINT` | `assets/pipelines/general/prompt/main.rs:2241` |
| `OZONE_API_FORCE_MAX_TOKENS` | `assets/pipelines/general/prompt/main.rs:1063` |
| `OZONE_API_KEY_ENV` | `assets/pipelines/general/prompt/main.rs:2242` |
| `OZONE_API_MODEL` | `assets/pipelines/general/prompt/main.rs:2244` |
| `OZONE_APPROVED_KEYS` | `src/auth/mod.rs:104` |
| `OZONE_ASSETS_PATH` | `src/bootstrap.rs:98` |
| `OZONE_ASSISTANT_MIN_GAP_SECS` | `src/orchestrator/ripple_class.rs:192` |
| `OZONE_AUDIO_BIN` | `assets/pipelines/general/voice/main.rs:623` |
| `OZONE_AUTO_EXECUTE_TASKS` | `src/lib.rs:1562` |
| `OZONE_AVB_OFF` | `assets/pipelines/general/voice/avb.rs:24` |
| `OZONE_AVB_TABLES` | `assets/pipelines/general/voice/avb.rs:280` |
| `OZONE_BRIDGE_PORT` | `src/mcp_supervisor.rs:100` |
| `OZONE_BROWSER_PORT` | `src/mcp_supervisor.rs:152` |
| `OZONE_CAD_PORT` | `src/mcp_supervisor.rs:162` |
| `OZONE_CAPTURE_DATA_DIR` | `assets/pipelines/shared/capture.rs:27` |
| `OZONE_CEREBRIX_PORT` | `src/mcp_supervisor.rs:115` |
| `OZONE_CHAT_CONTEXT_TURNS` | `src/orchestrator/chat_store.rs:380` |
| `OZONE_CHEM_PORT` | `src/mcp_supervisor.rs:128` |
| `OZONE_CLI_CWD` | `assets/pipelines/general/prompt/main.rs:1733` |
| `OZONE_CODE_GRAPH_PORT` | `src/mcp_supervisor.rs:148` |
| `OZONE_CODE_PARITY` | `assets/pipelines/modalities/code/main.rs:2645` |
| `OZONE_CODE_PORT` | `src/mcp_supervisor.rs:104` |
| `OZONE_CODE_PYTHON_NATIVE` | `assets/pipelines/modalities/code/main.rs:2641` |
| `OZONE_CODE_REFACTORS_AUTO` | `src/orchestrator/code_relations.rs:53` |
| `OZONE_CODE_RELATIONS_AUTO` | `src/orchestrator/code_relations.rs:7` |
| `OZONE_CODE_RUST_NATIVE` | `assets/pipelines/modalities/code/main.rs:2703` |
| `OZONE_CODE_SEMANTIC_RELATIONS` | `assets/pipelines/modalities/code/main.rs:3935` |
| `OZONE_CONFIG` | `src/cli.rs:182` |
| `OZONE_CONNECTOME_PORT` | `src/mcp_supervisor.rs:117` |
| `OZONE_CONSCIOUSNESS_ENABLED` | `assets/pipelines/general/task_manager/main.rs:38` |
| `OZONE_CONSCIOUSNESS_PATH` | `assets/pipelines/consciousness/collective_consciousness/main.rs:52` |
| `OZONE_CONTEXT_DIR` | `src/grpc/mod.rs:8695` |
| `OZONE_CONTEXT_LENGTH` | `assets/pipelines/general/prompt/main.rs:2246` |
| `OZONE_CRAFT_PORT` | `src/mcp_supervisor.rs:166` |
| `OZONE_DATA_PATH` | `assets/pipelines/general/file_link/main.rs:772` |
| `OZONE_DETECT_LANGUAGE` | `src/config/mod.rs:1176` |
| `OZONE_DNA_PORT` | `src/mcp_supervisor.rs:127` |
| `OZONE_DOCUMENT_PORT` | `src/mcp_supervisor.rs:155` |
| `OZONE_EARS_CLASSES` | `src/config/mod.rs:1143` |
| `OZONE_EARS_MODEL` | `src/config/mod.rs:1140` |
| `OZONE_EARS_PORT` | `src/mcp_supervisor.rs:157` |
| `OZONE_EARS_PYTHON` | `assets/pipelines/modalities/audio/main.rs:244` |
| `OZONE_EARS_SCRIPT` | `assets/pipelines/modalities/audio/main.rs:244` |
| `OZONE_EE_PORT` | `src/mcp_supervisor.rs:161` |
| `OZONE_FALLBACK_CHAIN` | `assets/pipelines/modalities/text/main.rs:2291` |
| `OZONE_FARM_PORT` | `src/mcp_supervisor.rs:153` |
| `OZONE_FEEDBACK` | `assets/pipelines/modalities/image/main.rs:1164` |
| `OZONE_FEEDBACK_VIDEO` | `assets/pipelines/modalities/video/main.rs:2639` |
| `OZONE_GCAL_CLIENT_ID` | `src/mcp_supervisor.rs:327` |
| `OZONE_GCAL_CLIENT_SECRET` | `src/mcp_supervisor.rs:328` |
| `OZONE_GCAL_PORT` | `src/mcp_supervisor.rs:110` |
| `OZONE_GEOSPATIAL_PORT` | `src/mcp_supervisor.rs:130` |
| `OZONE_GIT_PORT` | `src/mcp_supervisor.rs:105` |
| `OZONE_GPU_LAYERS` | `assets/pipelines/general/prompt/main.rs:2250` |
| `OZONE_GRAPH_DERIVE` | `src/graph_derive.rs:228` |
| `OZONE_GRAPH_DERIVE_RULES` | `src/graph_derive.rs:178` |
| `OZONE_GRAPH_FILES` | `src/orchestrator/graph_fanout.rs:388` |
| `OZONE_GRAPH_INDEX_MB` | `src/graph_index.rs:7` |
| `OZONE_GRAPH_ON_LINK` | `src/grpc/mod.rs:2032` |
| `OZONE_GRAPH_PORT` | `src/mcp_supervisor.rs:168` |
| `OZONE_HISTORY_WATCH` | `src/file_beacon.rs:196` |
| `OZONE_HISTORY_WATCH_EXT` | `src/file_beacon.rs:198` |
| `OZONE_HOST` | `assets/pipelines/general/blueprint_create/main.rs:56` |
| `OZONE_HOST_LOG` | `src/lib.rs:2095` |
| `OZONE_INGEST_PROJECT_ID` | `src/grpc/mod.rs:3836` |
| `OZONE_INGEST_WORKSPACE_ID` | `src/grpc/mod.rs:3830` |
| `OZONE_INTERNAL_TOKEN` | `assets/pipelines/general/blueprint_create/main.rs:62` |
| `OZONE_JUDGE_INJECT` | `src/orchestrator/adapters.rs:66` |
| `OZONE_JURISDICTION_CHECK` | `assets/pipelines/general/prompt/main.rs:330` |
| `OZONE_JURISDICTION_FORCE_SYNC` | `src/lib.rs:606` |
| `OZONE_KEYWORD_BACKENDS` | `src/keyword_program.rs:770` |
| `OZONE_KEYWORD_HITS` | `src/keyword_program.rs:254` |
| `OZONE_KEYWORD_HOUSEKEEPING_SECS` | `src/orchestrator/keyword_loops.rs:24` |
| `OZONE_KEYWORD_IGNORE_EXPANSION` | `src/keyword_program.rs:225` |
| `OZONE_KEYWORD_REQUIRE_VALIDATED` | `src/keyword_program.rs:216` |
| `OZONE_KEYWORD_SETTLE` | `src/orchestrator/keyword_loops.rs:80` |
| `OZONE_KEYWORD_SETTLE_IDLE_SECS` | `src/orchestrator/keyword_loops.rs:69` |
| `OZONE_KEYWORD_STOPLIST` | `src/orchestrator/request_terms.rs:20` |
| `OZONE_LEGAL_REVIEW` | `src/orchestrator/jurisdiction/legal_review.rs:21` |
| `OZONE_LEGAL_REVIEW_DAYS` | `src/orchestrator/jurisdiction/legal_review.rs:8` |
| `OZONE_LIMITER_DEADLINE_SECS` | `assets/pipelines/general/prompt/main.rs:659` |
| `OZONE_LIMITER_DIR` | `assets/pipelines/general/prompt/main.rs:655` |
| `OZONE_LINK_GUARD` | `src/link_guard.rs:7` |
| `OZONE_LINK_ROOTS` | `src/grpc/mod.rs:5210` |
| `OZONE_LLAMA_SERVER_URL` | `assets/pipelines/general/prompt/main.rs:1714` |
| `OZONE_LOCAL_MAX_SECS` | `assets/pipelines/general/prompt/main.rs:73` |
| `OZONE_LOCAL_MODEL_PATH` | `assets/pipelines/general/prompt/main.rs:2245` |
| `OZONE_MCP_DAILY_LIMIT` | `src/mcp.rs:413` |
| `OZONE_MCP_REQUIRE_INTERNAL` | `src/mcp.rs:678` |
| `OZONE_MESH_PORT` | `src/mcp_supervisor.rs:131` |
| `OZONE_META_HEARTBEAT_SECS` | `src/orchestrator/ripple_class.rs:184` |
| `OZONE_META_MIN_GAP_SECS` | `src/orchestrator/ripple_class.rs:188` |
| `OZONE_METHOD_GRAPH` | `src/orchestrator/method_graph.rs:19` |
| `OZONE_MIN_AVAIL_MB` | `src/lib.rs:1580` |
| `OZONE_MODALITY_STEPS` | `src/orchestrator/specialist_readers.rs:115` |
| `OZONE_MODEL_NAME` | `src/usage_limits.rs:346` |
| `OZONE_MODEL_OVERRIDE_JSON` | `assets/pipelines/general/prompt/main.rs:400` |
| `OZONE_MODEL_TYPE` | `assets/pipelines/general/prompt/main.rs:2240` |
| `OZONE_OFFER_REVIEW` | `src/orchestrator/offer_review.rs:11` |
| `OZONE_OPENROUTER_RPM` | `assets/pipelines/general/prompt/main.rs:663` |
| `OZONE_OPT_BACKGROUND_I_LOOP` | `src/config/mod.rs:149` |
| `OZONE_OPT_CONCURRENT_VOTES` | `src/config/mod.rs:152` |
| `OZONE_OPT_PROFILE` | `src/config/mod.rs:146` |
| `OZONE_OPT_VOTE_REASONING` | `src/config/mod.rs:147` |
| `OZONE_ORIGIN` | `assets/pipelines/general/blueprint_create/main.rs:62` |
| `OZONE_P2P_BRIDGE_PORT` | `src/mcp_supervisor.rs:143` |
| `OZONE_PAIRING_HOST` | `src/pairing.rs:192` |
| `OZONE_PARENT_SPAN` | `assets/pipelines/general/prompt/main.rs:1912` |
| `OZONE_PEER_DIALOGUE` | `src/network/mod.rs:1414` |
| `OZONE_PIPELINES_INDEX` | `src/grpc/mod.rs:5662` |
| `OZONE_PIPELINES_PATH` | `src/grpc/mod.rs:5754` |
| `OZONE_PIPELINE_CALL_TOKEN` | `assets/pipelines/shared/ozone_serve.rs:75` |
| `OZONE_PIPELINE_CRED_DIR` | `assets/pipelines/shared/ozone_serve.rs:241` |
| `OZONE_PIPELINE_SERVING` | `assets/pipelines/modalities/text/tests/contract.rs:138` |
| `OZONE_PIPELINE_TIMEOUT_SECS` | `assets/pipelines/general/prompt/main.rs:40` |
| `OZONE_PIPELINE_TOKEN` | `assets/pipelines/shared/ozone_serve.rs:296` |
| `OZONE_PRESENCE_TTL_MS` | `src/grpc/mod.rs:8701` |
| `OZONE_PRIVACY_WINDOW_SECS` | `src/privacy.rs:36` |
| `OZONE_PROBE_FREE_MODELS` | `src/lib.rs:1169` |
| `OZONE_PROMPT_DIRECT` | `assets/pipelines/general/prompt/main.rs:399` |
| `OZONE_PROMPT_FIRST_TOKEN_SECS` | `assets/pipelines/general/prompt/main.rs:1081` |
| `OZONE_PROMPT_IDLE_SECS` | `assets/pipelines/general/prompt/main.rs:1081` |
| `OZONE_PROMPT_LANGUAGE_HANDLING` | `src/config/mod.rs:1175` |
| `OZONE_PROMPT_MAX_SECS` | `assets/pipelines/general/prompt/main.rs:1081` |
| `OZONE_PROMPT_PIPELINE` | `assets/pipelines/modalities/3D/main.rs:1421` |
| `OZONE_PROMPT_PIPELINE_PATH` | `assets/pipelines/modalities/3D/main.rs:1421` |
| `OZONE_PROMPT_STREAM` | `assets/pipelines/general/prompt/main.rs:1074` |
| `OZONE_PROMPT_TIMEOUT_SECS` | `assets/pipelines/general/prompt/main.rs:891` |
| `OZONE_PROPOSAL_COOLDOWN_SECS` | `src/consciousness/proposals.rs:128` |
| `OZONE_PROTEOMICS_PORT` | `src/mcp_supervisor.rs:129` |
| `OZONE_PROVEN_FIRST` | `assets/pipelines/general/prompt/main.rs:532` |
| `OZONE_PROVEN_RECENT_DAYS` | `assets/pipelines/general/prompt/main.rs:603` |
| `OZONE_PURGE_ORPHAN_GLOBALS` | `src/zsei/storage.rs:338` |
| `OZONE_READING_WINDOW` | `assets/pipelines/modalities/code/main.rs:435` |
| `OZONE_REFINEMENT_ACTION` | `src/orchestrator/meta_loop.rs:250` |
| `OZONE_REFINEMENT_RETIRE` | `src/orchestrator/meta_loop.rs:247` |
| `OZONE_REGION_IP_LOOKUP` | `src/hardware_region.rs:172` |
| `OZONE_RELEVANCE_POLICY` | `assets/pipelines/modalities/code/main.rs:1387` |
| `OZONE_REPLY_LANGUAGE` | `src/config/mod.rs:1174` |
| `OZONE_REQUIRE_SESSION` | `src/grpc/mod.rs:639` |
| `OZONE_RE_PORT` | `src/mcp_supervisor.rs:118` |
| `OZONE_ROBLOX_PORT` | `src/mcp_supervisor.rs:159` |
| `OZONE_SEARCH_DEFAULT` | `src/zsei/search.rs:15` |
| `OZONE_SECURITY_PORT` | `src/mcp_supervisor.rs:106` |
| `OZONE_SOURCE_PATH` | `assets/pipelines/modalities/text/main.rs:2453` |
| `OZONE_SPAN_OUT_MAX_FETCH` | `src/orchestrator/span_out.rs:101` |
| `OZONE_SPAN_OUT_SCORE_FLOOR` | `src/orchestrator/span_out.rs:94` |
| `OZONE_SPSS_CELL_FLOOR` | `assets/pipelines/general/spss/main.rs:169` |
| `OZONE_SUPERVISED` | `src/mcp_supervisor.rs:432` |
| `OZONE_TASKS_PATH` | `assets/pipelines/general/task_manager/main.rs:794` |
| `OZONE_TASK_PATH` | `assets/pipelines/consciousness/reflection/main.rs:55` |
| `OZONE_TERMINAL_PORT` | `src/mcp_supervisor.rs:101` |
| `OZONE_TEXT_ENTITY_TRAVERSAL` | `assets/pipelines/modalities/text/main.rs:5480` |
| `OZONE_TEXT_GRAMMAR_EDGE_VOTES` | `assets/pipelines/modalities/text/main.rs:6992` |
| `OZONE_TEXT_TOPIC_TRAVERSAL` | `assets/pipelines/modalities/text/main.rs:5527` |
| `OZONE_THREED_PORT` | `src/mcp_supervisor.rs:116` |
| `OZONE_TOOLS_DIR` | `src/mcp_supervisor.rs:196` |
| `OZONE_TOOL_CREATION` | `src/orchestrator/tool_creation.rs:28` |
| `OZONE_TOOL_ROUTING` | `src/orchestrator/mod.rs:97` |
| `OZONE_TOOL_ROUTING_REQUIRE_GATE` | `src/orchestrator/tool_routing.rs:64` |
| `OZONE_TRACE_ID` | `assets/pipelines/general/blueprint_create/main.rs:62` |
| `OZONE_UI_BASE_URL` | `src/consciousness/proposals.rs:230` |
| `OZONE_VALIDATION_STRENGTH` | `src/config/mod.rs:281` |
| `OZONE_VAULT_UNLOCK_SECS` | `src/vault.rs:11` |
| `OZONE_VISUAL_PORT` | `src/mcp_supervisor.rs:102` |
| `OZONE_VOICE_API_ENDPOINT` | `assets/pipelines/general/voice/main.rs:498` |
| `OZONE_VOICE_API_KEY` | `assets/pipelines/general/voice/main.rs:499` |
| `OZONE_VOICE_ASR_LEXICON` | `assets/pipelines/general/voice/main.rs:623` |
| `OZONE_VOICE_ASR_LM` | `assets/pipelines/general/voice/main.rs:623` |
| `OZONE_VOICE_ASR_MODEL` | `assets/pipelines/general/voice/main.rs:623` |
| `OZONE_VOICE_BACKEND` | `assets/pipelines/general/voice/main.rs:495` |
| `OZONE_VOICE_CPP_PATH` | `assets/pipelines/general/voice/main.rs:497` |
| `OZONE_VOICE_ENGINE` | `assets/pipelines/general/voice/main.rs:266` |
| `OZONE_VOICE_FFMPEG` | `assets/pipelines/general/voice/main.rs:501` |
| `OZONE_VOICE_LANGUAGE` | `assets/pipelines/general/voice/main.rs:277` |
| `OZONE_VOICE_MODEL_PATH` | `assets/pipelines/general/voice/main.rs:496` |
| `OZONE_VOICE_PATH` | `assets/pipelines/general/voice/main.rs:154` |
| `OZONE_VOICE_PIPER_MODEL` | `assets/pipelines/general/voice/main.rs:769` |
| `OZONE_VOICE_PIPER_PATH` | `assets/pipelines/general/voice/main.rs:783` |
| `OZONE_VOICE_RENDERER` | `assets/pipelines/general/voice/main.rs:289` |
| `OZONE_VOICE_SOURCES` | `src/config/mod.rs:1301` |
| `OZONE_VOICE_SPEAK_CHAT` | `src/config/mod.rs:1302` |
| `OZONE_WATCHDOG_HARD_SECS` | `src/agent_requests.rs:244` |
| `OZONE_WEB_PORT` | `src/mcp_supervisor.rs:103` |
| `OZONE_WEB_SEARCH_API_KEY_ENV` | `assets/pipelines/general/web_search/main.rs:167` |
| `OZONE_WEB_SEARCH_ENABLED` | `assets/pipelines/general/web_search/main.rs:163` |
| `OZONE_WEB_SEARCH_ENDPOINT` | `assets/pipelines/general/web_search/main.rs:165` |
| `OZONE_WEB_SEARCH_PROVIDER` | `assets/pipelines/general/web_search/main.rs:78` |
| `OZONE_WIRE_PROTOCOL` | `assets/pipelines/general/prompt/main.rs:2254` |
| `OZONE_ZOOM_CLIENT_ID` | `src/mcp_supervisor.rs:332` |
| `OZONE_ZOOM_CLIENT_SECRET` | `src/mcp_supervisor.rs:333` |
| `OZONE_ZOOM_PORT` | `src/mcp_supervisor.rs:122` |
| `OZONE_ZSEI_DATA_DIR` | `assets/pipelines/general/blueprint_create/main.rs:93` |
| `OZONE_ZSEI_PATH` | `assets/pipelines/general/file_link/main.rs:1135` |
| `OZONE_ZSEI_REQUIRE_SESSION` | `assets/pipelines/general/workspace_tab/main.rs:307` |
