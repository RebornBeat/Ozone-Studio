# Functions removed and defined nowhere now — 314 in 88 files

Generated from git by tools/state_capture/dropped_functions.py. A renamed function appears here too: that is a verdict to record, not a reason to skip it.
Verdicts are added under each line as they are judged.
Verdict per line: RESTORE (nominator / kept superseded), REPLACED BY <name>, or REMOVED BY OPERATOR ORDER (cite it). 
Removed RULES inside functions that still exist are not detected by this list; they are the second half of the review.

## assets/pipelines/general/auth/main.rs (2)
- `create_session` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): random 32-byte session token, 24 h expiry. TODAY: host pairing and auth own sessions (device approval). REPLACED BY host; expiry handled in `src/auth`.
- `invalidate_session` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): logout of one token. TODAY: host auth; whether a single session can be revoked from the UI is NOT CHECKED.

## assets/pipelines/general/blueprint_create/main.rs (1)
- `gen_id` — removed by 36a1608 2026-09-13 Full end-to-end success — the first complete orchestration run this entire session.
  - VERDICT 2026-12-13 (read in full): STUB ids for Create / Update / Delete / Clone with a version number. INTENT: blueprints are created, versioned, cloned, deleted. TODAY: the pipeline has all four actions.

## assets/pipelines/general/blueprint_search/main.rs (4)
- `rebuild_indices` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): keyword and category index over blueprints. REPLACED BY host graph / keyword search.
- `search_by_signature` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): find a blueprint by its input types and output type. INTENT: plan reuse by what goes in and out. GAP: no signature search found; graph form: typed input / output edges on the blueprint node.
- `search_keywords` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): rank blueprints by number of keyword hits. REPLACED BY host keyword search.
- `get_popular` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): most used blueprints by use_count. Observed use is stored in the types; a listing by it is NOT CHECKED.

## assets/pipelines/general/browser_navigation/main.rs (6)
- `start_virtual_display` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): start an Xvfb display for a headful browser. TODAY: browser work goes through the browser MCP tools; a virtual display is NOT FOUND there (not checked in full).
- `start_vnc` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): expose the display over VNC so a person can watch or take over. CAPTURE: hand the live browser to the user (also in the intake, set-up wizard and browser farm). NOTE: the old call set no password; a rebuilt one must require it and bind locally.
- `stop_virtual_display` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): stop VNC and display. Goes with the two above.
- `generate_navigation_script` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): visit a page, wait for an element, extract whole text, links, images. REPLACED BY the browser tools. NOT RESTORED: it also disguised automation from websites (hid the webdriver flag, faked the user agent): that is detection evasion and stays out.
- `run_puppeteer_script` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): run the script, take its JSON. REPLACED BY the browser tools.
- `build_semantic_snapshot` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): summary, concepts, keywords, links, images of a page, by word counts. TODAY: page text is graphed like any text; a page's links and images as graph edges is NOT CHECKED.

## assets/pipelines/general/code_analysis/main.rs (18)
- `call_zsei_query` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY the host graph store (it wrote and searched a private JSON index)
  - IN FULL: GetContainer, keyword Search, GetProjectFiles, SearchWithCode (matching containers WITH their code, for reuse comparison). Store: REPLACED BY the host graph store. CAPTURE: "find earlier code about X and show it" has no action in the code pipeline; it must be graph search from the host (not verified live).
- `call_zsei_write` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY the host graph store
  - IN FULL: REPLACED BY the host graph store.
- `update_code_index` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY the host graph store and keyword index
  - IN FULL: a private keyword index per file (keywords, path, language). REPLACED BY host keyword index (not verified live for code).
- `collect_calls_recursive` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY the native parsers for Rust, Python, JavaScript / TypeScript (code `rustsyn`, `pysyn`, `jsflow`). GAP for Go / Java / Kotlin (measured on real files): Java 0 functions and 0 imports, Kotlin nothing at all, Go functions found but 0 imports.
  - IN FULL: walks a syntax tree for call nodes (Rust calls and macros, Python, JS/TS `new`, Go, any "call" node), unique names. TODAY: native for Rust/Python/JS. CAPTURE: macro and constructor calls count as calls: not verified in the native parsers.
- `extract_call_name` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY the native parsers for Rust, Python, JavaScript / TypeScript (code `rustsyn`, `pysyn`, `jsflow`). GAP for Go / Java / Kotlin (measured on real files): Java 0 functions and 0 imports, Kotlin nothing at all, Go functions found but 0 imports.
  - IN FULL: last segment of a method or path call. TODAY: same rule in `pysyn` ("last segment of dotted chains").
- `fallback_extract_calls` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY the native parsers for Rust, Python, JavaScript / TypeScript (code `rustsyn`, `pysyn`, `jsflow`). GAP for Go / Java / Kotlin (measured on real files): Java 0 functions and 0 imports, Kotlin nothing at all, Go functions found but 0 imports.
  - IN FULL: regex calls for languages with no parser, with a keyword skip list. CAPTURE: the fallback for unparsed languages (nominator); today unparsed languages get no calls.
- `extract_function_body` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY the native parsers for Rust, Python, JavaScript / TypeScript (code `rustsyn`, `pysyn`, `jsflow`)
  - IN FULL: the lines of one function. TODAY: parsers carry start and end lines; graph editing cuts by start line only.
- `compute_similarity` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY `SimilarityNeighbours` (nominates) and the judged code edges
  - IN FULL: four signals weighted: identifier overlap, function/class counts, shared lines, shared imports. TODAY: token 3-shingles nominate and a judge decides. CAPTURE: shared imports and shared lines are not nominators any more; register as extra nominators (no weights).
- `count_structures` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY the native parsers for Rust, Python, JavaScript / TypeScript (code `rustsyn`, `pysyn`, `jsflow`)
  - IN FULL: counts of functions and of struct/class/impl/interface/trait. TODAY: parsed lists per file for Rust/Python/JS. GAP: interface/trait counts for Go/Java/Kotlin.
- `compute_reverse_dependencies` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY `ComputeReverseDependencies` and the cross-file call layer
  - IN FULL: who depends on this file, by import strings. REPLACED BY `ComputeReverseDependencies`.
- `check_file_references` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY module-path resolution in the cross-file layer
  - IN FULL: does this file mention that module (use/from/import/require). REPLACED BY module-path resolution. CAPTURE: resolution covers parsed imports only; a file in an unparsed language is not reached.
- `parse_structure` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY the native parsers for Rust, Python, JavaScript / TypeScript (code `rustsyn`, `pysyn`, `jsflow`). GAP for Go / Java / Kotlin (measured on real files): Java 0 functions and 0 imports, Kotlin nothing at all, Go functions found but 0 imports.
  - IN FULL: functions with params, return type, lines, async, public, calls; classes with parent, lines (methods/properties/implements left empty even then). TODAY: native for Rust/Python/JS. GAP: Go imports, Java, Kotlin (measured). CAPTURE: class members (methods, properties, implements) were always intended.
- `extract_params` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY the native parsers for Rust, Python, JavaScript / TypeScript (code `rustsyn`, `pysyn`, `jsflow`). GAP for Go / Java / Kotlin (measured on real files): Java 0 functions and 0 imports, Kotlin nothing at all, Go functions found but 0 imports.
  - IN FULL: parameters of one signature line. TODAY: native, multi-line, for Rust/Python/JS.
- `extract_return_type` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY the native parsers for Rust, Python, JavaScript / TypeScript (code `rustsyn`, `pysyn`, `jsflow`). GAP for Go / Java / Kotlin (measured on real files): Java 0 functions and 0 imports, Kotlin nothing at all, Go functions found but 0 imports.
  - IN FULL: Rust and TypeScript return types. TODAY: native for Rust/Python; TypeScript NOT CHECKED.
- `extract_parent_class` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY the native parsers for Rust, Python, JavaScript / TypeScript (code `rustsyn`, `pysyn`, `jsflow`). GAP for Go / Java / Kotlin (measured on real files): Java 0 functions and 0 imports, Kotlin nothing at all, Go functions found but 0 imports.
  - IN FULL: `extends` or Python base class. TODAY: NOT CHECKED in the native parsers; keep on the capture list (inheritance edges on the graph).
- `calculate_complexity` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: REPLACED BY the native parsers for Rust, Python, JavaScript / TypeScript (code `rustsyn`, `pysyn`, `jsflow`) (complexity per function). GAP for Go / Java / Kotlin (measured on real files): Java 0 functions and 0 imports, Kotlin nothing at all, Go functions found but 0 imports.
  - IN FULL: cyclomatic, cognitive, code lines, comment lines, comment ratio, nesting depth, function count, class count, dependency count. TODAY: cyclomatic per function and a simplified cognitive measure. GAP: comment lines, comment ratio, per-file totals (functions, classes, dependencies).
- `extract_keywords` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: NOT CHECKED: it tagged concepts (async, …) by word lists; confirm what names concepts now
  - IN FULL: 13 concept topics (async, testing, networking, database, cryptography, serialization, error handling, logging, ui, api, auth, file io, concurrency) by substring, plus capitalised identifiers. TODAY: not confirmed to exist. CAPTURE: as NOMINATORS for a judged topic call, the topic list as graph data.
- `parse_build_output` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13: CHECK: `build_log.rs` exists in the code crate; behaviour not compared
  - IN FULL: errors with code, file, line, column and suggestion; warnings; Rust, TypeScript and generic. TODAY: `ParseBuildLog` run on this host build log: warnings with file/line/column read correctly; see the next line for errors. GAP to confirm: the `suggestion` field.

## assets/pipelines/general/consensus/main.rs (3)
- `gen_id` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): ids for a proposal store that records votes and never applies them. TODAY: CURRENT pipeline logic. Graph native: proposals and votes as nodes (flat file today).
- `ok` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): output builders of the same store. Same verdict.
- `propose` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): one open proposal per item; votes are evidence only. Same verdict.

## assets/pipelines/general/context_aggregation/main.rs (1)
- `call_zsei_query` — removed by 84f064e 2026-09-13 Graph and AMT persistence
  - VERDICT 2026-12-13 (read in full): read a container, or a project with its file and URL references, from flat files. REPLACED BY the host graph store.

## assets/pipelines/general/context_viewer/main.rs (9)
- `storage_dir` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): flat indexes of task graphs, cross-modal links and project tasks. TODAY: pipeline present or graph store; these indexes are what graph native replaces with edges.
- `load_task_graph_index` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): task to graph record. Same: an edge task -> graph.
- `save_task_graph_index` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): same.
- `load_cross_modal_index` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): cross-modal links. TODAY: host `cross_modal_index`.
- `save_cross_modal_index` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): same.
- `load_project_graph_index` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): project to tasks. An edge on the graph.
- `save_project_graph_index` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): same.
- `modality_to_pipeline_id` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): 26 modality names to pipeline ids, unknown = text. CAPTURE: a silent default to text for an unknown modality must not return; the map belongs in the registry.
- `rt_block_on_execute` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): serve-mode plumbing; no capability.

## assets/pipelines/general/device_register/main.rs (4)
- `gen_id` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): device registry ids. TODAY: CURRENT registry logic.
- `store_path` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): registry file. Graph native: devices as nodes.
- `machine_key` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): identify this machine from machine-id or hostname, never invented. Kept.
- `mark_current` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): register, unregister, list, current, primary, rename. All present.

## assets/pipelines/general/external_reference/main.rs (4)
- `get_all` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): a project's file and URL references. Graph native: reference nodes on the project.
- `refresh` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): recheck a reference; URLs were never checked. GAP: URL health check.
- `check_health` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): healthy / unhealthy counts with names. Same store; URL part unchecked.
- `add_reference` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): add a reference; URLs ASSUMED healthy: that assumption must not return (unknown until checked).

## assets/pipelines/general/integrity_check/main.rs (1)
- `check_container` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): a container exists, parses, has a version, and matches its stored hash. GAP: no check by this name in the host; graph native: verify nodes and content hashes in the store. CANDIDATE TO BUILD.

## assets/pipelines/general/methodology_fetch/main.rs (2)
- `rebuild_indices` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): keyword and category index. REPLACED BY host methodology search.
- `search_keywords` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): ranked keyword match. REPLACED BY host search.

## assets/pipelines/general/package_link/main.rs (1)
- `gen_id` — removed by a42641c 2026-09-16 living-graph
  - VERDICT 2026-12-13 (read in full): STUB ScanProject answered a fixed "react 18.0.0". TODAY: real manifest parsing (REPLACED).

## assets/pipelines/general/package_relationship/main.rs (2)
- `all_refs` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): read every project's package links from JSON files. TODAY: kept in the pipeline's store; graph native: package and project nodes with UsedBy edges (not yet on the graph).
- `none_out` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): empty output builder; dependencies, dependents, conflicts, relationship graph of packages. The pipeline that used it is current code; its flat store should move to the graph.

## assets/pipelines/general/pipeline_creation/main.rs (1)
- `gen_id` — removed by 6f0f1a9 2026-11-26 CC: remove deprecated pipeline 15 PipelineCreation (operator; stub nothing used) with full feature capture + supersession map; full
  - VERDICT 2026-12-13 (read in full): STUB Create / Validate / Test / ListTemplates (Rust, Python, TypeScript). INTENT: pipelines can be created, validated, test-run, from templates. TODAY: host tool creation exists for tools; a pipeline create-validate-test action is NOT FOUND. GAP (operator doctrine: missing tool or pipeline is created on identified need).

## assets/pipelines/general/reordering/main.rs (1)
- `usage_order` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): order containers by access frequency, hotness, last access; relevance by embedding; computed, not written back. GAP: no action in the host orders containers. Graph native: ordering over the store by observed use. CANDIDATE TO BUILD.

## assets/pipelines/general/sync/main.rs (8)
- `get_actual_peer_count` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): connected peers from a status file. TODAY: CURRENT logic of the removed pipeline; host P2P owns peers.
- `get_p2p_config_path` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): path helper; no capability.
- `load_peer_id` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): read the host's real peer id, never invent one. Rule to keep.
- `load_sync_state` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): sync state (syncing, last time, pending up / down, progress). Host owns sync now; a visible pending list and progress is NOT CHECKED.
- `load_p2p_state` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): genesis flag, bootstrap nodes, peers, sync mode. Host owns this.
- `save_p2p_state` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): same.
- `load_or_generate_peer_id` — removed by 134ba97 2026-11-07 WIP CAPTURE — CC's Nov 1-7 edit set preserved in git (203 files; documented in docs/EDIT_CAPTURE_2026-11-07.md): capability closure
  - VERDICT 2026-12-13 (read in full): INVENTED a second peer id. Correctly removed; must not return.
- `generate_random_id` — removed by 134ba97 2026-11-07 WIP CAPTURE — CC's Nov 1-7 edit set preserved in git (203 files; documented in docs/EDIT_CAPTURE_2026-11-07.md): capability closure
  - VERDICT 2026-12-13 (read in full): clock-based id for the above. Removed with it.

## assets/pipelines/general/text_analysis/main.rs (15)
- `call_zsei_query` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): flat keyword search over documents. REPLACED BY host graph store.
- `call_zsei_write` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): flat write. REPLACED BY host graph store.
- `update_text_index` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): keywords, word count, language per document. REPLACED BY host keyword index; word count and language on the document node NOT CHECKED.
- `normalize_text` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): unicode spaces, zero-width characters, line endings, repeated spaces and blank lines. TODAY: `readability.rs` handles zero-width and whitespace.
- `count_sentences` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): count of . ! ?. TODAY: sentence extraction.
- `detect_methodology_hints` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): nominate 8 methodology families from words, with invented ids. REPLACED BY graph-first methodology gather; word lists as NOMINATORS belong in the graph, never fixed ids.
- `chunk_text_semantic` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): caller-sized paragraph / sentence chunks with overlap. Same ask as the text modality one: a caller-chosen chunk size keeping paragraphs.
- `chunk_text_simple` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): fixed-size chunks (it cut inside multi-byte characters). Superseded.
- `get_overlap_text` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): overlap tail. Superseded.
- `split_into_sentences` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): rule splitter. Superseded by model sentence extraction.
- `calculate_stats` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): words, sentences, paragraphs, characters, average sentence and word length. TODAY: `readability.rs`.
- `calculate_readability` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): Flesch ease and grade, Gunning fog, ARI. TODAY: `readability.rs`.
- `extract_keywords` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): frequency-ranked words with a stop list and scores. TODAY: keyword pipeline; scores and stop lists removed by doctrine.
- `extract_basic_entities` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): EMAIL, URL, DATE, PHONE and multi-capital names by pattern, with positions. GAP: today's entity types have no EMAIL / URL / PHONE and no pattern nominator. RESTORE as nominators with positions.
- `detect_topics` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): 10 topics by word lists. REPLACED BY model topics; the lists, if wanted, are graph data.

## assets/pipelines/general/theme_loader/main.rs (6)
- `get_pipelines_path` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): path helper.
- `get_pipeline_folder_name` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): id to folder; legacy.
- `load_pipeline_ui_schema` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): a pipeline's own UI schema.json. INTENT: each pipeline ships its UI; TODAY: host / UI component viewers (NOT CHECKED per pipeline).
- `load_pipeline_ui_component` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): a pipeline's own component.js loaded at run time. Same intent (native viewers per modality, intake).
- `list_pipeline_uis` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): list which pipelines have a UI. Graph native: a UI edge on the pipeline node.
- `get_builtin_themes` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): themes (home dashboard, code editor) with required pipelines and tabs. INTENT: the shell is assembled from a theme; whether themes exist today is NOT CHECKED.

## assets/pipelines/general/traversal_ml/main.rs (1)
- `traverse_semantic` — removed by d7127c1 2026-11-08 THE KEYWORD PROGRAM — CC's Nov 7–8 arc captured in full at takeover (ZCode, after CC's weekly limit hit 1:04 PM mid-verification)
  - VERDICT 2026-12-13 (read in full): containers similar to a start one by keyword overlap (embeddings intended). TODAY: host search and span-out; the pipeline remains.

## assets/pipelines/general/voice/avb.rs (1)
- `word_units` — removed by f5e15af 2026-11-17 CC: native graphed Lexicon (shards, Lexeme containers on hit, hits, new captures, routes); voice front-end consumes it; planner use
  - VERDICT 2026-12-13 (read in full): letter-to-sound rules. REMOVED BY OPERATOR ORDER (no letter-to-sound; missing words stay out).

## assets/pipelines/general/voice/main.rs (2)
- `load_lexicon_dir` — removed by 611e98b 2026-11-23 CC: offline lexicon option removed; voice_render through Ozone; lexicon CLI; native Lexicons for 9 languages imported (WikiPron) + 
  - VERDICT 2026-12-13 (read in full): read a Lexicon shard offline. TODAY: the graph Lexicon (flat to graph done).
- `speak_locally_spd` — removed by 1bb8dab 2026-11-17 CC: native voice — VoiceProfile graph, voice_profile_select call site #23 + confirmation, voice loop, owned AVB renderer with profi
  - VERDICT 2026-12-13 (read in full): speak via spd-say. REMOVED BY OPERATOR ORDER (voice is the native renderer; no spd-say).

## assets/pipelines/general/workspace_tab/ui/component.js (1)
- `ProjectChat` — removed by b4675ce 2026-10-18 Project-view layout fix: viewer owns the dominant middle region (flex 1 1 auto, internal scroll) — content no longer renders below 
  - VERDICT 2026-12-13 (read in full): chat scoped to one project, using its files and URLs as context. INTENT (operator: chat is a scoped graph entity). It sent a fixed token budget and user id 1: not to be restored as written.

## assets/pipelines/general/zero_shot_simulation/main.rs (7)
- `llm_configured` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): no paid models. Rule kept in the host.
- `call_prompt_pipeline` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): free models only, through the prompt pipeline. Rule kept.
- `load_methodology` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): read one. Host.
- `load_blueprint` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): read one. Host.
- `validate_with_llm` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): before running: can these methodologies do this task? (feasible, coverage, steps, missing, warnings, adjustments). An unreadable reply became feasible=true, coverage 0.8: that must not return. TODAY: capability-gap identification and branch coverage in the walk; a standalone feasibility check is NOT FOUND.
- `validate_blueprint_with_llm` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): is this blueprint complete and ordered? unreadable became valid=true. TODAY: rule-carry and branch-coverage checks in the walk.
- `basic_validation` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): keyword-overlap estimate without a model, with invented coverage numbers. Not to return.

## assets/pipelines/general/zsei_query/main.rs (5)
- `load_global_state` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): read a container from a binary tree file. REPLACED BY the host store.
- `load_child_ids` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): children from a binary index. REPLACED BY the host store.
- `load_local_state` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): metadata and context. Host.
- `query_by_type` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): children of a type. Host query; a by-type query is NOT CHECKED.
- `container_exists` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): Host.

## assets/pipelines/general/zsei_write/main.rs (8)
- `zsei_path` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): path helper.
- `ensure_dirs` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): layout. Host.
- `atomic_write` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): temp, fsync, rename, fsync directory. Ported to `src/zsei/storage.rs`. CAPTURE: `source_graph` saves without fsync.
- `save_global` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): Host.
- `save_local` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): Host.
- `container_exists` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): Host.
- `would_create_cycle` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): refuse a move that makes a container its own ancestor. REPLACED BY the store move, which walks up from the new parent and refuses a cycle (`src/zsei/query.rs`; my first note wrongly called this a gap).
- `generate_container_id` — removed by cd89ee6 2026-11-26 CC: superseded general pipelines DONE — ported then removed 1,2,3,4,11,13,16,18,20,24,25,26,27,28,29,33,34,38,55 + rows 35/36 (inde
  - VERDICT 2026-12-13 (read in full): clock ids. Host allocates.

## assets/pipelines/modalities/3D/main.rs (7)
- `mean_rgb` — removed by 7f425bc 2026-12-12 ZCode 2026-12-12 — BUILD 2c part 1 reviewed: the static review that 94a5c74 never had. One read-through by this agent and three ind
  - VERDICT 2026-12-13: REPLACED BY the all-texel map statistics in 3D `main.rs` (linear light, sRGB decoded); the old one averaged stored values
  - IN FULL: mean stored colour. TODAY: covered.
- `mean_channel` — removed by 7f425bc 2026-12-12 ZCode 2026-12-12 — BUILD 2c part 1 reviewed: the static review that 94a5c74 never had. One read-through by this agent and three ind
  - VERDICT 2026-12-13: REPLACED BY the same statistics (glTF channel convention: roughness green, metallicity blue)
  - IN FULL: mean of one channel. TODAY: covered.
- `mean_luminance` — removed by 7f425bc 2026-12-12 ZCode 2026-12-12 — BUILD 2c part 1 reviewed: the static review that 94a5c74 never had. One read-through by this agent and three ind
  - VERDICT 2026-12-13: REPLACED BY the same statistics (linear albedo and emission means)
  - IN FULL: Rec. 709 luminance of a map. TODAY: covered; old one did not linearise sRGB.
- `normal_stats` — removed by 7f425bc 2026-12-12 ZCode 2026-12-12 — BUILD 2c part 1 reviewed: the static review that 94a5c74 never had. One read-through by this agent and three ind
  - VERDICT 2026-12-13: REPLACED BY the same statistics (unit normals, share within 15° of flat)
  - IN FULL: mean unit normal, texel count, share within 15 degrees of flat. TODAY: in the map statistics (read).
- `analyze_3d_scene` — removed by dd61376 2026-04-05 Add CAD Modality
  - VERDICT 2026-12-13 (redone in full): INTENT: objects, meshes, rigs, animations, simulations, materials, lights, cameras, constraints, duration; depth and include_* options. Run on Duck.glb through `AnalyzeScene`: objects, meshes, materials delivered. GAP: camera parameters (the file declares one), material values; lights, rigs, animations, simulations, constraints UNPROVEN (this file has none: need a rigged, animated, lit file).
- `extract_component` — removed by dd61376 2026-04-05 Add CAD Modality
  - VERDICT 2026-12-13 (redone in full): INTENT: take one named component out of a scene (Mesh, Rig, Animation, SimulationCache, Material, Light, Camera, Constraint, …). GAP: no `ExtractComponent` action exists. On the graph this is selecting a node and its subgraph and rendering it.
- `test_analyze_3d_scene` — removed by dd61376 2026-04-05 Add CAD Modality
  - VERDICT 2026-12-13 (redone in full): INTENT as above. RESTORED in tools/calibration/restored_intent_checks.py on a real file.

## assets/pipelines/modalities/CAD/main.rs (1)
- `parameters_of` — removed by 94a5c74 2026-12-06 ZCode 2026-12-06 — BUILD 2c part 1 (step 1, third part): six echo arms made real — EDITED, not compiled, not tested, and NOT static
  - VERDICT 2026-12-13: REPLACED BY `feature_parameters` (CAD `main.rs`), same body
  - IN FULL: a feature node's parameters, else parsed from its text at two decimals. TODAY: `feature_parameters`, identical.

## assets/pipelines/modalities/audio/main.rs (2)
- `test_analyze_audio` — removed by c5af961 2026-10-31 fix: Option<&Value> clone
  - VERDICT 2026-12-13 (redone in full): INTENT: transcript, speaker separation, events from one call. RESTORED on a real 120 s recording: only measurements and activity segments delivered. GAP: transcript, speakers, events (the pipeline names the model tool to call; the chain through Ozone is not yet exercised).
- `test_transcribe` — removed by c5af961 2026-10-31 fix: Option<&Value> clone
  - VERDICT 2026-12-13 (redone in full): INTENT: transcript with word times and speaker labels. RESTORED: nothing of it delivered by the pipeline. GAP: wire the transcription tool we have, or the native voice alignment, into this arm.

## assets/pipelines/modalities/chemistry/main.rs (1)
- `test_analyze_reaction` — removed by c5af961 2026-10-31 fix: Option<&Value> clone
  - VERDICT 2026-12-13 (redone in full): INTENT: balance, mechanism, thermodynamics. RESTORED: only "not balanced" delivered. GAP: a balanced equation (integer linear algebra, native, no model needed); mechanism and thermodynamics need data or a tool.

## assets/pipelines/modalities/hyperspectral/main.rs (1)
- `quac_gains_offsets` — removed by 2ddf56a 2026-12-12 Modality Testing Prep
  - VERDICT 2026-12-13: REPLACED BY QUAC rebuilt to Bernstein 2012 Eqs. 2–3 (needs a reference library the crate does not ship: CAPABILITY GAP, data)
  - IN FULL: library-free QUAC: brightest tenth as endmember candidates, darkest pixel as shade, the published 0.19 mean-reflectance assumption, per-band gain and offset with named failures. TODAY: the rebuilt QUAC refuses without a reference library this crate does not ship, so a user with no library has NO QUAC. CANDIDATE TO RESTORE as a stated, labelled approximation: operator decision.

## assets/pipelines/modalities/sound/main.rs (1)
- `compute_mfcc_simple` — removed by 2e44ea2 2026-11-23 CC: sound/audio engine revamp — native any-format decode, speech descriptors ported (parity), 110 helpers+Analyze real, 103 Describ
  - VERDICT 2026-12-13: REPLACED BY `shared/align.rs mfcc_frames` / the acoustics engine
  - IN FULL: 13 mel-band features for a sound (not true MFCCs: no transform step). TODAY: real mel-cepstral frames exist for speech alignment; whether the sound modality outputs them per event is NOT CHECKED.

## assets/pipelines/modalities/text/main.rs (17)
- `paragraphs_by_layout` — removed by 4dfeb2d 2026-12-01 CC: E3 corrected — real Path 3: dedicated process_chunk_path3 (sentences first with verbatim guard + gap coverage + re-ask, correct
  - VERDICT 2026-12-13: REPLACED BY Path 3: layout nominates, `text_paragraph_boundaries` proposes, a vote settles
  - IN FULL: blank-line paragraph spans with a carry across chunks (open paragraph, absolute start, tail), no model call. TODAY: Path 3 nominates from layout and confirms; CAPTURE: the cross-chunk carry contract must hold on the graph.
- `llm_execute` — removed by 12a0a5c 2026-11-15 CC: call sites named in the text pipeline (3 uncaptured sites now captured), registry §26 + drift test, related-blueprint step disp
  - VERDICT 2026-12-13: REPLACED BY `llm_execute_at` (every call named and captured)
  - IN FULL: token and call metering, a capture row per attempt, one bounded retry on error or empty. TODAY: `llm_execute_at` keeps all of it (read).
- `extract_with_retry` — removed by 4830c61 2026-09-19 merge_back_to_main graft logic
  - VERDICT 2026-12-13: REPLACED BY the retry chain around `extract_keywords_attempt` (empty or unusable results are asked again)
  - IN FULL: one retry for keywords / topics, then frequency-derived terms. TODAY: retry chain present; a deterministic frequency fallback is still described at the chain.
- `default_overlap_tokens` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13: REPLACED BY window-sized reading (no fixed 200-token overlap)
  - IN FULL: 200-token overlap. TODAY: none (`overlap_from_previous: 0` everywhere).
- `chunk_text_semantic` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13: REPLACED BY sentence-first reading and `fit_chunk_to_window`; NOT CHECKED: that no arm still needs caller-sized chunks
  - IN FULL: caller-sized chunks on paragraph, then sentence, boundaries with overlap; flags incomplete paragraphs. CAPTURE: a caller could ask for a chunk size and keep paragraphs whole; no action offers that now.
- `get_end_overlap` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13: REPLACED BY same (overlap no longer used)
  - IN FULL: overlap tail at a word boundary. TODAY: not needed without overlap.
- `resolve_overlap_llm` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13: REPLACED BY same (with no overlap there is no duplicate to assign)
  - IN FULL: model decides which chunk owns duplicated text. TODAY: no duplicates exist. CAPTURE: ownership of a sentence or section that crosses a boundary stays a graph question.
- `rule_based_overlap_fallback` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13: REPLACED BY same
  - IN FULL: last sentence end when the model fails. Superseded with the overlap.
- `chunk_text_with_llm_overlap` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13: REPLACED BY same
  - IN FULL: the two above joined, `preserve_paragraphs` as an input.
- `split_sentences` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13: REPLACED BY `extract_next_sentence` (model, verbatim guard). Note: `shared/source_graph.rs sentence_starts` is a second rule splitter (register 137)
  - IN FULL: sentences on . ! ?. TODAY: model sentence extraction; a second rule splitter exists in `source_graph` (register 137).
- `process_chunk` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13: REPLACED BY `process_chunk_path1` / `path2` / `path3` / `omex`
  - IN FULL: per chunk: cleaned text, keywords, entities, topics, grammar relationships, detected modalities with spans, a chunk graph. TODAY: the path1 / path2 / path3 / omex processors; each output NOT verified on a live model.
- `detect_modalities_in_chunk` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13: REPLACED BY `detect_modalities_ordered`
  - IN FULL: every modality present or referenced, with character spans and intent (describes / contains / references / mentions), plus true_text and unknown; list from the registry. It read only the first 4000 characters.
- `detect_modalities_stable` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13: REPLACED BY the exhaustion loop in `detect_modalities_ordered` (no 20-round cap)
  - IN FULL: repeat until 5 rounds in a row add nothing (cap 20). TODAY: the ordered exhaustion loop.
- `extract_structure` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13: REPLACED BY section events (`extract_next_section_event`) instead of a `#` regex
  - IN FULL: sections from # headings, has_title / abstract / toc, document type (Code / Email / Article / Prompt). TODAY: `DocumentStructure` is FILLED WITH CONSTANTS (no sections, all false, type Unknown) and one path states language "en". CANNED: absent should be said as absent, and the document node should derive these from the graph.
- `test_process_chunk` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13 (redone in full): INTENT: processing a chunk yields keywords. It used a mock model. GAP: not restored yet; needs a real model through the running host.
  - IN FULL: INTENT: a chunk yields keywords. Mock model. Open: restore against the running host.
- `chunk_text_simple` — removed by e2b0081 2026-04-23 Add remaining drafts and Implementation Guide /w unfinished notes
  - VERDICT 2026-12-13: REPLACED BY window-sized reading
  - IN FULL: fixed-size chunks on whitespace with overlap. Superseded.
- `normalize_text` — removed by e2b0081 2026-04-23 Add remaining drafts and Implementation Guide /w unfinished notes
  - VERDICT 2026-12-13: REPLACED BY `NormalizeWhitespace`; its optional chunking went with the chunkers above
  - IN FULL: collapse whitespace, count tokens, optional chunking. TODAY: `NormalizeWhitespace`; token count and chunking not offered there (NOT CHECKED).

## assets/pipelines/modalities/uidocument/src/lib.rs (2)
- `truncation_is_bounded_and_recorded` — removed by 759b077 2026-11-27 CC: uidocument — invented edge confidence numbers (1.0/0.8/0.5) removed (class -> basis), self-truncation to a host size limit that
  - VERDICT 2026-12-13 (read in full): test that a huge page's graph is cut to a cap and says so. Caps are against doctrine; CAPTURE: the replacement must take any size by chunking (see the grep note in the intake).
- `unimplemented_and_unknown_flavors_are_honest` — removed by c5af961 2026-10-31 fix: Option<&Value> clone
  - VERDICT 2026-12-13 (read in full): test: an unimplemented or unknown flavour fails and says so. RESTORE as a test with today's flavours.

## assets/pipelines/modalities/video/main.rs (1)
- `test_analyze_video` — removed by c5af961 2026-10-31 fix: Option<&Value> clone
  - VERDICT 2026-12-13 (redone in full): INTENT: scenes, objects, audio, keyframes. RESTORED on a real trailer: scenes 4, keyframes 11, audio delivered. GAP: objects (needs a detector model).

## shared/contracts/keyword_model.rs (1)
- `next_version` — removed by b785e0d 2026-11-08 CC FIFTH WAVE (edits only, uncompiled): continuous warm-started training (promotion gates serving only), keyword housekeeping + set
  - VERDICT 2026-12-13 (read in full): next model version per kind in the model registry. Model versioning; TODAY: see keyword model registry (not rechecked).

## src/bootstrap.rs (3)
- `create_zsei_root_containers` — removed by 36a1608 2026-09-13 Full end-to-end success — the first complete orchestration run this entire session.
  - VERDICT 2026-12-13 (read in full): structural roots (system, modalities, consciousness spheres, external, graph roots), never overwritten. TODAY: `src/bootstrap.rs` holds the root ids (read by grep). Note: it wrote integrity_score 1.0 and a zero content hash: invented integrity values must not return.
- `initialize_root_container` — removed by 3b7b147 2026-03-27 Update UI Store for Theme Handling
  - VERDICT 2026-12-13 (read in full): root container 0. Same.
- `initialize_consciousness_roots` — removed by 3b7b147 2026-03-27 Update UI Store for Theme Handling
  - VERDICT 2026-12-13 (read in full): directories per sphere (containers were TODO). TODAY: sphere root ids in bootstrap. Consciousness stores still flat files (§15).

## src/consciousness/assistant.rs (1)
- `no_followup_is_planned_for_an_assistant_made_followup` — removed by d4a365e 2026-12-12 CC 2026-12-12 — assistant follow-ups are ACTED ON; the planner keeps planning (reworks 27254d5, which suppressed it, on the operato
  - VERDICT 2026-12-13 (read in full): a follow-up never spawns a follow-up. TODAY: covered by `a_followup_for_a_followup_closes_the_chain`.

## src/consciousness/store.rs (1)
- `set_zsei` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13 (read in full): wire consciousness to the graph store for persistence. INTENT: consciousness persisted in the graph; whether it is wired today is NOT CHECKED (flat stores remain per §15).

## src/file_beacon.rs (1)
- `history_dir` — removed by 3f6dddc 2026-11-12 CC: native history store (src/history) — one chunked, de-duplicated, durable version store for files + containers; integrity and fi
  - VERDICT 2026-12-13 (read in full): beacon file history directory. REPLACED BY `src/history` (imports the legacy rows).

## src/grpc/mod.rs (2)
- `read_json_array_names` — removed by 113bf0b 2026-11-10 CC: marketplace decisions — coalesced publish (one push per drained batch), auto_broadcast_sync split into marketplace_publish / ma
  - VERDICT 2026-12-13 (read in full): names in a JSON registry file. helper.
- `handle_websocketasync` — removed by e2b0081 2026-04-23 Add remaining drafts and Implementation Guide /w unfinished notes
  - VERDICT 2026-12-13 (read in full): live pipeline progress over WebSocket. TODAY: REPLACED: `src/grpc/mod.rs` still pushes `pipeline_progress` over WebSocket (first note was wrong).

## src/keyword_program.rs (1)
- `train_if_data_grew` — removed by b785e0d 2026-11-08 CC FIFTH WAVE (edits only, uncompiled): continuous warm-started training (promotion gates serving only), keyword housekeeping + set
  - VERDICT 2026-12-13 (read in full): train when the hit log grows, register each model on the graph. REPLACED BY `train_continuously` (`src/keyword_program.rs`).

## src/mcp.rs (2)
- `with_limit` — removed by 3e41e96 2026-11-12 CC: dry_run_first wired (history restore dry_run), quota gating removed (usage ledger = metering), link-pass decisions record; pars
  - VERDICT 2026-12-13 (read in full): ledger with an explicit daily limit (tests). Quota policy removed by operator order.
- `ledger_gate_refuses_over_limit` — removed by 3e41e96 2026-11-12 CC: dry_run_first wired (history restore dry_run), quota gating removed (usage ledger = metering), link-pass decisions record; pars
  - VERDICT 2026-12-13 (read in full): test of that limit. Same.

## src/network/mod.rs (9)
- `created_tools_tx` — removed by 86145d9 2026-11-11 P2P Marketplace and UI Contributions Wired/Tool Creation Wired/Steps Actionable/Task Completion w/ Checklist Wired
  - VERDICT 2026-12-13 (read in full): broadcast channel of created-tool findings. TODAY: CURRENT in network (same batch).
- `on_methodology_created` — removed by 86145d9 2026-11-11 P2P Marketplace and UI Contributions Wired/Tool Creation Wired/Steps Actionable/Task Completion w/ Checklist Wired
  - VERDICT 2026-12-13 (read in full): announce a methodology. REPLACED BY `on_item_announced` / marketplace publish.
- `on_blueprint_created` — removed by 86145d9 2026-11-11 P2P Marketplace and UI Contributions Wired/Tool Creation Wired/Steps Actionable/Task Completion w/ Checklist Wired
  - VERDICT 2026-12-13 (read in full): blueprints are private: never announced. Rule to keep.
- `on_item_announced` — removed by 86145d9 2026-11-11 P2P Marketplace and UI Contributions Wired/Tool Creation Wired/Steps Actionable/Task Completion w/ Checklist Wired
  - VERDICT 2026-12-13 (read in full): publish one item. CURRENT.
- `publish_to_marketplace` — removed by 86145d9 2026-11-11 P2P Marketplace and UI Contributions Wired/Tool Creation Wired/Steps Actionable/Task Completion w/ Checklist Wired
  - VERDICT 2026-12-13 (read in full): list one manifest. CURRENT.
- `on_container_created` — removed by 86145d9 2026-11-11 P2P Marketplace and UI Contributions Wired/Tool Creation Wired/Steps Actionable/Task Completion w/ Checklist Wired
  - VERDICT 2026-12-13 (read in full): send any container to peers. REMOVED BY OPERATOR DOCTRINE (notify and gate).
- `process_batch_sync` — removed by 86145d9 2026-11-11 P2P Marketplace and UI Contributions Wired/Tool Creation Wired/Steps Actionable/Task Completion w/ Checklist Wired
  - VERDICT 2026-12-13 (read in full): send queued items to paired peers periodically. TODAY: paired-device sync; batch sending NOT CHECKED.
- `generate_peer_id` — removed by 1978d4f 2026-02-07 Implement P2P
  - VERDICT 2026-12-13 (read in full): random bytes presented as a peer id. Fake; correctly removed.
- `connect_to_peer` — removed by 1978d4f 2026-02-07 Implement P2P
  - VERDICT 2026-12-13 (read in full): recorded a peer as connected without connecting. Fake; correctly removed.

## src/orchestrator/amt.rs (2)
- `load_methodology_rules_text` — removed by 86145d9 2026-11-11 P2P Marketplace and UI Contributions Wired/Tool Creation Wired/Steps Actionable/Task Completion w/ Checklist Wired
  - VERDICT 2026-12-13 (read in full): a methodology's real rules as IF / WHEN lines for prompts, None when it has no body. REPLACED BY the `_limited` / `_full` loaders in amt and stages.
- `load_methodology_rules_applicable` — removed by d40ea18 2026-11-10 CC: finalization review fixes — lib.rs compile errors (await in closure, moved value), methodology_create Update data-loss fix (rea
  - VERDICT 2026-12-13 (read in full): same, leaving out rules the gate judged not applicable. REPLACED BY the limited loader with its skip set.

## src/orchestrator/amt_candidates.rs (1)
- `full_log_evicts_handled_history_before_unhandled` — removed by 134ba97 2026-11-07 WIP CAPTURE — CC's Nov 1-7 edit set preserved in git (203 files; documented in docs/EDIT_CAPTURE_2026-11-07.md): capability closure
  - VERDICT 2026-12-13 (read in full): test: a full candidate log drops handled entries first. CHECK: whether the current log still has a size cap and this order (capability: unhandled findings are never lost).

## src/orchestrator/amt_loop.rs (1)
- `find_unverified_content` — removed by a42641c 2026-09-16 living-graph
  - VERDICT 2026-12-13 (read in full): first unverified branch of an AMT tree. Trivial walk; verification now per yes/no vote.

## src/orchestrator/chat_store.rs (1)
- `chat_session_for` — removed by 278b928 2026-11-11 CC: no-skip D6 — shared durable_write helper (sync-first, ordered retry-until-success) and ~45 best-effort write/store sites conver
  - VERDICT 2026-12-13 (read in full): one ChatSession container per scope (project, workspace, global), findable by keyword. INTENT kept: chat is a scoped graph entity. TODAY: `chat_store.rs`.

## src/orchestrator/decision_review.rs (3)
- `set_review_model` — removed by f9a7472 2026-11-15 CC: #565 per-call-site model routing ([models.call_sites]); remove the mock-driven GL-P1 test (no mocks — golden from a real walk)
  - VERDICT 2026-12-13 (read in full): a settable review model. TODAY: `decision_review` / config.
- `review_model` — removed by f9a7472 2026-11-15 CC: #565 per-call-site model routing ([models.call_sites]); remove the mock-driven GL-P1 test (no mocks — golden from a real walk)
  - VERDICT 2026-12-13 (read in full): same.
- `merge_requires_every_chunk_judged_and_carries_real_confidences` — removed by 7fe1fb4 2026-11-11 CC: D6 follow-up — file_beacon cap removed, zsei local-write memory backpressure, decision_review confidence removed, actors writes
  - VERDICT 2026-12-13 (read in full): test: an unjudged chunk is pending, any decline wins. The confidence part is retired by doctrine; CAPTURE the first two rules as tests of `merge_judg*` (not checked).

## src/orchestrator/file_reader.rs (2)
- `malformed_files_are_rejected_at_link_time_with_the_reason` — removed by 5c29eb9 2026-11-26 CC: linking != extraction (operator) — acceptance==readability reverted (not the operator's rule): linkable() + one route() table (
  - VERDICT 2026-12-13 (read in full): test: bad files refused at link with a reason. SUPERSEDED: any file now links; unreadable ones are a visible awaiting_extractor gap (file_reader tests).
- `sensor_parameters` — removed by 5185941 2026-11-11 CC: decisions addendum (redundant meta-loop drafts delete only after canonical bodies live; step index; no-skip; no unreadable)
  - VERDICT 2026-12-13 (read in full): a sensor file that does not state what a reader needs says which parameters are missing, per modality (imu, haptic, radar, sonar, em, hyperspectral, bci, biology). CAPTURE: that per-modality message is NOT FOUND now; keep absent-with-the-needed-parameters.

## src/orchestrator/graph_on_link.rs (1)
- `analyze_input` — removed by 5aac39e 2026-11-11 CC: shared modality file readers (file_reader.rs) used by the walk and graph_on_link — typed by-path inputs per modality, unreadabl
  - VERDICT 2026-12-13 (read in full): build the Analyze action per modality for linked content. REPLACED BY the shared file readers (`file_reader.rs`).

## src/orchestrator/graphs.rs (1)
- `record_graph_failure` — removed by 5185941 2026-11-11 CC: decisions addendum (redundant meta-loop drafts delete only after canonical bodies live; step index; no-skip; no unreadable)
  - VERDICT 2026-12-13 (read in full): a failed graph becomes a retry item and holds completion. REPLACED BY failure pausing the walk (`graphs.rs`).

## src/orchestrator/jurisdiction.rs (9)
- `resolve_confirmation_reviews_kind` — removed by e622e16 2026-11-15 CC: jurisdiction review redesign J0/J3/J4/J5/J6 — keywords only retrieve candidate laws; one action-based, full-context, evidence-c
  - VERDICT 2026-12-13 (read in full): confirmation reviews with their own ids per review kind. REPLACED BY the jurisdiction review redesign (action-based, full context).
- `resolve_confirmation_reviews` — removed by e622e16 2026-11-15 CC: jurisdiction review redesign J0/J3/J4/J5/J6 — keywords only retrieve candidate laws; one action-based, full-context, evidence-c
  - VERDICT 2026-12-13 (read in full): model review per matched rule, never fail open. Same redesign; rule kept: a failed review holds.
- `categorize_routes_each_action_correctly` — removed by e622e16 2026-11-15 CC: jurisdiction review redesign J0/J3/J4/J5/J6 — keywords only retrieve candidate laws; one action-based, full-context, evidence-c
  - VERDICT 2026-12-13 (read in full): test: Block / Warn / Confirm / Log each act. CHECK: the current categorize function still has this test (not found by name).
- `identical_warnings_from_several_rule_sets_collapse_to_one` — removed by e622e16 2026-11-15 CC: jurisdiction review redesign J0/J3/J4/J5/J6 — keywords only retrieve candidate laws; one action-based, full-context, evidence-c
  - VERDICT 2026-12-13 (read in full): test: same term and source warn once. Behaviour present in jurisdiction (by grep); test not found by name.
- `categorize_with_no_matches_is_a_real_no_op` — removed by e622e16 2026-11-15 CC: jurisdiction review redesign J0/J3/J4/J5/J6 — keywords only retrieve candidate laws; one action-based, full-context, evidence-c
  - VERDICT 2026-12-13 (read in full): test: nothing matches, nothing happens. Not found by name. RESTORE with the two above as tests.
- `decline_review_sets_blocked` — removed by e622e16 2026-11-15 CC: jurisdiction review redesign J0/J3/J4/J5/J6 — keywords only retrieve candidate laws; one action-based, full-context, evidence-c
  - VERDICT 2026-12-13 (read in full): test: a Decline blocks. Old mechanism; CAPTURE as a test of the new review.
- `proceed_review_does_not_block` — removed by e622e16 2026-11-15 CC: jurisdiction review redesign J0/J3/J4/J5/J6 — keywords only retrieve candidate laws; one action-based, full-context, evidence-c
  - VERDICT 2026-12-13 (read in full): test: Proceed does not block. Same.
- `failed_review_is_held_and_recorded_honestly` — removed by e622e16 2026-11-15 CC: jurisdiction review redesign J0/J3/J4/J5/J6 — keywords only retrieve candidate laws; one action-based, full-context, evidence-c
  - VERDICT 2026-12-13 (read in full): test: a failed review holds and is recorded. Same; the rule is doctrine.
- `failed_review_fails_open_but_is_recorded_honestly` — removed by 586e3b9 2026-11-02 Chat Store
  - VERDICT 2026-12-13 (read in full): older test expecting fail-open. Superseded by the hold rule; must not return.

## src/orchestrator/keyword_settle.rs (3)
- `rollup_terms_max` — removed by 86145d9 2026-11-11 P2P Marketplace and UI Contributions Wired/Tool Creation Wired/Steps Actionable/Task Completion w/ Checklist Wired
  - VERDICT 2026-12-13 (read in full): memory guard: at most 512 rolled-up terms per container (env override). TODAY: roll-up in `keyword_settle`; whether a cap remains NOT CHECKED (no-cap doctrine).
- `graph_terms_max` — removed by 86145d9 2026-11-11 P2P Marketplace and UI Contributions Wired/Tool Creation Wired/Steps Actionable/Task Completion w/ Checklist Wired
  - VERDICT 2026-12-13 (read in full): memory guard on identifier terms per graph file (256). Cap on a graph fold: check it does not survive (no-cap doctrine).
- `settled_means_every_meaning_keyword_has_provenance_and_markers_are_ignored` — removed by e7ed151 2026-11-09 CC: keyword VALIDATION GATE (Pass V): batched strength-N rounds validate every stored keyword and every expansion candidate BEFORE 
  - VERDICT 2026-12-13 (read in full): test of keyword settlement: settled only when every meaning keyword has provenance. RESTORE as a test against today's settle code.

## src/orchestrator/mod.rs (21)
- `gl_p1_golden_stage_sequence_of_todays_walk` — removed by f9a7472 2026-11-15 CC: #565 per-call-site model routing ([models.call_sites]); remove the mock-driven GL-P1 test (no mocks — golden from a real walk)
  - VERDICT 2026-12-13 (read in full): test pinning the walk's stage order so a lost stage is caught (mock executor; the real sequence is in docs/evidence). CAPTURE: a loss-detection gate for the walk; NOT FOUND now. RESTORE against a recorded real walk when the host runs.
- `parse_json_object` — removed by 134ba97 2026-11-07 WIP CAPTURE — CC's Nov 1-7 edit set preserved in git (203 files; documented in docs/EDIT_CAPTURE_2026-11-07.md): capability closure
  - VERDICT 2026-12-13 (read in full): first { to last }, else empty object (silent). Today's candidates reader rejects instead; silent {} is against doctrine.
- `test_parse_json_object` — removed by 134ba97 2026-11-07 WIP CAPTURE — CC's Nov 1-7 edit set preserved in git (203 files; documented in docs/EDIT_CAPTURE_2026-11-07.md): capability closure
  - VERDICT 2026-12-13 (read in full): its test. Superseded with it.
- `get_model_context_limit` — removed by 84f064e 2026-09-13 Graph and AMT persistence
  - VERDICT 2026-12-13 (read in full): static window per model name, default 100000. REPLACED BY configured context_length per model.
- `stage_2_text_normalization_and_amt` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13 (read in full): chunk, process each chunk with all modalities offered, reconstruct, search methodologies, CREATE CATEGORIES from topics, classify file graphs, build the AMT. TODAY: the walk; category creation: see next line. `categories_created` is now always 0.
- `process_attached_files` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13 (read in full): analyze then graph each attached file, unknown treated as text, a made-up id on failure. REPLACED BY file readers and pause-on-failure.
- `get_default_pipelines` — removed by 3a0edd3 2026-04-24 Add Text Modality Engine Draft Guide
  - VERDICT 2026-12-13 (read in full): four built-in pipeline rows as fallback. Registry now.
- `extract_coverage_aspects_from_methodologies` — removed by 82aa425 2026-03-25 Update and Clean Text Normalization and AMT process for propmt processing
  - VERDICT 2026-12-13 (read in full): coverage aspects from methodology principles by word match, default error_handling. Superseded by rule-carry validation; CAPTURE: aspects a plan must cover come from the methodologies.
- `validate_amt` — removed by 82aa425 2026-03-25 Update and Clean Text Normalization and AMT process for propmt processing
  - VERDICT 2026-12-13 (read in full): model validates the tree: aspects represented, ambiguity, coherence; issues and missing aspects. REPLACED BY per-branch yes/no verification.
- `refine_amt_from_issues` — removed by 82aa425 2026-03-25 Update and Clean Text Normalization and AMT process for propmt processing
  - VERDICT 2026-12-13 (read in full): add branches, children and depends_on / requires relations from those issues. CAPTURE: relations between branches; NOT CHECKED in the current AMT. It stored an invented 0.8 confidence.
- `stage_2_category_traversal` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): semantic traversal of categories by the prompt. TODAY: span-out / graph search (pipeline 17 not called by the walk).
- `stage_3_methodology_loop` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): fetch, create for uncovered categories, refine the weak ones. REPLACED BY methodology gather, gap creation and refinement queue.
- `stage_4_text_normalization` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): normalize, AMT, expansion until complete, coverage and clarification questions. REPLACED BY the current AMT build; CAPTURE: clarification questions back to the user (NOT CHECKED).
- `stage_5_blueprint_search` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): reuse a blueprint over 0.7 match. Superseded by judged reuse.
- `stage_6_blueprint_creation` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): create with input and output types when none found. TODAY: blueprint creation; input / output types: see search_by_signature.
- `stage_7_zero_shot_simulation` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): simulate before running. TODAY: gates loop; defaulted confidence 0.5, gone.
- `stage_8_consciousness_gate` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): decision gate, decline stops. CURRENT in the gates loop.
- `stage_9_to_11_execute_steps` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): per step: context, task with progress, step pipeline, combined response. TODAY: steps in stages.rs; previous outputs are no longer cut at 200 characters.
- `stage_12_result_collection` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): set task completed or failed. TODAY: completion gates.
- `stage_13_post_execution` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): experience, relationship, emotion, self narrative after a task. TODAY: relationship recorded (stages.rs); see note on experience / narrative / emotion.
- `stage_14_response_delivery` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): apply voice identity, update dashboard, suggest next tasks. TODAY: voice present; suggestions removed by operator (superseded by proposals).

## src/orchestrator/modality_detector.rs (15)
- `detect_modalities` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): from attachments, text, explicit, project context, task type. TODAY: modality detector / call sites; detection from EXISTING PROJECT GRAPHS is worth keeping (NOT CHECKED).
- `detect_from_file` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): by extension. REPLACED BY the route table.
- `detect_from_text` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): regex nominators with fixed confidence. REPLACED BY call sites.
- `detect_from_context` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): existing project modality graphs count as detected. Graph native: keep as a nominator.
- `detect_from_task_type` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): task type implies modalities (regex). Superseded by judged detection.
- `deduplicate_modalities` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): highest confidence per modality. Confidence retired.
- `build_extension_map` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): extension to modality (go, java, kotlin, swift and others as code). REPLACED BY the route table; note many code extensions have no native parser (see §29).
- `build_text_patterns` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): regex nominators per modality with fixed confidences. REPLACED BY call sites.
- `build_task_patterns` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): task wording implies modalities. Superseded.
- `all_modalities` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): list of nine. Registry now.
- `test_file_extension_detection` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): test of extension routing. TODAY: route table tests in file_reader.
- `test_text_pattern_detection` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): test that text detects code, math, chemistry, DNA. CAPTURE: a live test of the detection call site.
- `test_full_request_detection` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): attachment plus text give one detection. Same.
- `test_deduplication` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): one entry per modality. Same.
- `test_disabled_modalities` — removed by 10471a2 2026-10-10 Efficiency sweep close-out: shared dispatcher, lanes bound, cross-ref resilience, intent wave, rank-before-truncate, ledger reclass
  - VERDICT 2026-12-13 (read in full): a disabled modality is never detected. CAPTURE: is there an enabled-modalities setting honoured today: NOT CHECKED.

## src/orchestrator/request_terms.rs (2)
- `is_stopword` — removed by d7127c1 2026-11-08 THE KEYWORD PROGRAM — CC's Nov 7–8 arc captured in full at takeover (ZCode, after CC's weekly limit hit 1:04 PM mid-verification)
  - VERDICT 2026-12-13 (read in full): stop list check. Doctrine: no stoplist reliance.
- `the_live_failure_is_repaired` — removed by d7127c1 2026-11-08 THE KEYWORD PROGRAM — CC's Nov 7–8 arc captured in full at takeover (ZCode, after CC's weekly limit hit 1:04 PM mid-verification)
  - VERDICT 2026-12-13 (read in full): test: "you" and whole sentences never become keywords (a live failure). CAPTURE: keep as a test on today's keyword shape filter.

## src/orchestrator/stages.rs (3)
- `duplicate_step_indices` — removed by 5185941 2026-11-11 CC: decisions addendum (redundant meta-loop drafts delete only after canonical bodies live; step index; no-skip; no unreadable)
  - VERDICT 2026-12-13 (read in full): a plan with two steps of one index would silently skip one. REPLACED: steps are now addressed by position (`stages.rs`).
- `gate_rule_applicability` — removed by 00b999a 2026-11-10 CC: rule applicability gate AFTER the AMT / before the blueprint (replaces per-rule E14), rules_text_for filters every post-AMT pro
  - VERDICT 2026-12-13 (read in full): before attaching a provider step, judge whether the rule clearly does not apply. REPLACED BY `judge_rule_applicability` (`stages.rs`), which reports not-applicable rules to refinement.
- `capability_summary_text` — removed by 943597a 2026-10-07 Universal context handling, freeze fixes, free-model policy, ordered admission — full day's work (Ozone-Studio + Claude Code, 2026-
  - VERDICT 2026-12-13 (read in full): registered tools summary for prompts. CHECK: today's prompts carry capability text (not confirmed).

## src/orchestrator/tool_binding.rs (1)
- `provider_name_without_the_mcp_suffix_resolves_exact_only` — removed by ca74e47 2026-11-16 CC: provider identity — McpProvider containers, one resolver (id / tool / recorded resolution), call site #22 capability_provider_m
  - VERDICT 2026-12-13 (read in full): test: "threed" resolves to "threed-mcp", a prefix does not. RESTORE as a test on tool routing.

## src/orchestrator/tool_routing.rs (1)
- `cut_chars` — removed by 134ba97 2026-11-07 WIP CAPTURE — CC's Nov 1-7 edit set preserved in git (203 files; documented in docs/EDIT_CAPTURE_2026-11-07.md): capability closure
  - VERDICT 2026-12-13 (read in full): cut a string. Cuts are against doctrine.

## src/orchestrator/work_order.rs (1)
- `offers_for_gap` — removed by e7bbdc5 2026-11-10 CC: tool creation on identified need + published finding (E30 capability_tool_draft, tool_creation.rs, gap provenance, work-order e
  - VERDICT 2026-12-13 (read in full): marketplace offers that match a missing capability, listed for the operator. TODAY: peer import; offers no longer fill gaps (doctrine), but showing them for a gap is NOT CHECKED.

## src/pipeline/executor.rs (1)
- `child_timeout_secs` — removed by 3a14db3 2026-10-08 Watchdog review arc: E8 cross-model adjudication, the system_context key fix (19 sites), ledger-data fixes, UI capture wave
  - VERDICT 2026-12-13 (read in full): every pipeline child is killed after the watchdog plus a margin. REMOVED BY OPERATOR ORDER (never kill for time).

## src/pipeline/mod.rs (3)
- `register_builtin_into` — removed by c2f88cb 2026-11-26 CC: superseded code cleanly removed + register — voice: align_phones/dtw_align/fit_phone_tables removed (native graph aligner + fit
  - VERDICT 2026-12-13 (read in full): built-in blueprint row; zero hash, verified 0. Registry file now.
- `load_builtin_pipelines` — removed by 7b5159e 2026-02-03 UI/Backend Connections
  - VERDICT 2026-12-13 (read in full): list of built-ins including consciousness ones. Registry now; CAPTURE: the registry must still list every consciousness pipeline (not compared).
- `register_builtin` — removed by 7b5159e 2026-02-03 UI/Backend Connections
  - VERDICT 2026-12-13 (read in full): same.

## src/task/mod.rs (6)
- `update_step_full` — removed by 1d7447e 2026-09-08 dispatch + pipeline suites green
  - VERDICT 2026-12-13 (read in full): step update with tokens, output preview, stage, graph ids, methodologies applied (the last two were ignored). CAPTURE: per step record which graphs changed and which methodologies applied: graph edges step -> graph, step -> methodology.
- `start_task` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): queued to running. TODAY: task lifecycle in the manager (method name changed; not compared).
- `get_execution_state` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): live state of a task. Activity / run status now.
- `list_active` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): active tasks. Task list.
- `list_queued` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): queue. CAPTURE: order per task and lanes (done in lanes work).
- `list_history` — removed by 5310464 2026-02-18 Orchestrator and Task Management System Corrections
  - VERDICT 2026-12-13 (read in full): latest N completed. Task list / history.

## src/zsei/bootstrap.rs (30)
- `bootstrap` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): phased start (storage, network, runtime, ZSEI, pipelines, blueprints, methodologies, modalities, orchestrator, consciousness, self-improvement) with a progress figure. The module was a scaffold with `todo!()`; TODAY: `lib.rs` starts the system. CAPTURE: report start progress and each component's state to the UI.
- `init_storage` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): part of that start. TODAY: host start.
- `init_network` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): same.
- `init_runtime` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): same.
- `init_zsei` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): semantic index, cache, hook processor, load indices with a warning on failure. TODAY: host start.
- `init_pipelines` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): register general, consciousness and modality pipelines, optionally validate them. TODAY: registry file.
- `register_general_pipelines` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): fixed id/name table (ids differ from today's). Registry now.
- `register_consciousness_pipelines` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): same.
- `register_modality_pipelines` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): same, skipping disabled modalities and `skip_pipelines`. CAPTURE: a setting to disable a modality or pipeline.
- `validate_pipelines` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): check every registered pipeline at start and record errors. CAPTURE: startup validation that each registry entry has a runnable binary (not confirmed today).
- `load_blueprints` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): load blueprint files, warn on unreadable ones. TODAY: blueprint store.
- `load_blueprint` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): same, one file.
- `load_methodologies` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): same for methodologies. TODAY: methodology store registers bundled files.
- `load_methodology` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): same, one file.
- `init_modalities` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): a processor per enabled modality and a detector. Superseded by pipelines.
- `create_modality_processor` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): `todo!()` stub for a per-modality processor trait. INTENT: in-process modality processors; today each modality is its own pipeline.
- `create_orchestrator` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): stub.
- `init_consciousness` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): decision gate and module when enabled. TODAY: host.
- `start_self_improvement_loop` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): queue of RefineMethodology, OptimizeBlueprint, IndexNewContent, AnalyzePatterns, UpdateSemanticLinks; arms only logged. INTENT: these five background jobs. TODAY: methodology refinement, indexing and meta loops exist; OptimizeBlueprint and AnalyzePatterns NOT FOUND by name.
- `update_phase` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): progress record.
- `set_component_status` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): per-component state. CAPTURE as above.
- `add_error` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): startup errors with a recoverable flag. CAPTURE as above.
- `add_warning` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): startup warnings.
- `get_state` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): read the boot state.
- `bootstrap_default` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): start with defaults.
- `bootstrap_with_config` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): start with a config.
- `bootstrap_minimal` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): minimal mode (text and code only, no consciousness) for testing. CAPTURE: run modes (minimal / headless).
- `test_default_config` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): test of those defaults.
- `test_minimal_config` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): test of minimal mode.
- `test_bootstrap_state_tracking` — removed by 5cc47e0 2026-02-15 Update Bootstrap.rs/Create hooks.rs/Create modality_detector.rs/Update lib.rs/Update config/mod.rs
  - VERDICT 2026-12-13 (read in full): test of the boot state.

## tools/agent-mcp/server.mjs (2)
- `refused` — removed by 6583576 2026-10-30 SEAM CORRECTED (library receives data, no LLM provider) + agent-mcp renamed tools/domorpher-agent (16 domorpher_* verbs, re-registe
  - VERDICT 2026-12-13 (read in full): refusal reply helper; the navigation host allow-list beside it is the rule to keep.
- `navAllowed` — removed by 6583576 2026-10-30 SEAM CORRECTED (library receives data, no LLM provider) + agent-mcp renamed tools/domorpher-agent (16 domorpher_* verbs, re-registe
  - VERDICT 2026-12-13 (read in full): only listed hosts may be navigated to. CAPTURE: allow-list must hold in whatever replaced it (not checked).

## tools/agent-responder/responder.mjs (2)
- `zcodeBin` — removed by c535793 2026-12-12 CC 2026-12-12 — agent-responder: the ZCode engine now WORKS, production-portable, on the operator's order (not tied to this machine
  - VERDICT 2026-12-13 (read in full): find the ZCode CLI. ZCode is out of both chains by operator order.
- `zcodeEnv` — removed by c535793 2026-12-12 CC 2026-12-12 — agent-responder: the ZCode engine now WORKS, production-portable, on the operator's order (not tied to this machine
  - VERDICT 2026-12-13 (read in full): its provider config files. Same.

## tools/chemistry-mcp/server.mjs (1)
- `runRdkitAnalyze` — removed by c3a4f3d 2026-11-25 CC: remove RDKit — chem_analyze + autotool_chem on the native chemistry pipeline (hybridization + SSSR ported, no 200-molecule cap,
  - VERDICT 2026-12-13 (read in full): RDKit molecule analysis in the modality's shape. CAPTURE: RDKit is the independent reference for chemistry and a possible provider; hybridisation and descriptors to compare against the native ones.

## tools/dna-mcp/dna_worker.py (1)
- `load_record` — removed by df59218 2026-11-25 CC: proteomics native sequence properties (stand-in replaced) + DNA native GenBank/translation; Biopython removed from autotool_pro
  - VERDICT 2026-12-13 (read in full): one fixed genome: sequence info, find a gene, translate. INTENT: find a named gene with coordinates and strand; translate. Check against the dna modality (not compared).

## tools/domorpher-agent/server.mjs (2)
- `refused` — removed by 8d6f0b5 2026-10-30 FRESH START: archive+remove domorpher and domorpher-agent; UiDocument modality README-first (pipeline 127) + rules guide (one modal
  - VERDICT 2026-12-13 (read in full): same helper.
- `navAllowed` — removed by 8d6f0b5 2026-10-30 FRESH START: archive+remove domorpher and domorpher-agent; UiDocument modality README-first (pipeline 127) + rules guide (one modal
  - VERDICT 2026-12-13 (read in full): same allow-list.

## tools/git-mcp/server.mjs (3)
- `readHistory` — removed by 3f6dddc 2026-11-12 CC: native history store (src/history) — one chunked, de-duplicated, durable version store for files + containers; integrity and fi
  - VERDICT 2026-12-13 (read in full): per-container history lines. REPLACED BY native history.
- `latestSnapshot` — removed by 3f6dddc 2026-11-12 CC: native history store (src/history) — one chunked, de-duplicated, durable version store for files + containers; integrity and fi
  - VERDICT 2026-12-13 (read in full): snapshot at or before a time. Native history.
- `diffText` — removed by 3f6dddc 2026-11-12 CC: native history store (src/history) — one chunked, de-duplicated, durable version store for files + containers; integrity and fi
  - VERDICT 2026-12-13 (read in full): line diff with every line. Native history diff.

## tools/graph-mcp/autotool.py (1)
- `_noise` — removed by 405d8d5 2026-11-25 CC: image native vision (Canny, deterministic Hough, HSV tiles, grain, matte, CIELAB) + VisionStudy; hue/lines/vfx off OpenCV; caps
  - VERDICT 2026-12-13 (read in full): noise measure in flat areas for compositing checks, plus `vfx` (matte, grain, colour match) and `cinema` (pacing, shot keyframes, grade, audio-cut sync with a chance baseline). REPLACED BY image `VisionStudy` vfx and video `Cinema`; parity of every number NOT CHECKED.

## tools/state_capture/gen_handoff.py (1)
- `named_in` — removed by 7682cd1 2026-12-03 CC: nominators for the judged relation types that had none; accurate writer routes in the handoff; clearer no-reader reasons. EDITE
  - VERDICT 2026-12-13 (read in full): handoff generator: whether a reserved edge type is named by a writer. Tooling.

## tools/voicebox-presentation/build_eeg_features.py (1)
- `eeg_measure` — removed by f6a729e 2026-11-25 CC: Python EEG/hyperspectral .mat reads switched to the native reader (native_mat.py via ReadMat); build_eeg_features measures the 
  - VERDICT 2026-12-13 (read in full): EEG band features per window for the speech-link study, refusing a wrong file size. INTENT: EEG linked to words from recorded data (operator); features via the native EEG Measure.

## ui/src/components/ConnectionBar.tsx (2)
- `ConnectionBar` — removed by fb4166b 2026-02-07 UI/Backend Connections
  - VERDICT 2026-12-13 (read in full): peers, contributions, depth, sync status. It showed an invented depth 3 and "synced" from mere connection. Status strip now; CAPTURE: real contribution and sync numbers.
- `fetchStats` — removed by fb4166b 2026-02-07 UI/Backend Connections
  - VERDICT 2026-12-13 (read in full): same component.

## ui/src/components/ThemeArea.tsx (1)
- `loadTheme` — removed by fb4166b 2026-02-07 UI/Backend Connections
  - VERDICT 2026-12-13 (read in full): theme through a pipeline with built-in fallback. See theme loader.

## ui/src/graphkit/GraphNativeSection.tsx (1)
- `lensFilter` — removed by d1043a5 2026-10-28 GRAPH-NATIVE WORKSPACE POLISH: the 3D world IS the workspace; classic views docked inside it; one component backs the Workspace tab
  - VERDICT 2026-12-13 (read in full): highlight by lens (files, fabric, hierarchy, graph, engines). CAPTURE: lenses over the graph view (not confirmed today).

## ui/src/graphkit/GraphWorld3D.tsx (3)
- `computeLayout` — removed by d1043a5 2026-10-28 GRAPH-NATIVE WORKSPACE POLISH: the 3D world IS the workspace; classic views docked inside it; one component backs the Workspace tab
  - VERDICT 2026-12-13 (read in full): modality shells with deterministic placement. View layout.
- `cx` — removed by d1043a5 2026-10-28 GRAPH-NATIVE WORKSPACE POLISH: the 3D world IS the workspace; classic views docked inside it; one component backs the Workspace tab
  - VERDICT 2026-12-13 (read in full): layout centre.
- `cy` — removed by d1043a5 2026-10-28 GRAPH-NATIVE WORKSPACE POLISH: the 3D world IS the workspace; classic views docked inside it; one component backs the Workspace tab
  - VERDICT 2026-12-13 (read in full): layout centre.

## ui/src/pipeline-ui/DynamicPipelineUI.tsx (1)
- `loadAndRender` — removed by 48c374d 2026-10-13 O1-O3 shipped: dispatch_bounded retrofit, seed->hop cross-walk retrieval, CrossModalIndex derived read-model; honest-fabrication fi
  - VERDICT 2026-12-13 (read in full): load a pipeline's own UI module and give it execute / shared state / close. INTENT: every pipeline ships its own UI.

## ui/src/pipeline-ui/LibraryTab.tsx (1)
- `LibraryTab` — removed by 1978d4f 2026-02-07 Implement P2P
  - VERDICT 2026-12-13 (read in full): browse pipelines, methodologies with use counts, blueprints with input → output types, categories with child counts, with search. INTENT for the library view; verify against today's panels (not compared screen by screen).

## ui/src/pipeline-ui/PipelineUILoader.ts (4)
- `getPipelineName` — removed by 5dc88b2 2026-02-07 UI Fix
  - VERDICT 2026-12-13 (read in full): name from the registry.
- `getTabPipelineIds` — removed by 5dc88b2 2026-02-07 UI Fix
  - VERDICT 2026-12-13 (read in full): pipelines that are main tabs (registry flag).
- `getPipelinesWithUI` — removed by 5dc88b2 2026-02-07 UI Fix
  - VERDICT 2026-12-13 (read in full): registry flag has_ui.
- `listPipelineUIs` — removed by 5dc88b2 2026-02-07 UI Fix
  - VERDICT 2026-12-13 (read in full): same.

## ui/src/pipeline-ui/PipelineUILoader.tsx (4)
- `getPipelineName` — removed by 48c374d 2026-10-13 O1-O3 shipped: dispatch_bounded retrofit, seed->hop cross-walk retrieval, CrossModalIndex derived read-model; honest-fabrication fi
  - VERDICT 2026-12-13 (read in full): name from the registry.
- `getTabPipelineIds` — removed by 48c374d 2026-10-13 O1-O3 shipped: dispatch_bounded retrofit, seed->hop cross-walk retrieval, CrossModalIndex derived read-model; honest-fabrication fi
  - VERDICT 2026-12-13 (read in full): pipelines that are main tabs (registry flag).
- `getPipelinesWithUI` — removed by 48c374d 2026-10-13 O1-O3 shipped: dispatch_bounded retrofit, seed->hop cross-walk retrieval, CrossModalIndex derived read-model; honest-fabrication fi
  - VERDICT 2026-12-13 (read in full): registry flag has_ui.
- `listPipelineUIs` — removed by 48c374d 2026-10-13 O1-O3 shipped: dispatch_bounded retrofit, seed->hop cross-walk retrieval, CrossModalIndex derived read-model; honest-fabrication fi
  - VERDICT 2026-12-13 (read in full): same.

## ui/src/pipeline-ui/SettingsTab.tsx (1)
- `SettingsTab` — removed by 1978d4f 2026-02-07 Implement P2P
  - VERDICT 2026-12-13 (read in full): models, UI, network, consciousness, voice settings; export / import settings; clear data. CAPTURE: settings export / import and clear-data (presence today not confirmed).

## ui/src/pipeline-ui/TasksTab.tsx (1)
- `TasksTab` — removed by 1978d4f 2026-02-07 Implement P2P
  - VERDICT 2026-12-13 (read in full): task list with filter, detail, timeline, cancel, retry, times, workspace and project, input, output, error. TODAY: task panel; timeline and retry presence NOT CONFIRMED by name.

## ui/src/pipeline-ui/WorkspaceTab.tsx (2)
- `ProjectChat` — removed by 1978d4f 2026-02-07 Implement P2P
  - VERDICT 2026-12-13 (read in full): project-scoped chat. TODAY: `ProjectChatPanel.tsx`.
- `WorkspaceTab` — removed by 1978d4f 2026-02-07 Implement P2P
  - VERDICT 2026-12-13 (read in full): list and create workspaces and projects, project files and linked content, link a URL. TODAY: project workspace viewer; URL linking from the UI NOT CONFIRMED.

## ui/src/pipeline-ui/index.ts (1)
- `createTabDefinition` — removed by 48c374d 2026-10-13 O1-O3 shipped: dispatch_bounded retrofit, seed->hop cross-walk retrieval, CrossModalIndex derived read-model; honest-fabrication fi
  - VERDICT 2026-12-13 (read in full): a tab definition from a pipeline's UI. Registry flags today.

## ui/src/themes/home_dashboard/HomeDashboard.tsx (1)
- `loadDashboard` — removed by 7b5159e 2026-02-03 UI/Backend Connections
  - VERDICT 2026-12-13 (read in full): recent workspaces and task recommendations. Recommendations superseded by proposals; recent workspaces on home NOT CHECKED.

## ui/src/views/files/VersionHistory.tsx (1)
- `useBeaconHistory` — removed by f7cd424 2026-11-12 CC: credentials pass (strict-session list, /orchestrate requires credential, callers fixed, token helpers), history integration (re
  - VERDICT 2026-12-13 (read in full): file version history in the UI. REPLACED BY native history views.
