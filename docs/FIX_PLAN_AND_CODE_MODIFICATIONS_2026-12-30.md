# The fix plan with the code to write, item by item (2026-12-30). Nothing in this document is applied.

**How this is meant to be used.** The operator's ruling (master prompt 0.14, 2026-12-18/19): no scripts for code edits; each place read in its own context and changed by hand, one at a time; nothing dropped. So this document gives **every change as written code with its before and after**, to be applied by hand with the editing tool **only after the operator's word**: claim the file (`file_claim`), read the function it sits in, make the edit, `git diff` it, release the claim; compile after each group; commit by explicit path. A first version of this plan was a generated patch series; the operator rejected it and it is withdrawn (`NOTHING_DROPPED_REVIEW_2026-12-30.md`, sections 1 and 4). The code below was **compile-checked** in a scratch copy of the host crate (`target/fixplan/base`, git-ignored): biology `cargo check` OK; host `cargo check` 0 errors; host `cargo check --tests` 0 errors. The scratch copy is only the proof that this text compiles; it is not the way the change is made.

Evidence for every item is in `FINAL_REVIEW_2026-12-30.md` (section 4 table, same ids). Reviews it rests on: `HOOKS_RS_RETIREMENT_REVIEW_2026-12-30.md`, `NOTHING_DROPPED_REVIEW_2026-12-30.md`, `BUILD_ERRORS_ORIGINS_AND_TRANSCRIPT_INSIGHTS_2026-12-30.md`.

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
| **R1** | Give the host build room. Close Firefox (it holds at least 1.3 GB) or stop the old host; then run the host build with the cap raised: `OZONE_BUILD_NEED_MB=4800 OZONE_BUILD_MAX_MB=5200 tools/build_guarded.sh . build --release --offline --locked` (the guard's own knobs; swap stays off for the build; the build scope is first in line for the kernel's OOM killer; a disk and memory watchdog stops it at 1,200 MB disk or 400 MB memory). It took 24 min on 12-01. The cap is the operator's to raise. | command |
| **R2** | Send both keys in the two stage-4b hook payloads. | 3.1 |
| **R3** | After R1 succeeds and only then: for each of the 60 names, `install -m 755 target/pipelines_stage/release/NAME target/pipelines/release/NAME.tmp && mv -f target/pipelines/release/NAME.tmp target/pipelines/release/NAME` (atomic renames; the backups of the old host binary and the live pipelines are in `target/backups_20261230`). | command |
| **R4** | Restart the host. The operator's. | none |
| **R5** | Watch list for the first run: re-expansion (too many or too few appended steps); math nominations n(n-1) with the judge on; `proof_technique` `Unknown`; the host logs "semantic hook did not enrich" (with the pipeline's own error) and `graph_enrichment` logs "judged pass done" or "did not run; it stays queued"; compare a graph's judged fields after the worker's pass. | none |
| **C1** | The two-pass host half for the 22: constant, forced clause, file-reader flags, geospatial's `GeocodeReferences`, a blueprint step may not run `EnrichGraph`, tests. Still to be read and written one at a time (W1.3c's remaining sub-items, **not coded here**): the host's own `graph_states` entry becoming `SemanticEnriched` when a judged pass is written; what the host does on `/orchestration/node-event` (the crates' guard sits inside the spawned task); Finding 13 (the host reads no `save_error`; the worker records `result: null`; a merge report reaches no walk); Finding 14 for the 20 template crates (return the stored graph after the merge). | 3.2 |
| **C2** | Optional. Today a "not built" hook answer from seven modalities logs a warning each walk. Either leave it (nothing dropped, the signal stays), or log it at `info` under its own words. **Not at `debug`**: that would hide a signal. Alternative that changes no host code: wire the seven crates' arms to the validated inference (chemistry, dna and math already have it in their graph build). | 3.1 (second block) |
| **C3** | Fire a check when a cross-modal edge becomes complete: resolve the per-crate placeholder (self-loop edge, `pending_link:<type>:no-target-node` keyword, or `CrossModalRef` node) to the real target node after a node link is confirmed. Design in 4. | design |
| **C4** | Keep the link's kind. Substrate in 3.4 (seven `RelationType` variants, classifier names, `ensure_link` with a kind and its inverse); the choice of the kind and the node-level kind in 4. | 3.4, 4 |
| **C5** | **No code change recommended.** Extending the shared `ZSEI_RELATIONS` with `Supports` (or `Extends`, `Specializes`, `Generalizes`) would let the validator accept a name that 19 of the 20 validating crates' resolvers cannot place: only 3D's resolver has a `"Supports" =>` arm. Each modality that needs one adds it to its own resolver and edge enum, read in its own code. | decision |
| **C6** | `semantic_role`: decide. Leave dropped (free text, no evidence, no yes/no), or carry as a per-node label that a strength-N vote confirms, written beside the node (a judged field, as `grammar_type` is in text). | decision |
| **C7** | Relation inference for chosen node pairs: add a pair-list action beside the whole-graph hook (as code's `NominateAndJudge` does), in the crates that want it. | decision |
| **C8** | `hooks.rs` stays legacy and unwired; add the legacy note at its head (a comment, no code). | 3.6 |
| **C9** | Optional. `judge` on biology's `Analyze` and `111` in the host's `Analyze` list. | 3.3 |
| **C10** | The three `?` edits stay (decided). Reviewed: `NOTHING_DROPPED_REVIEW` 2.4. | none |
| **C11** | Test code: `cargo check --release --offline --locked --tests` for each crate and the host. The host's test code already compiles (0 errors, in the scratch copy with the edits of section 3). The 60 crates' test code has not been compiled. Then the tests themselves, which the operator has put after the fixes. | command |
| **C12** | None. | none |
| **H1** | Disk (4.8 GB free): `target/judge_probe` 515 MB, `target/fixplan` (small), staging 2.3 GB, backups 529 MB, logs 289 MB, `host.log` 62 MB: delete or rotate only on the operator's word. | operator |
| **H2** | Push when told: `git push` of the commits ahead of origin. | operator |
| **H3** | `CHECKLIST.md` entry written (2026-12-30); the edited-not-compiled register's rows for today's edits (W12) are still to write. | docs |
| **F1** | Re-create the live Command Center once: `python3 tools/farm-cc/farm_bootstrap_cc.py --apply --replace` (the operator's call). | operator |
| **F2** | The supervisor names `farm-mcp`. Needs `tools/farm-mcp/` on every machine the host runs on. | 3.5 |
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
**C2 (optional; leave the warning if in doubt).** A "not built" answer logged under its own words, at `info` (visible), not `debug`:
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
4. **Resolve the placeholder (this is the edge completion):** when a node link is stored, look in the source graph's file for a placeholder on that node (a self-loop edge of a cross-modal class, a `pending_link:<type>:no-target-node` keyword, or a `CrossModalRef` node) whose type's target modality is the other graph's modality; write that type name as the row's `kind` and mark the row resolved. The link store is the resolution layer (the master prompt says the node links are "the natural source"); no crate's graph file is edited. The typed container write is a `ZSEI::query` write, so the ripple (`graph_events`) fires on it: that is the trigger `OnEdgeCompletion` was meant to have, now carrying the verification that came before it.
5. **Register** one judge call site per typed question (`ZERO_SHOT_CALL_REGISTRY.md`), as the cross-modal doc's open items say.

## 5. Order, checks, rollback
1. Decide R1; do R2 (and C1, C4 if wanted) in the **same host build**; R3; the operator restarts (R4).
2. Apply by hand in this order, compiling after each group (`cargo check` of the host about a minute; `--tests` about a minute): R2 (3.1) → C1 (3.2) → C9 (3.3) → C4 (3.4) → F2 (3.5) → C8 (3.6). Commit each group by explicit path with the commit text saying what compiled and what did not run.
3. Every group is a handful of lines in named places; `git revert <commit>` undoes a group. The old host binary and the live pipelines are in `target/backups_20261230`.
4. After the restart, the watch list R5; then C3/C4 steps 1 to 5 of section 4; then ZCode's W-list (section 1).

## 6. What the operator decides (nothing here is done)
R1 (the cap, and Firefox or the old host); R2 (yes/no); C1 (yes/no, it is the 2026-12-18 decision, its remaining sub-items one at a time); C2 (leave, or `info`); C4 (the kind table and the typed question); C5 (leave); C6, C7 (carry or leave); C9 (optional); F1, F2 (and the dependency on `tools/farm-mcp/` everywhere), F3; H1, H2.
