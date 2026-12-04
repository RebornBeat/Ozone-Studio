# Rules and recipes

## Rules the owner has set (follow all of them)
* **Never invent** data, ids, confidence, scores, defaults or labels. What a source does not state stays absent (`Option`, not `0`).
* A number or a static rule only **nominates**. A judgement is a yes/no model question that shows the real evidence, confirmed several times in a row ("strength-N"). No self-reported confidence.
* **Never cap** data (no `take(20)` to cut input, no refusal for size). Split into chunks instead.
* A feature that is not built **fails and says so**. Never return success with nothing computed.
* Never remove or replace working behaviour before the replacement is built, run and checked. Read before deleting.
* A cap or threshold you must have is stated in the output as the rule used.
* Keep records: add a test row, update the open-items list; `CHECKLIST.md` is append-only.
* No fake test data in place of real tests; test the real thing.
* Commit in small steps. Push / EU sync only when the owner says.

## Recipe A — emit a relationship type
1. Find `<Name>EdgeType` and `create_graph` in `assets/pipelines/modalities/<m>/main.rs`.
2. The link must be STATED by a field of the analysis (add one with `#[serde(default)]` if needed) or measured, or judged (recipe C).
3. Before the line `// ── HOOK 1: OnGraphCreated`, push the edge; find existing nodes by `materialized_path` suffix; check that some code really writes that path, or the edge silently never appears.
4. Move the type in `assets/pipelines/modalities/reserved_edge_types.json`, then run the audit (`--check-buckets`) and `gen_ui_emitted_edges.py`. The audit does not count `"Name" => EdgeType::Name` string tables as emitting.
5. Code, math, text and image have their own UI edge files in `ui/src/graphRenderers/`; add the type there.

## Recipe B — add a native file reader
1. Parser in its own file in the modality crate (`mod x;` in `main.rs`), returning what the file states plus a list of unread rows with reasons. Add unit tests. Shared XML reader: `assets/pipelines/shared/xml.rs`.
2. An action `ReadX { path, project_id }` that builds the graph (see `ReadNetworkConfig`, `ReadInteractions`, `ReadOrthoXml`).
3. Route it in `assets/pipelines/shared/modality_ext.rs` → `specialist_readers(path)` (by extension or content signature). This is ADDITIVE: the file keeps its ordinary graph and gains yours.
4. A reader that returns an `analysis` instead of a graph: add it to `reader_action` in `src/orchestrator/specialist_readers.rs`; the host then calls `CreateGraph`. Never invent its parameters.
5. Add the extension to `modality_for_extension` if the file must link at all, and a routing assertion in `src/orchestrator/file_reader.rs` tests.

## Recipe C — add a judged (model-decided) site
1. In the crate: `#[path = "../../../../shared/contracts/k_validation.rs"] mod k_validation;` and `#[path = "../../shared/judge.rs"] mod judge;`.
2. Add `#[serde(default)] judge: bool` to the action.
3. `let yes = judge::confirm(move |p: String| async move { executor.llm_zero_shot(&p, 20).await }, &question, true).await;` and `judge::verdict_record(site, what_nominated, &question, yes)`. Put the real evidence in the question. Write the edge only on yes, with the record on it.
4. Let the host set the flag: `src/orchestrator/adapters.rs` (`JUDGED_ACTIONS`, or the `CreateGraph` pipeline-id list).
5. Add a row to `docs/ZERO_SHOT_CALL_REGISTRY.md`.

## Recipe D — call an external engine or database
1. Look in `tools/` first (existing MCP servers); do not write a second one.
2. Call it through the host's metered `/mcp/call` (see `geo_tool` in the geospatial pipeline). No fallback: if the tool is unreachable, report that.
3. Downloads go through the project's quarantine / download check; record the licence of any database before adding it.

## Recipe E — build what an action refuses
Find the message in `03_NOT_BUILT_AND_ENGINES.md`, replace only that arm's body, keep the honest failure for the cases you still cannot do, add tests, update the ledgers.

## Pipeline ids (used by the host)
Read the table in `src/orchestrator/graphs.rs` (`pipeline_id_for_modality`).
