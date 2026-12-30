# The fix plan with the code to write, item by item (2026-12-30). Nothing in this document is applied.

**How this is meant to be used.** The operator's ruling (master prompt 0.14, 2026-12-18/19): no scripts for code edits; each place read in its own context and changed by hand, one at a time; nothing dropped. So this document gives **every change as written code with its before and after**, to be applied by hand with the editing tool **only after the operator's word**: claim the file (`file_claim`), read the function it sits in, make the edit, `git diff` it, release the claim; compile after each group; commit by explicit path. A first version of this plan was a generated patch series; the operator rejected it and it is withdrawn (`NOTHING_DROPPED_REVIEW_2026-12-30.md`, sections 1 and 4). The code below was **compile-checked** in a scratch copy of the host crate (`target/fixplan/base`, git-ignored): biology `cargo check` OK; host `cargo check` 0 errors; host `cargo check --tests` 0 errors. The scratch copy is only the proof that this text compiles; it is not the way the change is made.

Evidence for every item is in `FINAL_REVIEW_2026-12-30.md` (section 4 table, same ids). Reviews it rests on: `HOOKS_RS_RETIREMENT_REVIEW_2026-12-30.md`, `NOTHING_DROPPED_REVIEW_2026-12-30.md`, `BUILD_ERRORS_ORIGINS_AND_TRANSCRIPT_INSIGHTS_2026-12-30.md`.

## 0. Update of 2026-12-30 (10:20Z): the operator's comments on this plan, and the first start attempt at 10:07Z
Read from the machine; nothing was run, no file outside `docs/` and the shared context was written.
* **R1 is done, by the operator's own build.** `target/release/ozone-studio` is 200,533,248 bytes, written 02:26:51 local (06:26:51Z); the 12-15 host it replaced was 196,179,256 bytes (a copy is kept in `target/backups_20261230`). The last commit under `src/` or the manifests is `3e101e8d` (00:46:55 local), so this binary is the tree as committed: the approved first-compile fixes are in; **R2, C1, C4 and C13 are not**. It carries the post-12-15 code (the enrichment worker's, the stage-4b, the ledger and the call-graph log lines are each in the binary once).
* **The first start failed on the ports, not on the code.** At 10:07:11Z the new binary ended with `Failed to bind: Address already in use (os error 98)`: the old host (pid 275475, up since 01:20Z) still holds 127.0.0.1:50051 and 127.0.0.1:9090 (the P2P listener failed on 9090 the same way). In its ~5 s the new process started one Prompt pipeline (`exec:3878d324`); no process of it remained at 10:10Z, and every sync line it printed reads "unchanged" or "0 new". The old host is still working (two text pipelines have run 8.8 h, prompt calls are running): stopping it pauses those walks, which resume at the restart.
* **The live pipelines are all old.** Of the 22 pipelines that have an `EnrichGraph` (3D, BCI, biology, CAD, chemistry, code, depth, dna, electromagnetic, geospatial, haptic, hyperspectral, IMU, kinematics, math, network, proteomics, radar, sonar, sound, text, thermal) the **staged** build contains the action in 22 of 22 and the **live** build in 0 of 22 (live `text` is 12-15 12:30, 12,235,424 bytes; staged 13,457,608). The new host asks text for a structural graph and queues a judged pass; the live text pipeline cannot parse that pass. **R3 therefore comes before the first start of the new host, with the old host stopped first.**
* **The judged-pass worker has no pause after a failed attempt (new, C13, section 3.7).** With the old pipelines every queued text pass would fail at once and be asked again with nothing between.
* **The unreadable ledger row in the start log is old and harmless.** `model_ledger.jsonl` (45,806,566 bytes, 15,008 lines): line 2866 is 2,360 bytes of which 1,246 are NUL bytes (a torn write); the rows either side date from 2026-10-26 (late morning). The host skips it with a warning at every start. The "dns error: task was cancelled" lines in the log match the new process shutting down after the bind error (its tasks were cancelled; read from the timestamps, not seen), not a network fault.
* **Decided in this update** (the operator left C6 and C7 to me; C2 and C1 are the operator's words): C2 is to be **built** (section 4b); C6 leave dropped; C7 leave; C1 is the **last host edit before the one build, in its own commit**; C13 is new: the operator approved it with R2 and C1 ("yes build all complete all edits fix all no omission").
* **Later the same day (11:05Z), what happened and what was found:**
  * R2 and C13 were applied by hand and committed (`7575d3ae`, docs `d037b984`). R3 was done (row R3).
  * **A cargo trap, found while verifying them: a `cargo check` of the real tree reported the host crate "Fresh" and compiled nothing.** The host's check results in `target/release/.fingerprint` were written by my scratch copy `target/fixplan/base` (cargo hashes a path package by its path relative to the workspace root, so the copy and the real tree are the same unit; the unit's recorded sources were `fixplan/base/src/...`). Every "host check 0 errors" for the real tree after the scratch runs is void for the real tree; the scratch runs themselves were valid for the scratch copy. The cure used: update the modification time (content untouched) of the scratch copy's `lib.rs` and `main.rs`, which made cargo report the unit `Dirty` and compile from the real sources. **A check counts only when its log shows `Dirty` and `Checking <crate>` (or `Compiling`) for that crate.** The committed tree was always compiled for real by the operator's own `cargo build` (06:26Z). The staged pipelines were checked the other way: none of their 61 recorded dependency lists points at a probe or scratch copy, and each binary is newer than every source it was built from.
  * **A gap in this plan (found reading the adapter): the judged pass of math, chemistry and dna would never have been queued.** The adapter read the new graph's id at the top level of the result; those three nest it under `result` (the shapes of `file_reader::shape_of`). C1 now reads the id with `file_reader::graph_id_of`, as the file reader does (section 3.2, item "queue site").
  * **The C1 sub-items still open in the master prompt, read and settled:** the host's `graph_states` entry becoming `SemanticEnriched` when a judged pass is written: **nothing to write**: the entry belongs to one walk's in-memory state, is set only on a stage-4b hook's success (`graphs.rs` 368 and 396) and is overwritten with `Stable` at the end of every walk's cross-modal pass (`graphs.rs` 450), the worker has no access to it, and nothing reads it but the AMT's context line; the pass's real state is written by the crate in the graph file. `/orchestration/node-event`: the host handler only republishes what it receives (`grpc/mod.rs` 3462); a judged pass replays node creation only in the 16 template crates (rebuild and merge), and 15 of those guard their post with `replaying()` read inside the spawned task (depth posts none); text's and kinematics' judged passes do not replay node creation, so their missing guard costs nothing; the window (a post task that runs after the replay flag is cleared) is a few milliseconds and its effect one duplicate line in the live feed: **left as it is, recorded here**. Finding 13 (host half): the adapter now logs a pipeline's `save_error` for every pipeline, and the worker's done-record carries it (`graph_enrichment_done.jsonl`). Finding 13 (pipeline half) and Finding 14: the 16 template crates return the stored graph after the merge and the merge report in `query_result` (one line each; section 3.8).

## 1. What ZCode was working on, and how this plan meets it
ZCode's shared-context notes stop at 2026-12-13; everything after is in its commits and the master prompt (0.14 and the W lists). Its last session ended 2026-12-26 13:18Z; its last work (12:51Z) was **reading dna's analysis actions before editing them**: `Annotate`, `PredictStructure` and `FindVariants` are end-state refusals; `TranslateFrame` refuses code tables 4 and 11 that the crate's own `genbank::translate` has; `FindMotifs`' hits and `AnalyzeSequence`'s ORFs are rule-derived claims no judge sees; it was about to check whether proteomics has a structure predictor to port by hand. Nothing of that was edited (the tree was clean). The list ZCode left (`MASTER_PROMPT_2026-12-15.md` lines 452-474, 0.14):
* **W1.3e** (the judge's breadth, crate by crate, **in progress**): done for chemistry (analysis actions), text, code, math; **owed**: chemistry's `molparse.rs`, `smarts.rs`, `crippen.rs`; **dna's analysis actions (where it stopped)**; hyperspectral and sound analysis actions; every template crate's nominations; kinematics; BCI and EEG last (the operator decided `tools/cerebrix-mcp` is the BCI route).
* **W1.3b**: the per-crate seven-check pass: owed for text and kinematics.
* **W1.3c, the host half**: owed; the operator decided on 2026-12-18 to extend the two-pass split to the 22 pipelines. Item C1 below is its core.
* **W1.3d** (a type the judged fill picks is marked on its node, in 14 crates); **W1.2** seam tests; **W3.1 to W3.9** (twelve trims, `take(` slices, consciousness pass, AMT's empty replies); **W4.2 to W4.3** (`judge.rs:133` and `:141-160`, code `868`/`1379`, `meta_loop.rs` `1323`/`1352`, `cross_modal_nodes.rs:65`, `graphs.rs:460`, chat signal `50`/`55`, a second scanner pass); **W2.1 to W2.14** (the 56 `row` call-site rows re-read; row 169 is the cross-modal placeholders); **W6**, **W5**, **W12** (a register row for every edit of 2026-12-19, `CHECKLIST.md` additive, the handoff note, claims released).
* **Its measurement of 2026-12-26 08:40 AST:** 530 action variants in the 27 modality crates; 330 are never named in the host's `src/`; 299 are named neither there nor in any methodology or blueprint file; **192 are named nowhere** (3D 15, CAD 15, kinematics 13 including its forward and inverse kinematics, Jacobian and trajectory planning, control 11, text 11, IMU 9, code 9, biology 8, depth 8, sound 8, proteomics 7, ...). The decision it put to the operator: which of those the host should route, per crate, as `AnalyzeContent` was given to math. **Not part of this plan; open.**
* **Overlap with this plan:** items R2, C1, C4, C8, C9 and F2 touch files ZCode edits (`graphs.rs`, `adapters.rs`, `file_reader.rs`, `specialist_readers.rs`, `container.rs`, `graph_fanout.rs`, `cross_modal_nominate.rs`, `mcp_supervisor.rs`, biology). ZCode is not live (no heartbeat); the claim protocol still applies when any of this is applied.

## 2. Every item and the exact modification
Ids are those of `FINAL_REVIEW_2026-12-30.md` section 4. "Code" points to section 3.

| Id | Modification | Code or command |
|---|---|---|
| **R1** | **Status: done by the operator's own build (section 0). A second host build is needed only if R2, C1, C4, C13, C9 or F2 are to be in the first run.** Give that build room. Close Firefox (it holds at least 1.3 GB) or stop the old host; then run the host build with the cap raised: `OZONE_BUILD_NEED_MB=4800 OZONE_BUILD_MAX_MB=5200 tools/build_guarded.sh . build --release --offline --locked` (the guard's own knobs; swap stays off for the build; the build scope is first in line for the kernel's OOM killer; a disk and memory watchdog stops it at 1,200 MB disk or 400 MB memory). It took 24 min on 12-01. The cap is the operator's to raise. | command |
| **R2** | **DONE: applied by hand and committed (`7575d3ae`); compiled (`cargo check --release --all-targets`, 0 errors); not run.** Send both keys in the two stage-4b hook payloads. | 3.1 |
| **R3** | **DONE 2026-12-30 10:56Z, on the operator's word, while the new host (started by the operator at about 10:30Z) was already running:** 36 binaries promoted and hash-verified against the staged build (all executable); 24 staged files were already byte-identical to live; **9 live-only binaries** (auth, browser_navigation, context_viewer, sync, task_recommendation, text_analysis, voice_ablate, zero_shot_simulation, zsei_write) have no source in the tree: their pipelines were ported into the host and removed from the registry on 11-26 (`cd89ee63`), so the host no longer starts them and they were left alone; the three cargo lock files and `libuidocument.rlib` were not copied; the 12-15 copy of every replaced file is intact in `target/backups_20261230`. The host resolves a pipeline's binary on every call and hashes nothing, so the swap needed no stop. **The operator then ruled the staging/promotion split pointless** (git reviews the source; two copies invite a mix-up): from now on each rebuilt pipeline is installed into the live folder right after its build and hash-checked. The original text of this row: after R1 succeeds and only then, last of all and before the first start of the new host, with the old host stopped first: for each of the 60 names, `install -m 755 target/pipelines_stage/release/NAME target/pipelines/release/NAME.tmp && mv -f target/pipelines/release/NAME.tmp target/pipelines/release/NAME` (atomic renames; the backups of the old host binary and the live pipelines are in `target/backups_20261230`). | command |
| **R4** | Restart the host. The operator's. | none |
| **R5** | Watch list for the first run: re-expansion (too many or too few appended steps); math nominations n(n-1) with the judge on; `proof_technique` `Unknown`; the host logs "semantic hook did not enrich" (with the pipeline's own error) and `graph_enrichment` logs "judged pass done" or "did not run; it stays queued"; compare a graph's judged fields after the worker's pass; **how fast `graph_enrichment` asks again for a pass that fails at once (C13: today it does not pause)**, and the size of the row files in `<data>/graph_enrichment/` and of the log. These log lines and the stage-4b hook call are already in the new binary: the watch list is about code that exists and has never run. | none |
| **C1** | **DONE (host half): applied by hand and committed (`29ce398d`); compiled (`cargo check --release --all-targets`, 0 errors); tests compiled, not run; not run. Its sub-items are settled in section 0 and the pipeline half (Findings 13 and 14) is in 3.8.** The two-pass host half for the 22 (**the last host edit before the one build, in its own commit, so a first-run fault is isolated; the operator's order**): constant, forced clause, file-reader flags, geospatial's `GeocodeReferences`, a blueprint step may not run `EnrichGraph`, tests. Still to be read and written one at a time (W1.3c's remaining sub-items, **not coded here**): the host's own `graph_states` entry becoming `SemanticEnriched` when a judged pass is written; what the host does on `/orchestration/node-event` (the crates' guard sits inside the spawned task); Finding 13 (the host reads no `save_error`; the worker records `result: null`; a merge report reaches no walk); Finding 14 for the 20 template crates (return the stored graph after the merge). | 3.2 |
| **C2** | **IN PROGRESS: the shared `stored_edges.rs` and the arms of chemistry, dna and math are written (built and installed as the pipeline loop reaches them); audio, video and image still to write; EEG last (the operator's `cerebrix-mcp` route, master prompt W1.3e).** **Build the seven hook arms** (image 102, audio 103, video 104, math 105, chemistry 106, dna 107, EEG 108): the operator's ruling of 2026-12-30, "it says not built because we need to build it". The earlier options (leave the warning, or log it at `info`) are **withdrawn**. What "built" is, crate by crate, the order, and the history (ZCode planned it on 2026-12-12 07:54Z; the 12-13 edit did the 18 typed crates and not these; since then they appear only in inventories of refusals, never as a build item): section 4b. Pipeline-only: no host rebuild. | 4b |
| **C3** | Fire a check when a cross-modal edge becomes complete: resolve the per-crate placeholder (self-loop edge, `pending_link:<type>:no-target-node` keyword, or `CrossModalRef` node) to the real target node after a node link is confirmed. **With C4 this is what replaces `OnEdgeCompletion`** (the vote before the write already replaces its "verify"; this is its missing trigger; table in 4a). Design in 4. | design |
| **C4** | **Substrate and steps 1 to 3 and 5 DONE (`913a34d5`, `be163841`; compiled, not run). Step 4 (resolve the per-crate placeholder) is NOT built: it needs the operator's decision, section 4.** Keep the link's kind. Substrate in 3.4 (seven `RelationType` variants, classifier names, `ensure_link` with a kind and its inverse); the choice of the kind and the node-level kind in 4. | 3.4, 4 |
| **C5** | **No code change recommended.** Extending the shared `ZSEI_RELATIONS` with `Supports` (or `Extends`, `Specializes`, `Generalizes`) would let the validator accept a name that 19 of the 20 validating crates' resolvers cannot place: only 3D's resolver has a `"Supports" =>` arm. Each modality that needs one adds it to its own resolver and edge enum, read in its own code. | decision |
| **C6** | `semantic_role`: **decided 2026-12-30 (the operator left it to me): leave dropped, nothing added.** No reader exists: in `src/` only the legacy `hooks.rs` names it, and `keyword_settle.rs:91` lists node `annotations` among the fields it skips. The seven gen-1 crates already carry a node slot `annotations: Vec<SemanticAnnotation { annotation_type, value, source }>` (no confidence field) and no code in them pushes to it. A free-text label with no vote is what the doctrine rejects. What the operator meant by it, the relation name and link type, is carried by **C4**: step 3 writes the link's `kind` beside the node link. **Revisit** only when a traversal or the typed question needs a node role: then write it into that slot after a strength-N vote, `source` naming the judge site. | decided |
| **C7** | Relation inference for chosen node pairs: **decided 2026-12-30 (left to me): leave, no pair-list action.** It has no caller (`hooks.rs` took pairs; nothing ever passed any). The host already judges pairs where they cross graphs (`cross_modal_nominate.rs::link_project_graphs`, `cross_modal_nodes.rs::link_pair`), and inside one graph the established design is the whole graph in reading-window windows with a vote per proposal (the 17 templates, chemistry, dna, math; the seven in 4b). Code's `NominateAndJudge` stays code's own. **Revisit** only if the first run shows a crate's windows too heavy (R5): then add a no-model pair nominator in the host, as the cross-modal nominators are, not a new action in every crate. | decided |
| **C8** | **DONE (`913a34d5`).** `hooks.rs` stays legacy and unwired; the legacy note is at its head (a comment, no code). | 3.6 |
| **C9** | Optional. `judge` on biology's `Analyze` and `111` in the host's `Analyze` list. | 3.3 |
| **C10** | The three `?` edits stay (decided). Reviewed: `NOTHING_DROPPED_REVIEW` 2.4. What they are, whether the second pass is "built", and why they have not run: section 4c. | none |
| **C11** | Test code: `cargo check --release --offline --locked --tests` for each crate and the host. The host's test code already compiles (0 errors, in the scratch copy with the edits of section 3). The 60 crates' test code has not been compiled. Then the tests themselves, which the operator has put after the fixes. | command |
| **C12** | None. | none |
| **C13** | **DONE: approved by the operator, applied by hand and committed (`7575d3ae`); compiled, 2 tests compiled and not run; not run.** **The judged-pass worker has no pause after a failed attempt** (found 2026-12-30 reading `graph_enrichment.rs` for C1). `run_one` (113-149) notes the failed attempt and returns; `spawn_worker` (152-162) loops straight back to `next_row`, which returns the same row when it is the only one or all of them fail; the file has no `sleep`, backoff or delay. A pass that fails at once (the live pipelines, which cannot parse `EnrichGraph`; a kept input that is missing) is asked again with nothing between: a pipeline start, a rewrite of the row file with a longer attempts list, a warning line, again. How fast that is has not been measured (read from code). The two cross-modal lanes beside it do pause: `graph_on_link.rs` 536-545, operator 2026-11-11 "NO SKIP": retried until it succeeds, after a growing delay (5 s doubling, held at 60 s), the row kept, one failing file never blocking the others. Proposed: the same delay, written into the row as `not_before`. Host edit: it goes into the same build as R2 and C1. | 3.7 |
| **H1** | Disk (4.8 GB free): `target/judge_probe` 515 MB, `target/fixplan` (small), staging 2.3 GB, backups 529 MB, logs 289 MB, `host.log` 62 MB: delete or rotate only on the operator's word. | operator |
| **H2** | Push when told: `git push` of the commits ahead of origin. | operator |
| **H3** | `CHECKLIST.md` entry written (2026-12-30); the edited-not-compiled register's rows for today's edits (W12) are still to write. | docs |
| **F1** | Re-create the live Command Center once: `python3 tools/farm-cc/farm_bootstrap_cc.py --apply --replace` (the operator's call). | operator |
| **F2** | **DONE (`913a34d5`; compiled, not run).** The supervisor names `farm-mcp`. Needs `tools/farm-mcp/` on every machine the host runs on. | 3.5 |
| **F3** | `pyautogui` and `python3-xlib` only on the operator's approval. | operator |
| **F4** | Retire `launch-browser-stack.sh` or turn it into a pointer; give `ozone_marketplace_view` a summary mode (tools). | tools |
| **F5, G1** | The health report's fix list (section 5) and findings (sections 3 and 4): unchanged, the host owners'. | docs |
| **W1** | The two test walks end or resume at the restart. | none |

## 3. The code, to be applied by hand
Every block is the text that was compile-checked. "Before" is the line as it stands today.

### 3.1 R2 and C2: `src/orchestrator/graphs.rs`
Two places build the hook payload (the text graph at about line 357, every other modality at about 385). **R2:** add the second key, with its reason, to each:
```rust
// before                                           // after (text graph; the other payload carries a one-line comment "both keys: see the text hook above")
"graph_id": text_graph_id,                          "graph_id": text_graph_id,
"hook_type": "OnInferRelationships"                 // 2026-12-30: the field is `hook_type` in 9 crates (text, code, image, audio, video, math, chemistry, dna, eeg) and `hook`
                                                    // in the other 18; a pipeline reads its action with a plain serde parse (no alias), so a payload with one key fails in the
                                                    // crates that read the other ("missing field"). Both keys, one value: a serde struct ignores the key it does not name.
                                                    "hook_type": "OnInferRelationships",
                                                    "hook": "OnInferRelationships"
```
**C2's earlier log option: WITHDRAWN on 2026-12-30** (the operator: the seven are to be built, not logged; section 4b). Kept below only as the record of what was considered; **not to be applied**. It logged a "not built" answer under its own words, at `info` (visible), not `debug`:
```rust
// add above `pub(crate) fn pipeline_id_for_modality`
/// 2026-12-30: whether a hook answer says, in the pipeline's own words, that no semantic-hook processing is built for its modality (audio, chemistry, dna, eeg, image, math and
/// video answer this on purpose: `success: false`, nothing done, nothing claimed). The graph's state is not advanced in either case; the line says why.
fn hook_declared_not_built(out: &Result<serde_json::Value, String>) -> bool {
    out.as_ref().map(|v| v.to_string().contains("no semantic-hook processing is built")).unwrap_or(false)
}
// and in each of the two `} else {` branches that carry the existing `tracing::warn!(stage = "4b", ... "semantic hook did not enrich ...")`, insert before it:
} else if hook_declared_not_built(&hook_out) {
    tracing::info!(stage = "4b", graph_id = *graph_id, "semantic hook: this modality's pipeline says no hook is built for it (an honest refusal; state not advanced)");
} else {
```
(For the text branch the id is `*&text_graph_id`. The text that was compile-checked logged this line with `tracing::debug!`; `tracing::info!` is the same macro with another level, and `info` is the level this plan asks for.)

### 3.2 C1: the two-pass host half, core (`adapters.rs`, `file_reader.rs`, `specialist_readers.rs`)
**`src/orchestrator/adapters.rs`**
```rust
// before
/// `graph_enrichment.rs`). 100 = text, 121 = kinematics.
pub(crate) const TWO_PASS_GRAPH_PIPELINES: [u64; 2] = [100, 121];
// after
/// `graph_enrichment.rs`). 2026-12-30 (W1.3c, the host half; the operator decided on 2026-12-18 to extend the split to every pipeline whose crate has an `EnrichGraph`):
/// 100 text, 101 code, 105 math, 106 chemistry, 107 dna, 109 3D, 110 sound, 111 biology, 112 proteomics, 113 haptic, 114 thermal, 115 depth, 116 IMU, 117 geospatial,
/// 118 electromagnetic, 119 BCI, 120 CAD, 121 kinematics, 123 network, 124 radar, 125 sonar, 126 hyperspectral. (Not in the set: 102 image, 103 audio, 104 video, 108 EEG,
/// 122 control, 127 uidocument: no `EnrichGraph`.)
pub(crate) const TWO_PASS_GRAPH_PIPELINES: [u64; 22] = [100, 101, 105, 106, 107, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 123, 124, 125, 126];
```
```rust
// before (in two_pass_graph_created)
    action
        .filter(|a| a.get("type").and_then(|t| t.as_str()) == Some("CreateGraph") && a.get("judge").and_then(|j| j.as_bool()) != Some(true))
        .map(|_| pipeline_id)
// after
    action
        .filter(|a| {
            let kind = a.get("type").and_then(|t| t.as_str());
            // geospatial's place-geocoding action makes a graph of its own and has no `judge` field: its graph is always structural, so its judged pass is always owed
            let creates = kind == Some("CreateGraph") || (pipeline_id == 117 && kind == Some("GeocodeReferences"));
            creates && a.get("judge").and_then(|j| j.as_bool()) != Some(true)
        })
        .map(|_| pipeline_id)
```
In the long `let is_judged = …` expression, **delete** the clause ` || (t == "CreateGraph" && [101, 105, 106, 107, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 123, 124, 125, 126].contains(&pipeline_id))` and add above the `let` a two-line comment: `// 2026-12-30 (W1.3c): the CreateGraph clause that stood in this list is gone. A creation of a two-pass pipeline (TWO_PASS_GRAPH_PIPELINES) is structural, its judged pass is queued; the trailing comment below still describes the older list.` (The trailing comment on that line is left as written: it is stale and says so.)
Tests in the same file (`two_pass_graph_tests`): in `nothing_else_owes_a_judged_pass` replace the two single-pass examples `105` and `101` by `102` (image) and `122` (control), and add:
```rust
/// 2026-12-30 (W1.3c): the set is the 22 pipelines whose crates have an `EnrichGraph`; each owes its judged pass after a structural creation.
#[test]
fn every_pipeline_with_an_enrich_graph_owes_its_judged_pass() {
    let structural = serde_json::json!({ "action": { "type": "CreateGraph", "analysis": {} } });
    for pid in super::TWO_PASS_GRAPH_PIPELINES {
        assert_eq!(two_pass_graph_created(pid, &structural), Some(pid), "pipeline {pid}");
    }
    assert_eq!(super::TWO_PASS_GRAPH_PIPELINES.len(), 22);
    // geospatial's geocoding action makes a graph with no judge field: owed; any other action of geospatial is not a creation
    let geocode = serde_json::json!({ "action": { "type": "GeocodeReferences", "text": "x", "project_id": 1 } });
    assert_eq!(two_pass_graph_created(117, &geocode), Some(117));
    assert_eq!(two_pass_graph_created(105, &geocode), None);
    assert_eq!(two_pass_graph_created(117, &serde_json::json!({ "action": { "type": "ComputeRoute" } })), None);
}
```
**`src/orchestrator/file_reader.rs`**: add above `pub fn create_graph_input`:
```rust
/// 2026-12-30 (master prompt W1.3c, the host half): whether a creation judges inside itself. A two-pass pipeline (`adapters::TWO_PASS_GRAPH_PIPELINES`) states
/// `judge: false`: its `CreateGraph` returns the structural graph at once and its judged pass is queued by the adapter; every other pipeline judges inside its creation.
fn creation_judges_inline(pipeline_id: u64) -> bool {
    !crate::orchestrator::adapters::TWO_PASS_GRAPH_PIPELINES.contains(&pipeline_id)
}
```
and in `create_graph_input` replace each of the five `"judge"` values (`"judge": true` in the two Math payloads, the Wrapped and the Bare payload, and `"judge": pipeline_id != 100` in the TextLike payload) by `"judge": creation_judges_inline(pipeline_id)`; replace the three-line TextLike comment (which says code keeps `true`) by: `// \`judge\` (2026-12-18, master prompt 0.13 B; 2026-12-30, W1.3c): text (100) and code (101) build their graphs in two passes. This payload states \`judge: false\` for them, so \`CreateGraph\` returns the structural graph with no vote and the judged pass is queued by the adapter for the enrichment worker (\`EnrichGraph\`).` In its test, replace the two assertions about 100 and 101 by:
```rust
assert_eq!(input["action"]["judge"], json!(false));
assert_eq!(create_graph_input(101, &json!({"analysis": {"files": 1}}), 5)["action"]["judge"], json!(false));
assert_eq!(create_graph_input(105, &json!({"analysis": {"analysis_type": "Expression"}}), 5)["action"]["judge"], json!(false));
assert_eq!(create_graph_input(106, &json!({"analysis": {}}), 5)["action"]["judge"], json!(false));
assert_eq!(create_graph_input(109, &json!({"analysis": {}}), 5)["judge"], json!(false));
assert_eq!(create_graph_input(102, &json!({"result": {"width": 3}}), 5)["action"]["judge"], json!(true));
assert_eq!(create_graph_input(122, &json!({"analysis": {}}), 5)["judge"], json!(true));
```
**`src/orchestrator/specialist_readers.rs`** (`modality_step_allowed`): `["CreateGraph", "UpdateGraph", "LinkToModality", "TriggerSemanticHook"]` becomes `["CreateGraph", "EnrichGraph", "UpdateGraph", "LinkToModality", "TriggerSemanticHook"]`, and the doc line gains: `; \`EnrichGraph\`, the judged pass, is the enrichment worker's, 2026-12-30`.
**What this changes at run time:** a creation of any of the 20 pipelines that were forced to `judge: true` now returns its structural graph at once and the judged pass runs later in `graph_enrichment.rs`; with no model reachable the graph exists and waits, as the master prompt's 0.13 B intended. **What must be confirmed on the first run:** that each crate's `EnrichGraph` adds every judged site its `CreateGraph(judge: true)` ran (ZCode read each for that, unrun).

### 3.3 C9: biology (optional)
`assets/pipelines/modalities/biology/main.rs`: in the `Analyze { … extract_ecology: bool, }` variant add
```rust
        /// 2026-12-30: the judge flag, as `ReadKgml` and `AnalyzeSpatialTranscriptomics` have it; the host injects it for this action (adapters.rs). Only a KGML pathway file has a judged site here.
        #[serde(default)]
        judge: bool,
```
the arm becomes `BiologyModalityAction::Analyze { data, extract_pathways, extract_cell_types, extract_tissue, extract_organism, extract_ecology, judge } => {` and its KGML line `PathwayFileFormat::KGML => kgml_graph(&executor, file_path, project_id, judge).await, // the call's own flag; absent = false, the documented default (the edges say they were not judged)`. In `adapters.rs` the `Analyze` id list gains `|| pipeline_id == 111`.

### 3.4 C4: the cross-modal link keeps its kind (substrate)
**`src/types/container.rs`**, after `RegisteredTo = 96,`:
```rust
    // 2026-12-30 (cross-modal step C, docs/CROSS_MODAL_EDGE_LINKS_AND_AUTO_RUN_2026-12-15.md section 3): the typed cross-modal sets of the ZSEI spec
    // (developer/ZSEI_ARCHITECTURE_DEEP_DIVE.md, "Relationship types"). A confirmed cross-modal link is written with the kind its evidence states instead of the
    // generic `RelatedTo`. `Implements`, `References` and `ReferencedBy` exist above. Additive: no match on this enum is exhaustive outside this file.
    Describes = 100,
    DescribedBy = 101,
    ImplementedIn = 102,
    VisualizedAs = 103,
    Visualizes = 104,
    SyncedTo = 105,
    SyncedBy = 106,
```
**`src/orchestrator/graph_fanout.rs`**: at the end of `CROSS_EXACT` add `"ImplementedIn", "VisualizedAs", "Visualizes", "SyncedTo", "SyncedBy",` (with a comment: otherwise `ImplementedIn` and `SyncedTo` fall to the Flow prefixes "Implement" and "Sync" and a cross-modal link is listed as a call chain), and in the classifier test after `assert_eq!(classify("ImplementedInCode"), CrossModal);` add `for kind in ["Describes", "DescribedBy", "ImplementedIn", "VisualizedAs", "Visualizes", "SyncedTo", "SyncedBy"] { assert_eq!(classify(kind), CrossModal, "{kind}"); }`.
**`src/orchestrator/cross_modal_nominate.rs`**: `ensure_link` gains the kind; the old body is the `None` case:
```rust
pub(crate) async fn ensure_link(store: &dyn super::StoreAccess, a: u64, b: u64, discovered_via: &str, kind: Option<&str>) -> Result<bool, String> {
    let (forward, reverse) = link_relations(kind);
    let mut added = false;
    for (from, to, relation) in [(a, b, forward), (b, a, reverse)] {
        let container = store.get_container(from).await?.ok_or_else(|| format!("container {from} not found"))?;
        if related_with(&container, to, relation) {
            continue;
        }
        store.add_relationship(from, serde_json::json!({ "target_id": to, "relation_type": relation, "discovered_via": discovered_via })).await?;
        added = true;
    }
    Ok(added)
}

/// The typed cross-modal kinds a confirmed link may carry, each with its inverse (each is a `RelationType` variant). `DepictsSameEntity` is its own inverse;
/// `Renders` and `Locates` are directional with no inverse named, so they are not offered here.
const CROSS_MODAL_KINDS: [(&str, &str); 11] = [
    ("Describes", "DescribedBy"), ("DescribedBy", "Describes"), ("Implements", "ImplementedIn"), ("ImplementedIn", "Implements"),
    ("VisualizedAs", "Visualizes"), ("Visualizes", "VisualizedAs"), ("SyncedTo", "SyncedBy"), ("SyncedBy", "SyncedTo"),
    ("References", "ReferencedBy"), ("ReferencedBy", "References"), ("DepictsSameEntity", "DepictsSameEntity"),
];

/// The relation a confirmed link is written as on each side `(on a, on b)`: the typed kind and its inverse when the evidence states one, else `RelatedTo` on both.
pub(crate) fn link_relations(kind: Option<&str>) -> (&'static str, &'static str) {
    kind.and_then(|k| CROSS_MODAL_KINDS.iter().copied().find(|(f, _)| *f == k)).unwrap_or(("RelatedTo", "RelatedTo"))
}

/// Whether `container` already holds what a link of this relation would add: any edge to `to` for the generic relation (as before), an edge of that very relation for a typed one.
fn related_with(container: &Value, to: u64, relation: &str) -> bool {
    container["local_state"]["context"]["relationships"].as_array().map_or(false, |rs| {
        rs.iter().any(|r| r["target_id"].as_u64() == Some(to) && (relation == "RelatedTo" || r["relation_type"].as_str() == Some(relation)))
    })
}
```
The three callers (`cross_modal_nominate.rs` line ~668, `graph_on_link.rs` ~336, `graphs.rs` ~500) pass a fifth argument `None`: behaviour unchanged until a kind is chosen. A small test module (`typed_link_tests`) checks that `link_relations` returns each kind with its inverse, that every name deserializes as a `RelationType`, and that a typed link is written beside a generic edge while a generic link is not repeated.

### 3.5 F2: `src/mcp_supervisor.rs`
`3281 => Some(facts("browser-farm-mcp", "server.mjs", "OZONE_FARM_PORT")),` becomes `3281 => Some(facts("farm-mcp", "server.mjs", "OZONE_FARM_PORT")),` with a comment line above: `// 2026-12-30: renamed tools/browser-farm-mcp -> tools/farm-mcp; the old directory keeps a one-line forward only for hosts that still name it`. **Dependency:** `tools/farm-mcp/` must exist wherever this host binary runs (the EU VPS, any older tree), or the tool does not start; and the old forwarding entry is no longer started by the supervisor.

### 3.6 C8: `src/zsei/hooks.rs`
Above `use std::collections::HashMap;` add a comment block (no code):
```rust
// LEGACY (2026-12-30), a comment only: this file is NOT compiled. `src/zsei/mod.rs` never declares `mod hooks`, and the host has no `crate::core` or `crate::modalities`
// (the seven graph types it imports are defined nowhere) nor an `OzoneError::Hook`. Nothing calls it. Its four hooks live on in the modality pipelines
// (`TriggerSemanticHook`, 27 crates) with shared validation (`assets/pipelines/shared/semantic_relations.rs`), the judged second pass (`graph_enrich.rs`, `graph_enrichment.rs`)
// and the cross-modal steps (`orchestrator/cross_modal_nominate.rs`, `cross_modal_nodes.rs`). Kept as legacy until the new path has run and been gated
// (docs/MASTER_PROMPT_2026-12-15.md, "Retire the free-list hook"); the ledger of what it did and what replaced it: docs/HOOKS_RS_RETIREMENT_REVIEW_2026-12-30.md.
```

### 3.7 C13: `src/orchestrator/graph_enrichment.rs`, a pause after a failed attempt (**written, not compile-checked**: the host check needs the memory the machine does not have while the old host runs; it is the first thing to check once it does)
The same delay as the cross-modal lanes (`graph_on_link.rs` 536-545): 5 s, doubling, held at 60 s. The wait is written into the row (`not_before`), so it survives a restart and one failing row never holds the others. The module doc's "goes behind the others" gains "and waits".
```rust
// new, below `now_secs()`
/// 2026-12-30 (C13): how long a pass that failed waits before it is asked for again: 5 s doubling, held at 60 s, the growing delay the cross-modal lanes use
/// (`graph_on_link.rs`, operator 2026-11-11 "NO SKIP": retried until it succeeds, never dropped). `failed` is the number of failed attempts so far.
fn retry_delay_secs(failed: usize) -> u64 {
    (5u64.saturating_mul(1u64 << failed.saturating_sub(1).min(4))).min(60)
}

// in `next_row`, after the `let row = match serde_json::from_str::<Value>(&text) { ... };` and before `let asked = ...`
        // 2026-12-30 (C13): a pass that failed waits until its `not_before`; its file stays, so the wait survives a restart
        if row["not_before"].as_u64().unwrap_or(0) > now_secs() {
            continue;
        }

// new, below `next_row`
/// 2026-12-30 (C13): when nothing is due, the soonest time a waiting pass is (a file that cannot be read or parsed is ignored here, as `next_row` leaves it).
fn earliest_wait(data_dir: &Path) -> Option<u64> {
    std::fs::read_dir(queue_dir(data_dir)).into_iter().flatten().flatten()
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("json"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|t| serde_json::from_str::<Value>(&t).ok())
        .filter_map(|r| r["not_before"].as_u64())
        .min()
}
```
```rust
// in `run_one`, the `Err(reason)` branch: after the attempt is pushed, before `write_whole`
            let failed = row["attempts"].as_array().map(|a| a.len()).unwrap_or(1);
            let wait = retry_delay_secs(failed);
            if let Some(obj) = row.as_object_mut() {
                obj.insert("not_before".to_string(), json!(now_secs() + wait));
            }
// and the warning that follows gains the field `retry_in_s = wait,` before its message

// `spawn_worker`, the loop body
            match next_row(&data_dir) {
                Some((path, row)) => run_one(&*executor, &data_dir, &path, row).await,
                None => match earliest_wait(&data_dir) {
                    // nothing is due: sleep until the soonest waiting pass is, or until a new pass is queued
                    Some(at) => {
                        let secs = at.saturating_sub(now_secs()).max(1);
                        tokio::select! { _ = tokio::time::sleep(std::time::Duration::from_secs(secs)) => {}, _ = wake().notified() => {} }
                    }
                    None => wake().notified().await,
                },
            }
```
Two tests in `mod tests`:
```rust
    #[test]
    fn the_delay_grows_from_five_seconds_and_is_held_at_sixty() {
        assert_eq!((1..=7).map(retry_delay_secs).collect::<Vec<u64>>(), vec![5, 10, 20, 40, 60, 60, 60]);
    }

    #[test]
    fn a_failed_pass_waits_for_its_time_and_is_then_taken_again() {
        let dir = temp_dir("waits");
        request(&dir, 100, 5);
        let path = row_path(&dir, 100, 5);
        let mut row: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        row["not_before"] = json!(now_secs() + 30);
        std::fs::write(&path, row.to_string()).unwrap();
        assert!(next_row(&dir).is_none(), "a pass that must wait is not taken");
        assert!(earliest_wait(&dir).unwrap() >= now_secs() + 29);
        row["not_before"] = json!(now_secs().saturating_sub(1));
        std::fs::write(&path, row.to_string()).unwrap();
        assert!(next_row(&dir).is_some(), "when its time has come it is taken again");
        let _ = std::fs::remove_dir_all(&dir);
    }
```
Nothing is dropped: a failing row is never removed, only asked for later; the two existing ordering tests set `attempts` and no `not_before`, so they are unchanged.

### 3.8 W1.3c Findings 13 and 14, the pipeline half (applied by hand, one crate at a time; each built and installed into the live folder at once)
In the judged branch of `CreateGraph` (the code path `EnrichGraph` takes, `into_graph_id`), the 16 template crates returned the REBUILT graph wearing the stored id and dropped the merge report (`graph_enrich::finish` returns it). The arm `Ok(_) => XOutput { success: true, graph_id: Some(existing), graph: Some(final_graph), … }` is now `Ok(report) => XOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), … }` with a two-line comment: the graph returned is the STORED one after the merge (a graph that cannot be read back falls back to the rebuilt one, as before) and the merge report goes out in `query_result`, where the host's enrichment worker (`graph_enrichment.rs`, `run_one`) already looks and records it as the pass's `result`. The 16: depth, 3D, BCI, biology, CAD, electromagnetic, geospatial, haptic, hyperspectral, IMU, network, proteomics, radar, sonar, sound, thermal. **Not touched, on purpose:** text and kinematics (their judged pass writes into the stored graph and rebuilds nothing), code and math (fixed on 12-19 and 12-20, `20f1ae0`, `03d6680`), chemistry and dna (already returned the stored graph). **Status:** built, installed and committed (`9bf5f6c8`): depth (139 s), 3D (202 s), BCI (146 s), biology (298 s); edited with a build still to run: CAD, electromagnetic, geospatial, haptic, hyperspectral, IMU, network, proteomics, radar, sonar, sound, thermal. The node-event guard (15 of these crates read `replaying()` inside the spawned task) is left as it is, recorded in section 0.

### 3.9 C2, the shared helper and the three arms written first
`assets/pipelines/shared/stored_edges.rs` (new, with 4 tests): `append_edges(path, edges, mark_enriched)` reads the stored graph file as JSON at the moment of the write, appends only the edges it does not hold (same two ends and type; no self-loop; both ends must be nodes), numbers them after the largest edge id, refreshes `metadata.edge_count`, sets `metadata.semantic_enriched`, and replaces the file through a temporary name; every other key of the file is kept. `drop_dangling_edges(path)` is the `OnEdgeCompletion` hygiene step. chemistry, dna and math include it and their `trigger_semantic_hook` now: loads the stored graph, runs the crate's own voted `infer_semantic_relationships_validated` over every node, appends the confirmed edges (properties `basis`, `judged: true`, `evidence`, as each crate's graph build writes them), and answers with real counts; `OnEdgeCompletion` drops dangling edges; `OnCrossModalityLink` carries no target in these crates' hook, so it says so and fails (the link is `LinkToModality`'s). Math finds its file through the container's `object_store_path`, as `read_graph_container` does. **Status:** written; each is built and installed as the pipeline loop reaches it.

## 4. Design for the parts that are not coded: keeping the type, and completing an edge
**Why the typed write (step C) matters, from the code.** The container's relation type is a closed enum (`RelationType`) and its `Relation` struct has no other field to hold a kind (an extra JSON field is stripped on the next round trip, a bug the code records for `graph_hops`); the confirmed link wrote `RelatedTo`. `RelatedTo` is classed **Similarity** by `graph_fanout::classify` (weight 0.7; 0.8 in `span_out::relation_weight`), where a typed cross-modal name is **CrossModal** (0.85) and is listed by the digest as a link to another modality. So a judged link between a CAD part and a sentence was packed into context as "similar", and `-RelatedTo->` told a reading model nothing about what the link was. Step D of the plan (traversal across modalities: "which frames show this object, which sound plays then") needs the kind. And the spec's own names (`ImplementedIn`, `SyncedTo`) would have been classed Flow ("Implement", "Sync" prefixes) until the classifier names above.
**The chain, as the cross-modal doc designed it:** A, nominators from stated evidence (no model); B, the judge's yes/no on the real content; C, a typed edge on both containers and the placeholder resolved to the target node (its property keeps the stated evidence); D, traversal. Built today: A and B (`cross_modal_nominate.rs`, `cross_modal_nodes.rs`), and C as a generic write. 3.4 is the substrate for C.
**Next, in order (each read and written by hand; not coded here):**
1. **Choose the kind** in `link_project_graphs` (`cross_modal_nominate.rs` ~line 668) and `graphs.rs` ~500 from the nominators that fired. A table to decide (the names are proposals; the operator or ZCode decides them):

| nominator that fired | kind from A to B | inverse on B |
|---|---|---|
| `mentioned` (A's running text names what B states) | `Describes` | `DescribedBy` |
| `shared_time`, `same_duration` | `SyncedTo` | `SyncedBy` |
| `same_extent`, `same_volume` | `DepictsSameEntity` | `DepictsSameEntity` |
| `shared_port` (code with network) | `Implements` | `ImplementedIn` |
| `shared_place`, `translated_sequence`, `shared_source`, `shared_identifier`, `shared_value`, `shared_keywords`, `shared_topics`, `shared_neighbour`, `already_related` | none: stays the generic `RelatedTo` (a decision, or a new variant such as `Encodes`, is needed first) | |
2. **Ask the typed question** after the generic YES: a strength-N yes/no that carries the same evidence ("does graph A describe graph B?"). YES writes `ensure_link(…, Some(kind))`; NO leaves the generic link, so nothing is lost and no type is claimed without a vote.
3. **The node level:** in `cross_modal_nodes.rs::link_pair` (~line 223) add `"kind"` to the stored `{node, here, graph, target_node, there}` row when the pair's container link is typed, and show it in `edges_from` and `rendered_links` (`<-[Describes]->`), so the reading model sees it.
4. **Resolve the placeholder (this is the edge completion):** when a node link is stored, look in the source graph's file for a placeholder on that node (a self-loop edge of a cross-modal class, a `pending_link:<type>:no-target-node` keyword, or a `CrossModalRef` node) whose type's target modality is the other graph's modality; write that type name as the row's `kind` and mark the row resolved. The link store is the resolution layer (the master prompt says the node links are "the natural source"); no crate's graph file is edited. The typed container write is a `ZSEI::query` write, so the ripple (`graph_events`) fires on it: that is the trigger `OnEdgeCompletion` was meant to have, now carrying the verification that came before it. **Not built (2026-12-30): it needs the operator's decision, not more reading.** The three placeholder forms are per-crate and carry only the placeholder's own type name (`ProvidesJointGeometry`, `ImplementedInCode`, …), never the modality it points at, and nothing in the host maps a placeholder type to a target modality (the crates' comments hold it: 67 types in 24 crates). Two ways: **(A) a table**, placeholder type to target pipeline id, read from the crates' own cross-modal edge enums (about 67 rows), with a test that fails when a crate gains a cross-modal edge name the table lacks: deterministic, no model call, one more reading pass; **(B) a judge**: one yes/no per placeholder on the node ("is the other graph the target of this pending link?"): no table, but a new judge site and a model call per placeholder. Either way the resolution is written in the node-link store (the row gets `placeholder: <type>`), never in a crate's graph file. The container link's typed kind (steps 1 to 3, built) does not wait for this.
5. **Register** one judge call site per typed question (`ZERO_SHOT_CALL_REGISTRY.md`), as the cross-modal doc's open items say.

### 4a. The four hooks of the spec: what each was meant to do and what carries it now (answers "is C3 the replacement for `OnEdgeCompletion`")
`developer/ZSEI_ARCHITECTURE_DEEP_DIVE.md` lines 925 to 939. The host sends one of the four (`OnInferRelationships`, `graphs.rs` 359 and 387); the other three exist in each crate's enum.
| Hook | Meant to | Carried today by | What is missing |
|---|---|---|---|
| `OnGraphCreated` | after a graph is stored, the model adds relations (RelatesTo, Supports, Contradicts, PartOf) | the crates' arm `OnGraphCreated \| OnInferRelationships` (the voted inference; a refused proposal is kept for review); the judged second pass (`EnrichGraph`) runs the same build with the judge on | the seven (4b); the 18 until R2 |
| `OnInferRelationships` | on demand, edges across sentences and paragraphs | the same arm; text's windows | as above |
| `OnCrossModalityLink` | when two graphs are linked, DescribedBy, ImplementedIn, VisualizedAs | the host chooses the pairs and the judge confirms them (`cross_modal_nominate.rs`, `cross_modal_nodes.rs`); the link is written on both containers; the crates' arm writes the container link or records a count | the link's **kind** (C4) |
| `OnEdgeCompletion` | when an edge is complete (both ends exist) the model verifies it and gives a score | *verify*: the vote **before** the write, in the crates that infer (a yes writes; a no or an unreadable answer is kept for review). *Score*: dropped on purpose (no confidence numbers). *Trigger* for an edge inside a graph: its own write (both ends exist then) | the trigger for a **cross-modal** edge whose far end is resolved later: **C3, with C4**. That is the replacement |

### 4b. C2: the seven "not built" hook arms (image 102, audio 103, video 104, math 105, chemistry 106, dna 107, EEG 108)
**What the history says** (ZCode's database, session `sess_058ef844`, read-only; quotes short and checked):
* **11-27, why they refuse.** The arms reported success with zero work and the host marked the graph enriched on that answer (the host's own comment, `graphs.rs` 362-363). ZCode's audit of 12-06 (02:02Z to 02:05Z) found the same stub in text and code ("nothing was ever enriched here"), set the rule "A feature that is not built fails and says so", and then built the text and code hooks for real (`0405552`); the other seven kept the refusal. The seven say so to this day: "no semantic-hook processing is built for this modality: nothing was done (2026-11-27: this reported success with zero work)". That was the honest minimum, not the end state.
* **12-12 07:54Z, ZCode's plan for them, in its words:** "7 gen-1 honest zeros → real: … each has a graph with nodes (content) → build an inference through `semantic_relations::windows_for` + `llm_zero_shot` … + `validate_mapped` → add edges with DerivedFromHook provenance where the graph has an edge structure with provenance; and OnCrossModalityLink → their own `add_relationship` container write. That's a big build: 7 pipelines × (hook real). … Substantial work but required: "if it's awaiting something then build it"." Its to-do list carried "7 gen-1 honest zeros made real" under BUILD 2d until 13:23Z.
* **12-13, what was done:** BUILD 2d was edited for the typed pipelines (`OZONE_WORK_ORDER_AT_LAUNCH_2026-12-13.md` line 63; the ledger row in `STATIC_VS_CALL_SITES_2026-12-05.md`). The seven were not part of it. Since then they appear only in inventories of refusals (`REMAINING_EDITS_BY_MODALITY_2026-12-14.md`, third column; `MODALITY_ACTION_INVENTORY_2026-12-14.md`); the master prompt's W1 to W12, `MASTER_OPEN_ITEMS` and `CARRIED_OPEN_ITEMS` carry no row for them. **An orphaned item, not a decision.**
* **Since 12-12 three of them got the function:** chemistry (3144), dna (3500) and math (4702) each have a voted `infer_semantic_relationships_validated`, called inside their graph build when the judge is on (`run_judge`: chemistry 2953, dna 3377, math 4520).

**What "built" looks like**, copied from the established arm (depth `main.rs` 2606-2643) and chemistry's function (3144-3155):
`OnGraphCreated | OnInferRelationships` (the one the host sends):
1. load the stored graph by id (the crate's `get_graph`);
2. run the crate's voted inference over every node (windows sized to the reading model, `semantic_relations::windows_for`): a proposal needs two nodes that were shown, no self-loop, a relation name the crate's edge enum holds, then a strength-N yes/no; a refused or unreadable one goes to the review store (`judge::record_unresolved`, `model_calls/confetti_catch.jsonl`), never dropped;
3. append each confirmed edge that is not already there (a repeat adds nothing), its `properties` holding `reason` and `basis` (these seven edges have no `provenance` field; text does the same through `properties`);
4. set `metadata.semantic_enriched`, refresh the counts, write the file back the way `update_graph` does (temporary file, rename);
5. answer `HookResult { success: true, nodes_processed, edges_added, annotations_added: 0, errors: [] }`. When no node carries content a relation could be judged on, or no model answered, `success: false` with the reason, so the host keeps the state unadvanced, as it does today.
`OnEdgeCompletion`: drop edges whose ends are gone and say how many (as text does). `OnCrossModalityLink`: record how many cross-modal edges the graph holds (as text does); the link itself is written by `LinkToModality`, which these crates have (the variant carries no target in these seven).

**Per crate** (read from the code):
| crate | already in it | to write |
|---|---|---|
| chemistry 106, dna 107, math 105 | the voted function, `judge`, `semantic_relations`, `get_graph` | the arm only: a call of the function inside steps 1, 3, 4 and 5 |
| audio 103 | `judge`; node `content`, `label`, `time_range`; edges `Contains`, `Precedes`, `Follows`, `Overlaps`, `SimilarTo`, `RelatesTo`; `metadata.semantic_enriched` | the `semantic_relations` include; the function (window, prompt, validate, vote, record the refused) and its resolver (ZSEI name to the crate's edge enum); the arm |
| video 104 | the same, edges `Contains`, `Precedes`, `Follows`, `Overlaps`, `SimilarTo` | as audio |
| EEG 108 | the same, edges `Contains`, `Precedes`, `Follows`, `Overlaps` (no `SimilarTo` or `RelatesTo`: a name it cannot hold is rejected with its original text, visible, not lost) | as audio |
| image 102 | node `content`, `label`, `bounding_box`; edges `Contains`, `PartOf`, `Above`, `Below`, `Overlaps`, `SimilarTo`, `RelatesTo`; the flag | the `judge` and `semantic_relations` includes (it has neither); the function and resolver; the arm |
No schema change anywhere: confirmed edges carry their reason in `properties`, refused ones go to the review store (as chemistry's function already does), the node `annotations` slot stays as it is (C6).
**Order, each crate by hand and on its own** (the 12-18 rule, "all crates 1x1"): chemistry, dna, math (the function exists); then audio, video, EEG, image. For each: claim the file; read the arm, the graph and node types and the function in context; edit; `cargo check` that crate alone under the guard; a test row; commit by explicit path. **Pipelines only**: no host rebuild, each crate promoted on its own. Not in this round: an `EnrichGraph` second pass for image, audio, video and EEG (they are not among the 22).
**After C1** chemistry, dna and math (as the 17 templates already do) run the inference in two places: the judged pass and, from stage 4b, the hook. A repeat adds nothing twice (records kept, edges not duplicated) but the votes are asked twice; accuracy comes before cost, so this is not changed here. A later simplification (the worker marks the host's `graph_states` entry `SemanticEnriched`, C1's remaining sub-item, and stage 4b leaves a graph whose pass is queued alone) is the operator's call.

### 4c. C10: the three `?` in plain words (answers "isn't it supposed to be built")
The `EnrichGraph` arm of chemistry (line 1278), dna (1220) and math (1702) read `enrich_graph(graph_id, judge).await,`. In these crates every arm of the action match yields a pair (a label and a result) and unwraps its call with `?`; `enrich_graph` returns a `Result`, so the arm without `?` did not compile (E0308, found by today's first compile). With `?` the arm hands the pass's own error to the caller, and the host's worker (`graph_enrichment.rs::run_one`, 113-149) treats an error and `success: false` alike: the attempt is noted in the row, the row stays queued. The other shape (swallow the error and answer success) would make the worker delete the row as done and the graph would stay unjudged without a trace.
**Built?** The three arms were written on 12-18/19 with the two-pass change (master prompt 0.13 B) and never compiled; the `?` was a typing slip in that unbuilt code. They compile now (staged binaries: `EnrichGraph` appears 6 times in each of chemistry, dna and math). They have **not run, and cannot yet**: the host asks for a judged pass only for pipelines 100 and 121 (`TWO_PASS_GRAPH_PIPELINES`, `adapters.rs` 45) until C1, and the live pipelines do not contain the action at all (section 0).

## 5. Order, checks, rollback
1. **R1 is done** (section 0). Whatever is to be in the first run is applied **by hand, one place at a time, before the one host build**, in this order: R2 (3.1) → C13 (3.7) → C9 (3.3) → C4 (3.4) → F2 (3.5) → C8 (3.6) → **C1 last, in its own commit** (3.2 and its remaining sub-items, read and written one at a time). `cargo check` of the host after each group (about a minute and about 3 GB: it needs the guard's room, which the old host and Firefox hold today). Commit each group by explicit path with the commit text saying what compiled and what did not run.
2. Then **one** host build; then stop the old host; then **R3** (promote the 60 pipelines, atomic renames, backups already in `target/backups_20261230`); then **R4**, the operator's start. Never the new host on the old pipelines (section 0).
3. **C2 (4b) is pipelines only and independent of the host build**: before the first run if the operator wants it in, otherwise after it; each crate gets its own check and its own promote.
4. Rollback: a group is a handful of lines in named places; undoing one is a revert commit **only on the operator's word** (never a checkout, never a reset). The old host binary and the live pipelines are in `target/backups_20261230`.
5. After the restart, the watch list R5; then C3/C4 steps 1 to 5 of section 4; then ZCode's W-list (section 1).

## 6. What the operator decides (nothing here is done)
R1: done by the operator's own build; a second build only if R2, C13, C1 (and C4, C9, F2) are to be in the first run, and then its room (the cap, and Firefox or the old host). R2 (yes/no). **C13 (yes/no; new).** C1 (yes/no; it is the 2026-12-18 decision; last; its remaining sub-items one at a time). **C2: decided, build the seven; the operator says when (before the first run or after it).** C4 (the kind table and the typed question). C5 (leave). **C6 and C7: decided (leave); the operator may overrule.** C9 (optional). F1, F2 (and the dependency on `tools/farm-mcp/` everywhere), F3; H1, H2.
