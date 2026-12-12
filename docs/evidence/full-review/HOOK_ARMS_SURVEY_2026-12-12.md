# Hook arms in the 27 pipelines — a read-only survey (2026-12-12)

**What this is:** the map of every `TriggerSemanticHook` arm, `LinkToModality` arm and `AGIActivity` answer in the 27 modality pipelines, made as the design input for BUILD 2d (the hook families of the register: 18 `OnGraphCreated` arms, 17 `OnCrossModalityLink` arms, 18 `AGIActivity` answers, and control `OnInferRelationships`).

**How it was made:** by one background agent working read-only (it edited no file, ran no git or cargo command, and did not touch `.ozone-context/`). By its completion notice: 91 tool uses, 6,578,423 subagent tokens, 18,688 s from launch to completion. It was launched 2026-12-11 and completed 2026-12-12 03:34 AST, running through the window in which the plan's five-hour usage limit stopped the nine implementing agents.

**How to read it:** it is the agent's report as it stood when it finished, unchanged below this header. Line numbers are as read that night. The tree has moved since (`eeg`, `network`, `IMU`, `depth`, `control` and `dna` were edited after the WIP capture `a376815`; `text/main.rs` grew while the survey ran, as the report itself notes), so a line number here locates an arm to read, not a fact to cite: **every arm is re-read before BUILD 2d edits it.** Nothing in this report has been compiled or run.

**The facts BUILD 2d rests on, as the report states them:**

- Two generations. 18 pipelines have a typed hook enum `<X>SemanticHook` with the same four variants (`OnGraphCreated`, `OnInferRelationships`, `OnEdgeCompletion`, `OnCrossModalityLink { target_modality, target_graph_id }`) and a typed graph; 9 have the shared `ZSEIHookType` (audio, chemistry, dna, eeg, image, math, video, code, text).
- In all 18 typed pipelines `OnGraphCreated` sets the state to `SemanticEnriched` and does nothing else. In 17 `OnInferRelationships` runs the validated inference; control alone runs the unvalidated one and its graph has no zero-shot fields.
- In all 18 `AGIActivity` answers a constant `{"is_active": false}` (three add `"activity": null`). None reads the graph.
- `OnCrossModalityLink` writes a version note; network alone also pushes a cross-modal node and a typed edge. None of the 18 writes the container-level relation that its own `LinkToModality` writes (15 through `shared/link_handler.rs`, kinematics, CAD and 3D through their own `add_cross_modal_relationship`).
- Of the 9 `ZSEIHookType` pipelines, 7 answer an honest zero (audio, chemistry, dna, eeg, image, math, video: `success: false`, "no semantic-hook processing is built for this modality"); code and text run a real inference. None of the 9 has an `AGIActivity` query.

---

Survey complete (read-only; no files edited, no git/cargo commands run, `.ozone-context/` untouched). All paths below are under `/home/rebornbeat/Projects/Ozone-Studio/assets/pipelines/modalities/` — each pipeline file is `<name>/main.rs`. Line numbers are as read 2026-12-12; exception: `text/main.rs` is being edited concurrently (it grew 10216→11349 lines during the survey; its numbers are from the last read and are volatile).

# Set membership

All 27 pipelines have a `TriggerSemanticHook` action arm. Two generations:

- **Generation 2 — typed hook enum `<X>SemanticHook` + typed graph struct (18):** 3D, BCI, biology, CAD, control, depth, electromagnetic (EM), geospatial (Geo), haptic, hyperspectral, IMU, kinematics, network, proteomics, radar, sonar, sound, thermal.
- **Generation 1 — shared `ZSEIHookType` enum (9):** audio, chemistry, dna, eeg, image, math, video, code, text.

**AGIActivity without `TriggerSemanticHook`: none. `TriggerSemanticHook` without `AGIActivity`: audio, chemistry, code, dna, eeg, image, math, video, text** (text has `TextGraphQuery` struct, no AGIActivity variant; code's `ZSEIHookType` hook arm exists, no query enum with AGIActivity).

---

# PART 1 — the 18 typed-hook pipelines

All 18 hook enums have exactly the same 4 variants: `OnGraphCreated`, `OnInferRelationships`, `OnEdgeCompletion`, `OnCrossModalityLink { target_modality: String, target_graph_id: u64 }` (radar formats the payload variant over 3 lines). All 18 hook enums derive `#[derive(Debug, Clone, Serialize, Deserialize)]`. No variant carries other data. Action arm is always `<X>ModalityAction::TriggerSemanticHook { graph_id, hook }` (sound: `SoundReconstructionAction::...`).

## kinematics (`kinematics/main.rs`)

**A.** `KinematicsSemanticHook` at :987–992. Variants: `OnGraphCreated, OnInferRelationships, OnEdgeCompletion, OnCrossModalityLink { target_modality: String, target_graph_id: u64 }`.
**B.** Arm :3251–3294. Bodies:
- `OnGraphCreated` (:3255–3257):
```rust
KinematicsSemanticHook::OnGraphCreated => {
    graph.state = GraphStateType::SemanticEnriched;
}
```
- `OnInferRelationships` (:3258–3276): calls `executor.infer_semantic_relationships_validated(&graph.nodes)`, then:
```rust
graph.zero_shot_relations.extend(zs.accepted);
graph.zero_shot_rejected.extend(zs.rejected);
let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
for (from, to, etype, reason) in new_edges {
    if valid.contains(&from) && valid.contains(&to) && from != to {
        graph.edges.push(KinematicsGraphEdge {
            edge_id: next_eid, from_node: from, to_node: to,
            edge_type: etype, weight: 1.0,
            provenance: EdgeProvenance::DerivedFromHook, version: 1,
            properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p },
            ..Default::default()
        });
        next_eid += 1;
    }
}
```
- `OnEdgeCompletion` (:3277–3280):
```rust
let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
```
- `OnCrossModalityLink` (:3281–3289):
```rust
graph.state = GraphStateType::CrossLinked;
graph.version += 1;
graph.version_notes.push(VersionNote {
    version: graph.version,
    note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id),
    step_index: None, timestamp: now.clone(), change_type: ChangeType::CrossLinked,
});
```
- After the match (:3291–3293): `graph.updated_at = now; executor.save_graph(&graph)?; Ok(KinematicsModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`
**C.** `infer_semantic_relationships` :1204–1206 (`async fn infer_semantic_relationships(&self, nodes: &[KinematicsGraphNode]) -> Vec<(u64, u64, KinematicsEdgeType, String)>` — wraps validated, returns `.0`); **validated:** `infer_semantic_relationships_validated` :1208–1223 (`async fn infer_semantic_relationships_validated(&self, nodes: &[KinematicsGraphNode]) -> (Vec<(u64, u64, KinematicsEdgeType, String)>, semantic_relations::Validated)`) — windows via `semantic_relations::windows_for(&nodes.iter().map(|n| n.content.len())…)`, calls `infer_semantic_relationships_window` :1225–1274 (returns `(Vec<…>, Validated)`, uses `llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens())` and `semantic_relations::validate_mapped`). **Both** the `OnInferRelationships` arm (:3259) and `create_graph` (:2090, `async fn create_graph(executor: &PipelineExecutor, analysis: KinematicsAnalysisResult, project_id: u64) -> KinematicsModalityOutput` :1532) call the **validated** one.
**D.** Graph struct `KinematicsGraph` :952–966 has `#[serde(default)] pub zero_shot_relations: Vec<semantic_relations::AcceptedRelation>` :963 and `pub zero_shot_rejected: Vec<semantic_relations::RejectedRelation>` :965. Edge enum `KinematicsEdgeType` :885–932 derives `#[derive(Debug, Clone, Serialize, Deserialize, Default)]` (:884) — **no `PartialEq`, no `Copy`**. Mapper: `fn map_kin_edge_str(s: &str) -> KinematicsEdgeType` :1301 (fallback `_ => Affects`).
**E.** Node enum `KinematicsNodeType::CrossModalRef` :833. Cross-modal EDGE variants + strings in `map_kin_edge_str`: `MapsToArmatureIn3D`→"MapsToArmatureIn3D" :920, `JointGeometryFromCAD` :921, `FeedsControlSystem` :922, `MotorImageryFromBCI` :923, `JointAngleFromIMU` :924, `BiomechanicalContext` :925. **No generic cross-modal edge variant** (genericity lives at the container level: `RelatedTo`). `async fn zsei_query(query: serde_json::Value) -> Result<serde_json::Value, String>` :1345. `async fn add_cross_modal_relationship(container_id: u64, target_id: u64) -> Result<(), String>` :1371 (idempotent `RelatedTo`/`Manual` container write via zsei_query). `fn other_graph(prefix: &str, id: u64) -> Result<serde_json::Value, String>` :1467 — reads `graphs/{prefix}_{id}.json` under `OZONE_ZSEI_DATA_DIR`; callers use prefixes `"cad"` (:1475) and `"3d_graph"` (:1489). **`mod link_handler`: absent** (kinematics predates it). `LinkToModality` arm :3177–3214 (typed `KinCrossModalLink` :302–309 → same-named `KinematicsEdgeType`; pushes `CrossModalRef` node + edge from root with `EdgeProvenance::DerivedFromCrossModal`; sets `CrossLinked`, bumps version, then `add_cross_modal_relationship(graph_id, target_graph_id).await?; add_cross_modal_relationship(target_graph_id, graph_id).await?;` :3211–3212).
**F.** `KinematicsGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :3165. Graph activity/history fields: `state: GraphStateType` :958, `state_history: Vec<GraphStateTransition>` :959 (`GraphStateTransition { from, to, timestamp, triggered_by_step: Option<u32> }` :1057–1058), `created_at`/`updated_at` :960, `version: u32` + `version_notes: Vec<VersionNote>` :961 (`VersionNote { version: u32, note: String, step_index: Option<u32>, timestamp: String, change_type: ChangeType }` :1045; `ChangeType { Created, Updated, CrossLinked, EnrichedBySemantic, EnrichedByHook, RolledBack, Finalized }` :1047), `zero_shot_relations`/`zero_shot_rejected` :963/:965. Node fields `created_by_step: Option<u32>` :868, `updated_by_step: Option<u32>` :869; edge has `created_by_step: Option<u32>` :941. `EdgeProvenance` :1049–1054: `Unknown, DerivedFromPrompt, DerivedFromChunk(u32), DerivedFromChunkGraph(u64), DerivedFromModalityGraph(u64), DerivedFromFile(String), DerivedFromAMT, DerivedFromBlueprint(u32), DerivedFromMethodology(u64), DerivedFromCrossModal, DerivedFromHook, VersionOf(u32), ForkedFrom(u64)`.
**G.** `KinematicsModalityOutput` :1020–1036; `pub query_result: Option<serde_json::Value>` :1033.
**H.** Reference implementation; all structural differences below are stated relative to this.

## 3D (`3D/main.rs`)

**A.** `ThreeDSemanticHook` :1177–1182. Same 4 variants.
**B.** Arm :3923–3956. Identical shape to kinematics except `OnInferRelationships` uses the **dedup** form (:3929–3931):
```rust
let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
// Keep this run's accepted and rejected records; exact repeats are not appended twice.
for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
```
`OnGraphCreated` is one-line (`=> { graph.state = GraphStateType::SemanticEnriched; }`), `OnEdgeCompletion` plain retain, `OnCrossModalityLink` standard. Returns `Ok(ThreeDModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `infer_semantic_relationships` :1627, **validated** :1631, window :1648 (same shape as kinematics). `create_graph` (:1901, takes `judge: run_judge` param) calls validated at :2565 (`let (inferred, zs_sem) = executor.infer_semantic_relationships_validated(&nodes).await;`); arm :3929 validated. **Extra:** `infer_spatial_relationships` :1704 and `infer_spatial_relationships_validated(&self, objects: &[&ThreeDGraphNode]) -> (Vec<(u64, u64, ThreeDEdgeType)>, semantic_relations::Validated)` :1712 (3-tuple legacy, no reason string), used by `HeadlessProcess::ComputeSpatial` :3991.
**D.** `ThreeDGraph` :1355–1370: `zero_shot_relations`/`zero_shot_rejected` :1367/:1369 (same types, `#[serde(default)]`); also extra field `up_axis: Option<String>`. Edge enum `ThreeDEdgeType` :1269–1345 derives `Debug, Clone, Serialize, Deserialize, Default` :1268 — no `PartialEq`/`Copy`. Mapper `fn map_3d_edge_str(s: &str) -> ThreeDEdgeType` :1834.
**E.** `ThreeDNodeType::CrossModalRef` :1207. Cross-modal edge variants :1307–1327: `DescribedByText, ImplementedInCode, VisualizedAsImage, ParametricGeneratesMesh, ExportsToURDF, ExportsToMJCF, SoundDescribes, KinematicChainOf, ControlledBy, FusedFromDepth, FusedFromRadar, FusedFromSonar, FusedFromSensor, ThermalSurface, HapticContact, GeoReferenced, MaterialFrom126`. Strings present in `map_3d_edge_str` only for: `DescribedByText, ImplementedInCode, ParametricGeneratesMesh, KinematicChainOf, ControlledBy, FusedFromDepth, FusedFromRadar, FusedFromSonar, FusedFromSensor, GeoReferenced` (i.e. `ExportsToURDF, ExportsToMJCF, SoundDescribes, VisualizedAsImage, ThermalSurface, HapticContact, MaterialFrom126` are **unmapped**). `FusedFromSensor` is the nearest to a generic sensor variant ("a point cloud from any other sensor; the sensor is stated in the edge's properties"), but there is **no purely-generic "linked to another graph" edge variant** in any of the 18. `zsei_query`: **absent** (3D posts to `/zsei/query` directly, see `persist_zsei`/`add_cross_modal_relationship`). `add_cross_modal_relationship` is an **executor method**: `async fn add_cross_modal_relationship(&self, container_id: u64, target_id: u64) -> Result<(), String>` :1512. `other_graph`: absent. `mod link_handler`: absent. `LinkToModality` arm :3727–3769: typed `CrossModalLinkType` :1113–1126 (12 variants incl. `DepthFused`, `ThermalSurface`, `HapticContact`, `GeoReferenced`), pushes `CrossModalRef` node, edge `from_node: graph.root_node_id`, then `executor.add_cross_modal_relationship(graph_id, target_graph_id).await?; executor.add_cross_modal_relationship(target_graph_id, graph_id).await?;` :3765–3766.
**F.** `ThreeDGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :3521. Graph fields as kinematics (+`up_axis`). Node `created_by_step`/`updated_by_step` present. `EdgeProvenance` :1409–1418 = kinematics' **plus `ComputedFromGeometry`** ("Computed by geometry (world-space boxes), not inferred by a model.").
**G.** `ThreeDModalityOutput` :1377; `query_result: Option<serde_json::Value>` present.
**H.** Spatial-inference pair with 3-tuple legacy; `ComputedFromGeometry` provenance; `up_axis`; direct-reqwest ZSEI (no `zsei_query` helper).

## BCI (`BCI/main.rs`)

**A.** `BCISemanticHook` :1042–1047. Same 4 variants.
**B.** Arm :2964–3024. `OnGraphCreated` 3-line block (as kinematics). `OnInferRelationships` :2971–3000: validated call + **dedup** form (same text as 3D :3930–3931), then multi-line edge push with `"reason"` property. `OnEdgeCompletion` :3001–3014 — **differs**: keeps cross-modal self-loops:
```rust
let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
// Retain self-loops only for known cross-modal edge types
graph.edges.retain(|e| {
    if e.from_node == e.to_node {
        matches!(e.edge_type,
            BCIEdgeType::CommandsKinematicJoint |
            BCIEdgeType::FeedsControlSystem |
            BCIEdgeType::Controls3DAvatar |
            BCIEdgeType::ExtendedFromEEGGraph |
            BCIEdgeType::FiredIn
        )
    } else {
        valid.contains(&e.from_node) && valid.contains(&e.to_node)
    }
});
```
`OnCrossModalityLink` standard (multi-line VersionNote). Returns `Ok(BCIModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `infer_semantic_relationships` :1444, **validated** :1448, window :1465. `create_graph` :1599 calls validated :2048; arm :2972 validated.
**D.** `BCIGraph` has `zero_shot_relations` :1017 / `zero_shot_rejected` :1019 (same types). Edge enum `BCIEdgeType` :947 derives `Debug, Clone, Serialize, Deserialize, Default` :946 — no `PartialEq`/`Copy`. Mapper `fn map_bci_edge_str` :1562 (fallback `_ => Affects`).
**E.** **No `CrossModalRef` node variant** (absent from `BCINodeType`). Cross-modal edge variants :983–992: `CommandsKinematicJoint` ("BCI command → kinematics joint (121)"), `FeedsControlSystem` (:122), `Controls3DAvatar` (:109), `ExtendedFromEEGGraph` (EEG :108). Strings in mapper: `"CommandsKinematicJoint"`, `"FeedsControlSystem"`, `"Controls3DAvatar"`, `"ExtendedFromEEGGraph"`. No generic variant. `async fn zsei_query` :2092. `add_cross_modal_relationship`: absent (replaced by shared module). `other_graph`: absent. **`mod link_handler` :29–30.** `LinkToModality` arm :2195–2203 (action def :64: `LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value }`):
```rust
match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
    Ok(outcome) => Ok(BCIModalityOutput {
        success: true,
        link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
        ..Default::default()
    }),
    Err(e) => Ok(BCIModalityOutput { success: false, error: Some(e), ..Default::default() }),
}
```
**F.** `BCIGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :2952. Graph/node history fields as kinematics. `EdgeProvenance` :1137 (same 13 variants as kinematics), `GraphStateType` :1146 same.
**G.** `BCIModalityOutput` :1094; `query_result: Option<serde_json::Value>`; also `link_result: Option<serde_json::Value>` :1123 area.
**H.** Self-loop-retaining `OnEdgeCompletion`; link_handler LinkToModality (no in-graph CrossModalRef write).

## biology (`biology/main.rs`)

**A.** `BiologySemanticHook` :1125–1130. Same 4 variants.
**B.** Arm :3628–3661. Byte-shape identical to **3D's** arm (dedup zero_shot form, one-line `OnGraphCreated`, plain `OnEdgeCompletion`, standard `OnCrossModalityLink`) with `BiologySemanticHook`/`BiologyGraphEdge`/`BiologyModalityOutput` substituted (quoted in full in my extract; the edge push is the single-line style like 3D's). Returns `Ok(BiologyModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `infer_semantic_relationships` :1405, **validated** :1409, window :1426. `create_graph` :2553 calls validated :3158; arm :3634 validated.
**D.** `BiologyGraph` `zero_shot_relations` :1101 / `zero_shot_rejected` :1103. Edge enum `BiologyEdgeType` :995 derives `Debug, Clone, Serialize, Deserialize, Default` :994. Mapper `fn map_bio_edge_str` :1588.
**E.** `BiologyNodeType::CrossModalRef` :950. Cross-modal edge variants :1049–1064: `GenomicSequenceIn` (DNA :107), `StructureIn112` (proteomics :112), `ChemistryOf` (:106), `MetabolicHeatIn` (thermal :114), `AcousticSignatureIn` (sonar/sound :125/110), `VegetationSignalIn` (HSI :126), `GeospatialLocation` (:117). **None of these appear in `map_bio_edge_str`** (mapper maps only internal + universal names; no cross-modal strings). No generic variant. `async fn zsei_query` :1647. `add_cross_modal_relationship`/`other_graph`: absent. **`mod link_handler` :38–39.** `LinkToModality` arm :3218–3227 = BCI form (link_handler, no in-graph node).
**F.** `BiologyGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :3598. History fields as kinematics; `EdgeProvenance` :1204 same as kinematics.
**G.** `BiologyModalityOutput` :1174; `query_result: Option<serde_json::Value>`; `link_result` field present.
**H.** Nothing beyond the BCI-style link_handler arm.

## CAD (`CAD/main.rs`)

**A.** `CADSemanticHook` :998–1003. Same 4 variants.
**B.** Arm :3415–3448. Identical shape to 3D/biology (dedup zero_shot form; one-line `OnGraphCreated`; plain `OnEdgeCompletion`; standard `OnCrossModalityLink`; single-line edge push). Returns `Ok(CADModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `infer_semantic_relationships` :1194, **validated** :1198, window :1215. `create_graph` :1500 (signature `async fn create_graph(executor: &PipelineExecutor, analysis: CADAnalysisResult, project_id: u64, run_judge: bool) -> CADModalityOutput`) calls validated :2065; arm :3421 validated.
**D.** `CADGraph` `zero_shot_relations` :974 / `zero_shot_rejected` :976. Edge enum `CADEdgeType` :892 derives `Debug, Clone, Serialize, Deserialize, Default` :891. Mapper `fn map_cad_edge_str` :1334.
**E.** `CADNodeType::CrossModalRef` :840. Cross-modal edge variants :928–933: `ParametricGeneratesMesh` (:109), `ProvidesJointGeometry` (kinematics :121), `ProvidesActuatorSpec` (control :122), `MaterialComposedOf` (chemistry :106), `MaterialIdentifiedBy` (← hyperspectral :126). Mapper strings present: `"ParametricGeneratesMesh"`, `"ProvidesJointGeometry"`, `"ProvidesActuatorSpec"`; **`MaterialComposedOf` and `MaterialIdentifiedBy` are unmapped**. No generic variant. `async fn zsei_query` :1378; `async fn add_cross_modal_relationship(container_id: u64, target_id: u64) -> Result<(), String>` :1403 (standalone, zsei_query-based). `other_graph`: absent. `mod link_handler`: absent. `LinkToModality` arm :3271–3302: typed `CADCrossModalLink` :151–157 (`GeneratesMeshIn3D, ProvidesJointGeometry, ProvidesActuatorSpec, MaterialFrom106, MaterialIdentifiedBy126`) → same-named `CADEdgeType`s; CrossModalRef node; then `add_cross_modal_relationship(graph_id, target_graph_id).await?; add_cross_modal_relationship(target_graph_id, graph_id).await?;` :3299–3300.
**F.** `CADGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :3368. History fields as kinematics; `EdgeProvenance` :1050 same.
**G.** `CADModalityOutput` :1021; `query_result: Option<serde_json::Value>` present.
**H.** `create_graph` carries a `run_judge` parameter.

## control (`control/main.rs`) — the one legacy outlier

**A.** `ControlSemanticHook` :1076–1081. Same 4 variants.
**B.** Arm :3214–3244. **`OnInferRelationships` is the only one of the 18 that calls the UNVALIDATED fn** (:3220):
```rust
ControlSemanticHook::OnInferRelationships => {
    let new_edges = executor.infer_semantic_relationships(&graph.nodes).await;
    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
    for (from, to, etype, reason) in new_edges {
        if valid.contains(&from) && valid.contains(&to) && from != to {
            graph.edges.push(ControlGraphEdge { edge_id: next_eid, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
            next_eid += 1;
        }
    }
}
```
No zero_shot updates at all in the arm. `OnEdgeCompletion` **retains self-loops unconditionally**: `graph.edges.retain(|e| e.from_node == e.to_node || (valid.contains(&e.from_node) && valid.contains(&e.to_node)));` :3236. `OnGraphCreated` one-line, `OnCrossModalityLink` standard. Returns `Ok(ControlModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** **No validated function exists.** `async fn infer_semantic_relationships(&self, nodes: &[ControlGraphNode]) -> Vec<(u64, u64, ControlEdgeType, String)>` :1260 (windows via `semantic_relations::windows_for`, dedups (from,to)); `async fn infer_semantic_relationships_window(&self, nodes: &[ControlGraphNode]) -> Vec<(u64, u64, ControlEdgeType, String)>` :1272 (plain Vec; prompt asks for `"relation"`/`"evidence"` but nothing is judged). `create_graph` :1693 calls the legacy fn :2282. Arm calls legacy :3220.
**D.** Graph struct: **`zero_shot_relations`/`zero_shot_rejected` are ABSENT from `ControlGraph`** (no match in control/main.rs). Edge enum `ControlEdgeType` :972 derives `Debug, Clone, Serialize, Deserialize, Default` :971. Mapper `fn map_ctrl_edge_str` :1653.
**E.** `ControlNodeType::CrossModalRef` :923. Cross-modal edge variants :1000–1018: `PlantIsKinematicChain` (:121), `FedByIMUSensor` (:116), `CommandsRobot3D` (:109), `TrackFromRadar` (:124), `NavigationFromSonar` (:125), `WaypointFromGeo` (:117), `ImplementedInCode` (:101), `ProvenInMath` (:105), `LinkQualityFromEM` (:118). Mapper strings: `"PlantIsKinematicChain"`, `"FedByIMUSensor"`, `"CommandsRobot3D"`, `"ImplementedInCode"`, `"ProvenInMath"`; **`TrackFromRadar`, `NavigationFromSonar`, `WaypointFromGeo`, `LinkQualityFromEM` unmapped**. No generic variant. `async fn zsei_query` :2339. `add_cross_modal_relationship`/`other_graph`: absent. **`mod link_handler` :30–31.** `LinkToModality` arm :2461–2470 = BCI link_handler form.
**F.** `ControlGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :3202. `EdgeProvenance` :1173 same as kinematics.
**G.** `ControlModalityOutput` :1137; `query_result: Option<serde_json::Value>`; `link_result` present.
**H.** Legacy-only inference; no zero_shot fields; self-loop-retaining OnEdgeCompletion.

## depth (`depth/main.rs`)

**A.** `DepthSemanticHook` :840–845. Same 4 variants.
**B.** Arm :2400–2433. Identical shape to 3D/biology/CAD (dedup zero_shot form; quoted in full in extract). Returns `Ok(DepthModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `infer_semantic_relationships` :1144, **validated** :1148, window :1165. `create_graph` :1532 (`run_judge: bool`) calls validated :1915; arm :2406 validated.
**D.** `DepthGraph` `zero_shot_relations` :816 / `zero_shot_rejected` :818. Edge enum `DepthEdgeType` :742 derives `Debug, Clone, Serialize, Deserialize, Default` :741. Mapper `fn map_depth_edge_str` :1386.
**E.** **No `CrossModalRef` node variant.** Cross-modal edge variants :762–778: `ContributesTo3DScene` (:109), `ColorAlignedWithImage` (:102), `ContactSurfaceForHaptic` (:113), `FusedWithThermal` (:114), `PlottedOnGeoMap` (:117), `NavigableSpaceForRobot` (:121), `FusedWithRadar` (:124), `FusedWithSonar` (:125). Mapper strings: `"ContributesTo3DScene"`, `"FusedWithThermal"`, `"PlottedOnGeoMap"`, `"NavigableSpaceForRobot"`, `"FusedWithRadar"`, `"FusedWithSonar"`; **`ColorAlignedWithImage`, `ContactSurfaceForHaptic` unmapped**. No generic variant. `async fn zsei_query` :1431. `add_cross_modal_relationship`/`other_graph`: absent. **`mod link_handler` :35–36.** `LinkToModality` arm :1973–1982 = BCI link_handler form.
**F.** `DepthGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :2388. `EdgeProvenance` :922 same.
**G.** `DepthModalityOutput` :888; `query_result` present; `link_result` present.
**H.** None beyond link_handler form.

## electromagnetic (`electromagnetic/main.rs`)

**A.** `EMSemanticHook` :833–838. Same 4 variants.
**B.** Arm :2559–2630. Quoted in full above in extract. Differences from kinematics: `OnGraphCreated` carries comment `// Register in ZSEI, build materialized paths, index keywords`; `OnInferRelationships` uses **`extend`** (kinematics form); `OnEdgeCompletion` **additionally recomputes a degree map with a no-op hotness note**:
```rust
EMSemanticHook::OnEdgeCompletion => {
    // Verify all edge endpoints exist; remove dangling edges
    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
    graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
    // Update hotness scores based on degree
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &graph.edges {
        *deg.entry(e.from_node).or_insert(0) += 1;
        *deg.entry(e.to_node).or_insert(0) += 1;
    }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut graph.nodes {
        if let Some(&d) = deg.get(&n.node_id) {
            let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.1) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */
        }
    }
}
```
`OnCrossModalityLink` standard with comment `// Register cross-modal link in ZSEI global index`. Returns `Ok(EMModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `infer_semantic_relationships` :1097, **validated** :1101, window :1118. `create_graph` :1411 (`run_judge: bool`) validated :1854; arm :2569 validated.
**D.** `EMGraph` `zero_shot_relations` :810 / `zero_shot_rejected` :812. Edge enum `EMEdgeType` :738 derives `Debug, Clone, Serialize, Deserialize, Default` :737. Mapper `fn map_em_edge_str` :1185.
**E.** **No `CrossModalRef` node variant.** Cross-modal edge variants :762–772: `PlottedOnGeoMap` (:117), `PropagationThrough3D` (:109), `LinkQualityToControl` (:122), `PhysicalLayerOf` (network :123), `InterferesWithRadar` (:124). Mapper strings: `"PlottedOnGeoMap"`, `"PhysicalLayerOf"`, `"InterferesWithRadar"`; **`PropagationThrough3D`, `LinkQualityToControl` unmapped**. No generic variant. `async fn zsei_query` :1221. `add_cross_modal_relationship`/`other_graph`: absent. **`mod link_handler` :34–35.** `LinkToModality` arm :1914–1923 = BCI link_handler form.
**F.** `EMGraphQuery::AGIActivity =>` :2541–2543 (block form):
```rust
EMGraphQuery::AGIActivity => {
    serde_json::json!({ "is_active": false, "activity": null })
}
```
`EdgeProvenance` :914 same.
**G.** `EMModalityOutput` :881; `query_result` present; `link_result` present.
**H.** AGIActivity returns `"activity": null` too; hotness no-op block in OnEdgeCompletion.

## geospatial (`geospatial/main.rs`)

**A.** `GeoSemanticHook` :908–913. Same 4 variants.
**B.** Arm :3184–3216. Same shape as kinematics (`extend` zero_shot form) **but calls `executor.infer_geographic_relationships_validated(&graph.nodes)`** :3190; `OnGraphCreated` one-line, `OnEdgeCompletion` plain, `OnCrossModalityLink` standard. Returns `Ok(GeoModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `async fn infer_geographic_relationships(&self, nodes: &[GeoGraphNode]) -> Vec<(u64, u64, GeoEdgeType, String)>` :1212 (wraps validated `.0`); **validated** `infer_geographic_relationships_validated(&self, nodes: &[GeoGraphNode]) -> (Vec<(u64, u64, GeoEdgeType, String)>, semantic_relations::Validated)` :1216 — **structurally different**: builds sizes, plans with `window_batch::all_pairs_plan(&sizes, &Self::geographic_relationship_prompt(""), semantic_relations::call_reserve_tokens())` :1224, falls back to `infer_geographic_relationships_one` :1237 when plan ≤1; `_one` retries the LLM call twice, validates with `semantic_relations::validate_mapped`, and **returns edges ONLY from the validated accepted set** (an unaccepted proposal is never an edge). `create_graph_with` :1608 (wrapper `create_graph` :1604) calls validated :2210; arm :3190 validated.
**D.** `GeoGraph` `zero_shot_relations` :884 / `zero_shot_rejected` :886. Edge enum `GeoEdgeType` :793 derives `Debug, Clone, Serialize, Deserialize, Default` :792. Mapper `fn map_geo_edge_str` :1492.
**E.** **No `CrossModalRef` node variant** (there is `GeoNodeType::CrossModalOverlayNode` used by the Overlay action :3325). Cross-modal edge variants :828–847: `DescribedByText` (:100), `Anchors3DScene` (:109), `AnchorDepthCloud` (:115), `OverlaysRadarCoverage` (:124), `OverlaysSonarBathymetry` (:125), `OverlaysEMCoverage` (:118), `AnchorIMUTrajectory` (:116), `ContainsEmitter` (:118/124), `NavigationAreaFor` (:121). Mapper strings: `"DescribedByText"`, `"Anchors3DScene"`, `"OverlaysRadarCoverage"`, `"NavigationAreaFor"`; **`AnchorDepthCloud`, `OverlaysSonarBathymetry`, `OverlaysEMCoverage`, `AnchorIMUTrajectory`, `ContainsEmitter` unmapped**. No generic variant. `async fn zsei_query` :1532. `add_cross_modal_relationship`/`other_graph`: absent. **`mod link_handler` :42–43.** `LinkToModality` arm :2366–2375 = BCI link_handler form.
**F.** `GeoGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :3172. `EdgeProvenance` :1009 same.
**G.** `GeoModalityOutput` :970; `query_result` present; `link_result` present.
**H.** Differently-named validated fn; all-pairs plan + judged-only edges; extra `SpatialParams`/`run_judge` in create_graph.

## haptic (`haptic/main.rs`)

**A.** `HapticSemanticHook` :962–967. Same 4 variants.
**B.** Arm :2740–2772. Kinematics shape with `extend` zero_shot (quoted in full in extract); `OnGraphCreated` one-line; `OnEdgeCompletion` plain; `OnCrossModalityLink` standard. Returns `Ok(HapticModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `infer_semantic_relationships` :1303, **validated** :1307, window :1324. `create_graph` :1781 (`run_judge: bool`) validated :2255; arm :2746 validated.
**D.** `HapticGraph` `zero_shot_relations` :938 / `zero_shot_rejected` :940. Edge enum `HapticEdgeType` :867 derives `Debug, Clone, Serialize, Deserialize, Default` :866. Mapper `fn map_haptic_edge_str` :1552.
**E.** **No `CrossModalRef` node variant.** Cross-modal edge variants :886–900: `CorrelatesWithSurface3D` (:109), `CorrelatesSoundEvent` (audio/sound :103/110), `CorrelatesWithThermal` (:114), `FeedsControlSystem` (:122), `LinksToKinematicChain` (:121), `MaterialCrossValidatedWithSpectral` (:126), `DeformationFusedWithDepth` (:115). Mapper strings: `"CorrelatesWithSurface3D"`, `"CorrelatesSoundEvent"`, `"CorrelatesWithThermal"`, `"FeedsControlSystem"`, `"LinksToKinematicChain"`; **`MaterialCrossValidatedWithSpectral`, `DeformationFusedWithDepth` unmapped**. No generic variant. `async fn zsei_query` :1591. **`mod link_handler` :36–37.** `LinkToModality` arm :2315–2324 = BCI link_handler form.
**F.** `HapticGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :2728. `EdgeProvenance` :1028 same.
**G.** `HapticModalityOutput` :996; `query_result` present; `link_result` present.
**H.** None.

## hyperspectral (`hyperspectral/main.rs`)

**A.** `HyperspectralSemanticHook` :827–832. Same 4 variants.
**B.** Arm :2937–2984, **indented one level deeper (16 spaces — the whole executor block sits inside an inner module)**. `OnGraphCreated` 3-line; `OnInferRelationships` `extend` form :2948–2966 (multi-line edge push); `OnEdgeCompletion` plain; `OnCrossModalityLink` multi-line VersionNote. Returns `Ok(HyperspectralModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })` (same 16-space indent).
**C.** `infer_semantic_relationships` :1221 (multi-line signature, same odd indentation), **validated** :1228, window :1245. `create_graph` :1614 validated :2231; arm :2948 validated.
**D.** `HyperspectralGraph` `zero_shot_relations` :798 / `zero_shot_rejected` :800. Edge enum `HyperspectralEdgeType` :722 derives `Debug, Clone, Serialize, Deserialize, Default` :721. Mapper `fn map_hsi_edge_str(s: &str) -> HyperspectralEdgeType` :1476 (also inside the indented block).
**E.** **No `CrossModalRef` node variant.** Cross-modal edge variants :742–756: `ChemicallyLinkedToGraph` (chemistry :106), `LinkedToVegetationBiology` (biology :111), `MaterialOnSurface3D` (:109), `EmissivityCorrelatesWithThermal` (:114), `MaterialCrossValidatedWithRadar` (:124), `MaterialCrossValidatedWithSonar` (:125), `TissueLinkedToProteomics` (:112). Mapper strings: `"ChemicallyLinkedToGraph"`, `"LinkedToVegetationBiology"`, `"MaterialOnSurface3D"`, `"EmissivityCorrelatesWithThermal"`, `"MaterialCrossValidatedWithRadar"`, `"MaterialCrossValidatedWithSonar"`, `"TissueLinkedToProteomics"` — **all 7 mapped**. No generic variant. `async fn zsei_query` :1519. **`mod link_handler` :31–32.** `LinkToModality` arm :2322–2331 = BCI link_handler form (indented).
**F.** `HyperspectralGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :2802. `EdgeProvenance` :928 same; `GraphStateType` :937 same (multi-line formatting).
**G.** `HyperspectralModalityOutput` :883; `query_result` present; `link_result` present.
**H.** Everything inside an extra indentation level (inner module); mapper name is `map_hsi_edge_str` not `map_hyperspectral_edge_str`.

## IMU (`IMU/main.rs`)

**A.** `IMUSemanticHook` :867–872. Same 4 variants.
**B.** Arm :3266–3310. `OnGraphCreated` 3-line; `OnInferRelationships` `extend` form with multi-line edge push :3274–3293; `OnEdgeCompletion` plain; `OnCrossModalityLink` multi-line VersionNote :3295–3304. Returns `Ok(IMUModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `infer_semantic_relationships` :1452, **validated** :1456, window :1473. `create_graph` :1569 (`judge_near_ties: bool`) validated :1947; arm :3274 validated.
**D.** `IMUGraph` `zero_shot_relations` :843 / `zero_shot_rejected` :845. Edge enum `IMUEdgeType` :774 derives `Debug, Clone, Serialize, Deserialize, Default` :773. Mapper `fn map_imu_edge_str` :1533.
**E.** **No `CrossModalRef` node variant.** Cross-modal edge variants :793–805: `TrajectoryIn3DScene` (:109), `PlottedOnGeoMap` (:117), `FeedsKinematicModel` (:121), `FeedsControlSystem` (:122), `FusedWithRadar` (:124), `FusedWithSonar` (:125). Mapper strings: all six mapped (`"TrajectoryIn3DScene"`, `"PlottedOnGeoMap"`, `"FeedsKinematicModel"`, `"FeedsControlSystem"`, `"FusedWithRadar"`, `"FusedWithSonar"`). No generic variant. `async fn zsei_query` :1993. **`mod link_handler` :34–35.** `LinkToModality` arm :2311–2320 = BCI link_handler form.
**F.** `IMUGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :3254. `EdgeProvenance` :934 same.
**G.** `IMUModalityOutput` :899; `query_result` present; `link_result` present.
**H.** None.

## network (`network/main.rs`)

**A.** `NetworkSemanticHook` :913–918. Same 4 variants.
**B.** Arm :3428–3501. `OnGraphCreated` 3-line. `OnInferRelationships` :3435–3459: `extend` form **plus edge counting and a version bump**:
```rust
let mut added = 0;
...
next_eid += 1; added += 1;
...
graph.version_notes.push(VersionNote { version: graph.version + 1, note: format!("Inferred {} new semantic edges", added), step_index: None, timestamp: now.clone(), change_type: ChangeType::EnrichedBySemantic });
graph.version += 1;
```
`OnEdgeCompletion` :3460–3468 removes dangling edges **and** records `VersionNote { … note: format!("Cleaned {} dangling edges", removed), … change_type: ChangeType::Updated }` + `graph.version += 1` when removed > 0. `OnCrossModalityLink` :3469–3500 — **the only one that writes into the graph**: standard state/version-note lines **plus** pushes a `NetworkGraphNode { node_type: NetworkNodeType::CrossModalRef, content: format!("CrossModal→{} graph={}", …), materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/CrossModal/{}", …)) }` node and a typed edge chosen by target string:
```rust
let etype = match target_modality.as_str() {
    "3d"         => NetworkEdgeType::PlacedIn3D,
    "geospatial" => NetworkEdgeType::GeoReferenced,
    "em" | "electromagnetic" => NetworkEdgeType::CarriedByEM,
    "code"       => NetworkEdgeType::ImplementedByCode,
    "control"    => NetworkEdgeType::ControlPlaneOf,
    _            => NetworkEdgeType::Contains,
};
graph.edges.push(NetworkGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: ref_nid, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { … "target_graph_id" … }, ..Default::default() });
```
Returns `Ok(NetworkModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `infer_semantic_relationships` :1177, **validated** :1181, window :1198. `create_graph` :1889 validated :2467; arm :3436 validated.
**D.** `NetworkGraph` `zero_shot_relations` :887 / `zero_shot_rejected` :889. Edge enum `NetworkEdgeType` :811 derives `Debug, Clone, Serialize, Deserialize, Default` :810. Mapper `fn map_net_edge_str` :1848.
**E.** `NetworkNodeType::CrossModalRef` :767. Cross-modal edge variants :839–849: `PlacedIn3D` (:109), `GeoReferenced` (:117), `CarriedByEM` (:118), `ImplementedByCode` (:101), `ControlPlaneOf` (:122). Mapper strings: all five mapped. `async fn zsei_query` :2517. **`mod link_handler` :35–36.** `LinkToModality` arm :2904–2912 = BCI link_handler form.
**F.** `NetworkGraphQuery::AGIActivity => serde_json::json!({ "is_active": false, "activity": null }),` :3411. `EdgeProvenance` :994 same.
**G.** `NetworkModalityOutput` :962; `query_result` present; `link_result` present.
**H.** CrossModalityLink writes nodes/edges; OnInferRelationships/OnEdgeCompletion bump `version` and append version_notes.

## proteomics (`proteomics/main.rs`)

**A.** `ProteomicsSemanticHook` :1190–1195. Same 4 variants.
**B.** Arm :3285–3317. Same shape as haptic/sound/thermal (`extend` form, one-line `OnGraphCreated`, plain `OnEdgeCompletion`, standard `OnCrossModalityLink`). Returns `Ok(ProteomicsModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `infer_semantic_relationships` :1461, **validated** :1465, window :1482. `create_graph` :1845 validated :2465; arm :3291 validated.
**D.** `ProteomicsGraph` `zero_shot_relations` :1166 / `zero_shot_rejected` :1168. Edge enum `ProteomicsEdgeType` :1059 derives `Debug, Clone, Serialize, Deserialize, Default` :1058. Mapper `fn map_prot_edge_str` :1586.
**E.** `ProteomicsNodeType::CrossModalRef` :1012. Cross-modal edge variants :1116–1128: `CodingSequenceIn` (DNA :107), `MechanismInChemistry` (:106), `InBiologyPathway` (:111), `TissueMapFrom126` (HSI :126), `ScoredByMath` (:105), `AnalysisCodeIn` (:101). Mapper strings: `"CodingSequenceIn"`, `"MechanismInChemistry"`, `"InBiologyPathway"`; **`TissueMapFrom126`, `ScoredByMath`, `AnalysisCodeIn` unmapped**. No generic variant. `async fn zsei_query` :1636. **`mod link_handler` :48–49.** `LinkToModality` arm :2542–2551 = BCI link_handler form.
**F.** `ProteomicsGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :3273. `EdgeProvenance` :1273 same.
**G.** `ProteomicsModalityOutput` :1236; `query_result` present; `link_result` present.
**H.** None.

## radar (`radar/main.rs`)

**A.** `RadarSemanticHook` :909–916 — payload variant written multi-line:
```rust
OnCrossModalityLink {
    target_modality: String,
    target_graph_id: u64,
},
```
**B.** Arm :2925–2997 (rustfmt multi-line style throughout). `OnGraphCreated` with comment `// Register in ZSEI, build materialized paths, index keywords`. `OnInferRelationships` :2933–2960: `extend` form; **validity check has NO `from != to` guard** — `if graph.nodes.iter().any(|n| n.node_id == from) && graph.nodes.iter().any(|n| n.node_id == to)` (linear scans, not a HashSet). `OnEdgeCompletion` :2961–2968 plain retain (HashSet named `valid_ids`). `OnCrossModalityLink` :2969–2988: **pushes VersionNote BEFORE incrementing version**:
```rust
graph.state = GraphStateType::CrossLinked;
graph.version_notes.push(VersionNote {
    version: graph.version + 1,
    note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id),
    step_index: None,
    timestamp: now.clone(),
    change_type: ChangeType::CrossLinked,
});
graph.version += 1;
```
Returns multi-line `Ok(RadarModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `infer_semantic_relationships` :1205 (multi-line sig), **validated** :1212, window :1229. `create_graph` :1521 validated :2339; arm :2934 validated.
**D.** `RadarGraph` `zero_shot_relations` :860 / `zero_shot_rejected` :862. Edge enum `RadarEdgeType` :771 derives `Debug, Clone, Serialize, Deserialize, Default` :770. Mapper: **`fn map_edge_type_str(s: &str) -> RadarEdgeType` :1361** (not `map_radar_edge_str`).
**E.** **No `CrossModalRef` node variant.** Cross-modal edge variants :790–804: `ContributesTo3DGeometry` (:109), `FeedsKinematicModel` (:121), `PlottedOnGeoMap` (:117), `MaterialCrossValidatedWith` (:126), `IdentifiesChemicalComposition` (:106), `InterferesWithEM` (:118), `ProvidesToControlSystem` (:122). Mapper strings: `"ContributesTo3DGeometry"`, `"FeedsKinematicModel"`, `"PlottedOnGeoMap"`, `"MaterialCrossValidatedWith"`, `"IdentifiesChemicalComposition"`; **`InterferesWithEM`, `ProvidesToControlSystem` unmapped**. No generic variant. `async fn zsei_query` :1402. **`mod link_handler` :32–33.** `LinkToModality` arm :2511–2520 = BCI link_handler form.
**F.** AGIActivity :2904–2906 (block form): `serde_json::json!({ "is_active": false, "activity": null })`. `EdgeProvenance` :1026 same; `GraphStateType` :1044 same (multi-line formatting).
**G.** `RadarModalityOutput` :966; `query_result` present; `link_result` present.
**H.** rustfmt formatting; no self-loop guard in OnInferRelationships; version-note-before-increment; mapper named `map_edge_type_str`.

## sonar (`sonar/main.rs`)

**A.** `SonarSemanticHook` :832–837. Same 4 variants.
**B.** Arm :2223–2255. `extend` form; **`OnInferRelationships` has NO `from != to` guard**: `if valid.contains(&from) && valid.contains(&to) {` :2233. `OnGraphCreated` one-line; `OnEdgeCompletion` plain; `OnCrossModalityLink` standard one-line-style. Returns `Ok(SonarModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `infer_semantic_relationships` :1115, **validated** :1119, window :1136. `create_graph` :1390 validated :1889; arm :2229 validated.
**D.** `SonarGraph` `zero_shot_relations` :804 / `zero_shot_rejected` :806. Edge enum `SonarEdgeType` :724 derives `Debug, Clone, Serialize, Deserialize, Default` :723. Mapper `fn map_sonar_edge_str` :1227.
**E.** **No `CrossModalRef` node variant.** Cross-modal edge variants :748–762: `ContributesTo3DGeometry` (:109), `LinksToMarineBiology` (:111), `VocalizationLinksToSound` (:110), `PlottedOnGeoMap` (:117), `FeedsAUVKinematics` (:121), `AffectedByThermalLayer` (:114), `CrossFusedWithRadar` (:124). Mapper strings: all seven mapped. No generic variant. `async fn zsei_query` :1271. **`mod link_handler` :37–38.** `LinkToModality` arm :1963–1972 = BCI link_handler form.
**F.** `SonarGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :2211. `EdgeProvenance` :950 same.
**G.** `SonarModalityOutput` :886; `query_result` present; `link_result` present.
**H.** Missing self-loop guard in OnInferRelationships.

## sound (`sound/main.rs`)

**A.** `SoundSemanticHook` :872–877. Same 4 variants.
**B.** Arm :2682–2714 (`SoundReconstructionAction::TriggerSemanticHook`). `extend` form with `from != to` guard; `OnGraphCreated` one-line; `OnEdgeCompletion` plain; `OnCrossModalityLink` standard. Returns `Ok(SoundReconstructionOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })` — **output struct is `SoundReconstructionOutput`, not `SoundModalityOutput`**.
**C.** `infer_semantic_relationships` :1202 (multi-line sig), **validated** :1209, window :1226. `create_graph` :1579 validated :2170; arm :2688 validated.
**D.** `SoundGraph` :836; `zero_shot_relations` :847 / `zero_shot_rejected` :849. Edge enum `SoundEdgeType` :776 derives `Debug, Clone, Serialize, Deserialize, Default` :775. Mapper `fn map_sound_edge_str` :1466.
**E.** **No `CrossModalRef` node variant.** Cross-modal edge variants :799–809: `LinksToSpeciesBiology` (:111), `PlottedOnGeoMap` (:117), `MarineVocalizationToSonar` (:125), `CorrelatesWithThermal` (:114), `FedByAudioPipeline` (:103). Mapper strings: `"LinksToSpeciesBiology"`, `"PlottedOnGeoMap"`, `"MarineVocalizationToSonar"`, `"CorrelatesWithThermal"`; **`FedByAudioPipeline` unmapped**. No generic variant. `async fn zsei_query` :1507. **`mod link_handler` :38–39.** `LinkToModality` arm :2252–2261 = BCI link_handler form.
**F.** `SoundGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :2670. `EdgeProvenance` :959 same.
**G.** `SoundReconstructionOutput` :920; `query_result: Option<serde_json::Value>`; `link_result` present.
**H.** Output struct name differs.

## thermal (`thermal/main.rs`)

**A.** `ThermalSemanticHook` :815–820 (derive line :814). Same 4 variants.
**B.** Arm :2524–2556. Same shape as haptic/proteomics/sound (`extend` form with `from != to`). Returns `Ok(ThermalModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
**C.** `infer_semantic_relationships` :1091, **validated** :1101, window :1118. `create_graph` :1728 (`run_judge: bool`) validated :2196; arm :2530 validated.
**D.** `ThermalGraph` `zero_shot_relations` :791 / `zero_shot_rejected` :793. Edge enum `ThermalEdgeType` :719 derives `Debug, Clone, Serialize, Deserialize, Default` :718. Mapper `fn map_thermal_edge_str` :1262.
**E.** `ThermalNodeType::CrossModalRef` :664. Cross-modal edge variants :739–755: `ThermalSurface3D` (:109), `FusedWithVisible` (:102), `LinkedToBiology` (:111), `EmissivityCorrelatesWithHSI` (:126), `PlottedOnGeoMap` (:117), `GeneratedByFriction` (:121), `FeedbackToControl` (:122), `CrossFusedWithRadar` (:124). Mapper strings: all eight mapped. No generic variant. `async fn zsei_query` :1303. **`mod link_handler` :38–39.** `LinkToModality` arm :2257–2266 = BCI link_handler form.
**F.** `ThermalGraphQuery::AGIActivity => serde_json::json!({ "is_active": false }),` :2490. `EdgeProvenance` :892 same.
**G.** `ThermalModalityOutput` :864 (`pub struct` at :864 per dump offset; struct block begins :862–864); `query_result` present; `link_result` present.
**H.** Has a `results_as_analysis` post-processing wrapper on execute (:2237) — unrelated to hooks but present in execute path.

---

# PART 2 — the 9 `ZSEIHookType` pipelines

Common shape (audio, chemistry, dna, eeg, image, math, video): action variant
```rust
TriggerSemanticHook {
    graph_id: u64,
    hook_type: ZSEIHookType,
    #[serde(default)]
    options: HookOptions,
},
```
with `HookOptions { max_nodes: Option<usize>, async_processing: bool, parameters: HashMap<String, Value> }` (chemistry/dna note where `min_confidence` was removed). The dispatch arm is always:
```rust
AudioAction::TriggerSemanticHook { graph_id, hook_type, options } => {
    let result = trigger_semantic_hook(graph_id, hook_type, options).await?;
    ("TriggerSemanticHook", AudioResult::Hook(result))
}
```
(a `("TriggerSemanticHook", XResult::Hook(result))` tuple; XResult has a `Hook(HookResult)` variant, e.g. audio :298). `HookResult { hook_type: ZSEIHookType, success: bool, nodes_processed: usize, edges_added: usize, annotations_added: usize, processing_time_ms: u64, errors: Vec<String> }` (audio :1003–1011).

- **audio** (`audio/main.rs`): `ZSEIHookType` :988–993 (`OnGraphCreated, OnInferRelationships, OnEdgeCompletion, OnCrossModalityLink` — no data). Action def :222–228. Arm :1407–1414. `async fn trigger_semantic_hook(graph_id: u64, hook_type: ZSEIHookType, _options: HookOptions) -> Result<HookResult, String>` :3357–3378: **honest zero** — returns `success: false`, zeros, `errors: vec!["no semantic-hook processing is built for this modality: nothing was done (2026-11-27: this reported success with zero work)".to_string()]`. No inference function. Graph `AudioGraph` :759 (metadata: `GraphMetadata`, no `zero_shot_*`, no AGIActivity, no query enum). Output `AudioModalityOutput` :256 — **no `query_result` field** (fields: `success, action: String, result: AudioResult, error, metadata`). Link: `AudioAction::LinkToModality { audio_graph_id, target_graph_id, target_modality, relationship }` :1395 → `async fn link_to_modality(audio_graph_id: u64, target_graph_id: u64, _target_modality: &str, relationship: CrossModalityRelation) -> Result<LinkResult, String>` :3333 (calls local `add_relationship` both ways). `async fn zsei_query` :2665. No `mod link_handler`, no `other_graph`, no `add_cross_modal_relationship`.
- **chemistry** (`chemistry/main.rs`): `ZSEIHookType` :994–999. Arm :1201–1208. Trigger fn :2271: loads persisted graph via `get_graph(graph_id)` (:2173, sidecar `graphs/chemistry_<id>.json`) and reports `nodes_processed: graph.nodes.len()`, `edges_added: graph.edges.len()`, `success: false`, same error string. Output `ChemistryModalityOutput` :160 (no query_result). zsei_query :1734.
- **dna** (`dna/main.rs`): `ZSEIHookType` :972–977. Arm :1203–1210. Trigger fn :3235-adjacent (`_graph_id` unused): honest zero, `nodes_processed: 0`. Output `DNAModalityOutput` :204 (no query_result). zsei_query :2587.
- **eeg** (`eeg/main.rs`): `ZSEIHookType` :951–956. Arm :1197–1204. Trigger fn :2666-adjacent: loads graph via `get_graph` :2666 (sidecar `graphs/eeg_<id>.json`), counts nodes/edges, `success: false`, same error string. Output `EEGModalityOutput` :225 (no query_result). zsei_query :2204.
- **image** (`image/main.rs`): `ZSEIHookType` :884–891 (doc comments per variant: "Called after graph creation" etc.). Arm :1259–1266. Trigger fn :2509-adjacent: honest zero (`nodes_processed: 0`). Output `ImageModalityOutput` :143 (no query_result). zsei_query :968.
- **math** (`math/main.rs`): `ZSEIHookType` :1416–1421. Arm :1603–1610. Trigger fn :4162 with a doc comment (:4150–4161) stating the old hardcoded 15/8/20 metrics were removed; loads graph via `get_graph` :3942 and reports `nodes_processed: graph.nodes.len()`, `edges_added: graph.edges.len()`, `annotations_added: 0`, `success: false`. Output `MathModalityOutput` :472 (no query_result). zsei_query :72. math has `capture::capture_zero_shot_call` :2083 but no validated inference fn.
- **video** (`video/main.rs`): `ZSEIHookType` :752–757. Arm :946–953. Trigger fn :2280 (`_graph_id` unused): honest zero. Output `VideoModalityOutput` :161 (no query_result). zsei_query :1422.
- **code** (`code/main.rs`): `ZSEIHookType` :2376–2381 — **variant order differs**: `OnGraphCreated, OnEdgeCompletion, OnInferRelationships, OnCrossModalityLink` (no data, no options param). Action def :1830–1834: `TriggerSemanticHook { graph_id: u64, hook_type: ZSEIHookType }`. Arm :2621–2622: `self.trigger_semantic_hook(graph_id, hook_type).await`. Hook fn :4038 `async fn trigger_semantic_hook(&self, graph_id: u64, hook_type: ZSEIHookType) -> CodeModalityOutput` — **real**: reads the persisted graph JSON (`graphs/code_<id>.json` / `code_graph_<id>.json`), and for `OnInferRelationships | OnGraphCreated` runs its own `nominate_and_judge(relation, items, k, &same_relation)` over function/method sources (relations from env `OZONE_CODE_SEMANTIC_RELATIONS`, default `"SimilarTo,AlternativeTo"`), adds `CodeGraphEdge`s (`SimilarTo`/`AlternativeTo`/`Refactors`/else `RelatesTo`) with `"basis"`/`"verdict"` properties, and records everything on `graph["semantic_hook"]`; `OnEdgeCompletion` drops dangling edges; `OnCrossModalityLink` only records. Output `CodeModalityOutput` :1856 — has `hook_result: Option<HookResult>` (its own 4-field `HookResult { hook_type, success, edges_added, nodes_enriched }` :2384–2388), no `query_result`. Edge enum `CodeEdgeType` :2181 derives `#[derive(Debug, Serialize, Deserialize, Clone)]` (:2180) — **no Default**. `EdgeProvenance`/`GraphStateType`: **absent** in code. `LinkToModality` action: **absent** (only referenced in a comment :4134). `zsei_query` :597. Persisted graph schema `PersistedCodeGraph { graph_id, nodes: Vec<CodeGraphNode>, edges: Vec<CodeGraphEdge>, analysis: CodeAnalysisResult }` :756.
- **text** (`text/main.rs`; line numbers volatile): `ZSEIHookType` :2307–2312 — order `OnGraphCreated, OnEdgeCompletion, OnInferRelationships, OnCrossModalityLink`, derives `Debug, Serialize, Deserialize, Clone, PartialEq`. Action def :1484–1487 (no options). Arm :3268–3272: `self.trigger_semantic_hook(graph_id, hook_type).await`. Hook fn :9470 `async fn trigger_semantic_hook(&self, graph_id: u64, hook_type: ZSEIHookType) -> TextModalityOutput` — **real**: for `OnInferRelationships | OnGraphCreated` iterates `semantic_relations::windows_for` over node content lengths, prompts, calls `self.llm_execute_at("text_semantic_hook", 9, input)` with `semantic_relations::reply_budget_tokens()`, then validates candidates itself (verbatim-evidence check etc.) and pushes `TextGraphEdge { …, provenance: EdgeProvenance::DerivedFromHook, created_by_step: None, version: 1, version_notes: Vec::new(), is_cross_modal: false, cross_modal_index_id: None, grammar_info: None }`; accepted/rejected records + `state` go into `graph.metadata` (`"semantic_hook"`, `"state": "SemanticEnriched"`); `OnEdgeCompletion` removes dangling edges; `OnCrossModalityLink` counts `e.is_cross_modal` edges; writes `graphs/text_<id>.json` durably. Output `TextModalityOutput` :1481 (has `hook_result`, `graph: Option<TextGraph>`; no `query_result`). Graph `TextGraph` :1997 `{ graph_id, modality, version: String, nodes, edges, metadata: HashMap<String, Value>, created_at, updated_at }` — **no `state`/`state_history`/`version_notes`/`zero_shot_*` fields** (state is a metadata string). `EdgeProvenance` :651–670 = kinematics' 13 **plus** `DerivedFromFileGraph(u64)`, `DerivedFromAMTBranch`, `DerivedFromBlueprintStep(u32)`. `GraphStateType` :720–730 derives `PartialEq` and has **`Failed`** instead of `ReValidating`. Edge enum `TextEdgeType` :2159 derives `Debug, Serialize, Deserialize, Clone, PartialEq` (:2158) — no Default, has PartialEq. Cross-modal: no `CrossModalRef` node-type variant; instead `pub struct CrossModalRef` :710 embedded as `cross_modal_refs: Vec<CrossModalRef>` on nodes :756/:2050 and `is_cross_modal: bool` :769/:2110 on nodes/edges. `add_cross_modal_relationship` :9610 `async fn add_cross_modal_relationship(container_id: u64, target_id: u64, relation_type: &str) -> Result<(), String>` (3 args, TYPED relations); `link_to_modality(&self, source_graph_id: u64, target_graph_id: u64, _target_modality: &str, relationship: CrossModalityRelation) -> TextModalityOutput` :9658 (maps `ReferencedBy`→("ReferencedBy","References"), `RelatesTo`→("RelatedTo","RelatedTo"), else ("References","ReferencedBy")); `resolve_text_edge_type` :9822; `llm_execute_at` :3427. `zsei_query` :55. `mod link_handler`: absent.

---

# PART 3 — whole-set items

**`shared/semantic_relations.rs`** (`/home/rebornbeat/Projects/Ozone-Studio/assets/pipelines/shared/semantic_relations.rs`, 493 lines):
- `pub struct AcceptedRelation { from: String, to: String, relation: String, evidence: String, verification: String (default), domain_relation: Option<String> (default) }` :46–55 (derives `Debug, Clone, PartialEq, Serialize, Deserialize`).
- `pub struct RejectedRelation { raw: String, reason: String }` :58–61 (same derives).
- `pub struct Validated { accepted: Vec<AcceptedRelation>, rejected: Vec<RejectedRelation> }` :64–67 (derives `Debug, Default`).
- `pub const ZSEI_RELATIONS: &[&str]` :25 (Contains, PartOf, RelatedTo, References, Above, Below, NearTo, InFrontOf, Overlaps, Precedes, Follows, Contradicts, Supersedes, SimilarTo); `VERIFIED_VERBATIM`/`VERIFIED_STRUCTURAL` :42–43.
- Validators: `pub fn validate(proposal: &Value, entities: &[String], source_text: &str) -> Validated` :176; `pub fn validate_mapped(...) -> Validated` :187 (same shape, allows `map_domain_relation` labels); `pub fn validate_structural(proposal: &Value, node_ids: &[String]) -> Validated` :198; `pub fn map_domain_relation(label: &str) -> Option<&'static str>` :71.
- Windows: `pub fn windows(n: usize, w: usize) -> Vec<(usize, usize)>` :320; `pub fn reading_window_tokens() -> Option<usize>` :349 (env `OZONE_READING_WINDOW` else `OZONE_CONTEXT_LENGTH`); `pub fn call_reserve_tokens() -> usize` :360 (= `call_reserve_for(reading_window_tokens())`); `pub fn call_reserve_for(window: Option<usize>) -> usize` :365 (= `max(WINDOW_CALL_RESERVE_TOKENS=2500, w/4)`); `pub fn reply_budget_tokens() -> usize` :374; `pub fn reply_budget_for(reserve_tokens: usize) -> usize` :379 (= `reserve - 256 - 64, floor 256`); `pub fn windows_by_tokens(tokens: &[usize], budget_tokens: usize) -> Vec<(usize, usize)>` :387; `pub fn windows_for(content_chars: &[usize]) -> Vec<(usize, usize)>` :424 (token-aware when window known, else `windows(n, 30)`); `pub fn windows_for_window(content_chars: &[usize], reading_window: usize) -> Vec<(usize, usize)>` :432.
- `pub fn zsei_relation_json(target_id: u64, relation: &str) -> Value` :210; `pub fn zsei_relation_json_for(target_id: u64, relation: &str, verification: &str) -> Value` :214.

**`shared/link_handler.rs`** (156 lines): consts `LINK_DISCOVERED_VIA = "Manual"` :35, `LINK_RELATION_TYPE = "RelatedTo"` :37; `pub struct LinkOutcome { forward_added: bool, reverse_added: bool }` :41; `pub async fn add_relationship<F, Fut>(zsei_query: &F, container_id: u64, target_id: u64) -> Result<bool, String>` :51 (idempotent container-level `RelatedTo` write); `pub async fn link_bidirectional<F, Fut>(zsei_query: &F, source_graph_id: u64, target_graph_id: u64) -> Result<LinkOutcome, String>` :107; `pub fn link_result_json(source_graph_id: u64, target_graph_id: u64, target_modality: &str, relationship: &Value, outcome: LinkOutcome) -> Value` :135. The caller passes its own `zsei_query` (generic over `Fn(Value) -> Fut<Value, Result>`). Included by 15 pipelines: BCI, biology, control, depth, electromagnetic, geospatial, haptic, hyperspectral, IMU, network, proteomics, radar, sonar, sound, thermal.

**`GraphStateType`** — identical in all 17 typed-graph pipelines that have it (`{ #[default] Created, SemanticEnriched, CrossLinked, Stable, Updated, ReValidating, Archived }`); formatting differs (one-line vs rustfmt) but variants are the same; text's differs (`Failed` instead of `ReValidating`, derives `PartialEq`); kinematics :1056, 3D :1420, radar :1044, hyperspectral :937 verified. **`EdgeProvenance`** — identical 13-variant set in kinematics :1049, BCI :1137, biology :1204, CAD :1050, control :1173, depth :922, EM :914, geospatial :1009, haptic :1028, hyperspectral :928, IMU :934, network :994, proteomics :1273, radar :1026, sonar :950, sound :959, thermal :892; 3D adds `ComputedFromGeometry` :1417; text adds `DerivedFromFileGraph(u64)`, `DerivedFromAMTBranch`, `DerivedFromBlueprintStep(u32)` :661–667; code/text gen-1 minus text: absent in code.

**Cross-set facts:**
- `other_graph`: only kinematics :1467 (prefixes `"cad"`, `"3d_graph"`).
- `add_cross_modal_relationship`: standalone `async fn (container_id: u64, target_id: u64) -> Result<(), String>` in kinematics :1371 and CAD :1403; as `&self` method in 3D :1512; text's takes 3 args with `relation_type: &str` :9610. All other gen-2 pipelines use `link_handler` instead; gen-1 audio/… use local `add_relationship`/`link_to_modality`.
- `zsei_query` (`async fn zsei_query(query: serde_json::Value) -> Result<serde_json::Value, String>`, envelope `{query, session_token}`, success-gated, returns inner `result`): present in kinematics :1345, BCI :2092, biology :1647, CAD :1378, control :2339, depth :1431, EM :1221, geospatial :1532, haptic :1591, hyperspectral :1519, IMU :1993, network :2517, proteomics :1636, radar :1402, sonar :1271, sound :1507, thermal :1303, and gen-1 audio :2665, chemistry :1734, dna :2587, eeg :2204, image :968, math :72, code :597, text :55, video :1422. **Absent in 3D** (direct reqwest).
- All 18 typed-hook arms share the same post-match tail: `graph.updated_at = now; executor.save_graph(&graph)?; Ok(<X>ModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })`.
- AGIActivity arms: 15 of 18 are exactly `serde_json::json!({ "is_active": false })`; EM :2541–2543, radar :2904–2906 and network :3411 return `{ "is_active": false, "activity": null }`. All are constant stubs — none reads any graph field. The fields an answer "from the graph's own record" could use are those listed in column F: `state`, `state_history`, `version`, `version_notes` (`VersionNote { version, note, step_index, timestamp, change_type }`), `created_at`, `updated_at`, `zero_shot_relations`, `zero_shot_rejected` (graph), `created_by_step`/`updated_by_step` (nodes; edges have `created_by_step`), `EdgeProvenance::DerivedFromHook` marks hook-made edges, `ChangeType::EnrichedBySemantic|EnrichedByHook|CrossLinked` mark the corresponding version notes; code stores its hook record in `graph["semantic_hook"]`, text in `graph.metadata["semantic_hook"]`.
- Zero-shot dedup styles: `extend` in kinematics, EM, geospatial, haptic, hyperspectral, IMU, network, proteomics, radar, sonar, sound, thermal; guarded-push (`if !contains`) in 3D, BCI, biology, CAD, depth; absent (no zero_shot at all) in control.
- Self-loop handling in `OnEdgeCompletion`: BCI keeps typed cross-modal self-loops; control keeps all self-loops; the other 16 drop them (radar/sonar's `OnInferRelationships` can still CREATE self-loops — no `from != to` guard in those two).
- Every edge enum of the 18 typed pipelines derives only `Debug, Clone, Serialize, Deserialize, Default` — **no `PartialEq`, no `Copy`** anywhere (text: `PartialEq` but no Default; code: neither).