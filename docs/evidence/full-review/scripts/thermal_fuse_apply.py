#!/usr/bin/env python3
"""BUILD 2c, thermal: apply the four fusion edits bottom-up so every guard sees the text it expects.

usage: thermal_fuse_apply.py
Edits (each guarded on exact text; the script refuses before writing anything if a guard fails):
  1. the headless `CrossLinkWithVisible` operation and the headless arm's output
  2. the `FuseWithVisible` action arm (replaced whole)
  3. the free function `fuse_with_visible` and its three helpers, before `create_graph`
  4. three fields on `ThermalGraphNode`
"""
import sys

PATH = "assets/pipelines/modalities/thermal/main.rs"
lines = open(PATH, encoding="utf-8").read().split("\n")


def find_one(prefix, start=0):
    hits = [i for i in range(start, len(lines)) if lines[i].startswith(prefix)]
    if len(hits) != 1:
        sys.exit(f"REFUSED: {len(hits)} lines start with {prefix!r}")
    return hits[0]


def arm_end(start, closer):
    i = start + 1
    while i < len(lines) and lines[i].rstrip() != closer:
        i += 1
    if i >= len(lines):
        sys.exit("REFUSED: no closing line for the arm")
    return i


def read(path):
    return open(path, encoding="utf-8").read().rstrip("\n").split("\n")


# ---- 1. the headless operation and the arm's output
op_start = find_one("                    ThermalOperation::CrossLinkWithVisible { image_path } => {")
op_end = arm_end(op_start, "                    }")
if "graph.state = GraphStateType::CrossLinked;" not in lines[op_end - 1]:
    sys.exit("REFUSED: the CrossLinkWithVisible operation does not end as expected")
new_op = [
    "                    ThermalOperation::CrossLinkWithVisible { image_path } => {",
    "                        // 2026-12-06 (register: an echo): a reference node holding the path was added and the graph marked",
    "                        // cross-linked, and nothing was fused. The fusion `FuseWithVisible` makes is made here, without an",
    "                        // overlay (the operation states no method).",
    "                        match fuse_with_visible(&mut graph, &image_path, None) {",
    '                            Ok(summary) => done.push(serde_json::json!({ "operation": "CrossLinkWithVisible", "result": summary })),',
    '                            Err(e) => not_done.push(format!("CrossLinkWithVisible: not done — {e}")),',
    "                        }",
    "                    }",
]
decl = find_one("            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success")
out = find_one("            Ok(ThermalModalityOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join(\"; \")) }, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })")
new_out = [
    "            Ok(ThermalModalityOutput {",
    "                success: not_done.is_empty(),",
    '                error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) },',
    "                graph_id: Some(graph_id),",
    "                graph: Some(graph),",
    "                // 2026-12-06: what the operations did, each with its result (an operation that did nothing is in the error)",
    "                query_result: if done.is_empty() { None } else { Some(serde_json::json!({ \"done\": done })) },",
    "                ..Default::default()",
    "            })",
]
lines[out:out + 1] = new_out
lines[op_start:op_end + 1] = new_op
lines[decl + 1:decl + 1] = ["            let mut done: Vec<serde_json::Value> = Vec::new(); // 2026-12-06: what the operations did, each with its result"]

# ---- 2. the FuseWithVisible arm
arm_start = find_one("        ThermalModalityAction::FuseWithVisible { thermal_graph_id, visible_image_path, fusion_method } => {")
arm_stop = arm_end(arm_start, "        }")
if "executor.save_graph(&graph)?;" not in lines[arm_stop - 2]:
    sys.exit("REFUSED: the FuseWithVisible arm does not end as expected")
lines[arm_start:arm_stop + 1] = read("/tmp/zc_scripts/thermal_fuse_arm.rs")

# ---- 3. the free functions, before create_graph
cg = find_one("async fn create_graph(executor: &PipelineExecutor, analysis: ThermalAnalysisResult, project_id: u64, run_judge: bool) -> ThermalModalityOutput {")
fns = read("/tmp/zc_scripts/thermal_fuse_fn.rs")
lines[cg:cg] = fns + [""]

# ---- 4. the node fields (three structs have a timestamp; the node's is the one under its thermal class)
ts_hits = [i for i, l in enumerate(lines) if l == "    pub timestamp: Option<f64>," and lines[i - 1].strip() == "pub thermal_class: Option<String>,"]
if len(ts_hits) != 1 or "UNIVERSAL NODE FIELDS" not in lines[ts_hits[0] + 2]:
    sys.exit(f"REFUSED: the ThermalGraphNode field block was not found once ({len(ts_hits)} candidates)")
ts = ts_hits[0]
lines[ts + 1:ts + 1] = [
    "    // Set by the fusion with a visible image since 2026-12-06 (`fuse_with_visible`): where the node lands in the visible image,",
    "    // and the visible light there (colour 0–1, luminance 0–1). None when the node was never carried into one.",
    "    #[serde(default)]",
    "    pub visible_pixel: Option<(u32, u32)>,",
    "    #[serde(default)]",
    "    pub visible_rgb: Option<[f32; 3]>,",
    "    #[serde(default)]",
    "    pub visible_luminance: Option<f32>,",
]

open(PATH, "w", encoding="utf-8").write("\n".join(lines))
print(f"WRITTEN: operation {op_start + 1}-{op_end + 1} replaced, headless output rewritten, FuseWithVisible arm {arm_start + 1}-{arm_stop + 1} replaced, {len(fns)} lines of functions inserted before create_graph, 3 node fields added")
