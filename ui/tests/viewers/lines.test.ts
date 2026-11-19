// Line-graph reader on REAL extractor output (tools/graph-mcp lines.py run on real images through tools-venv/opencv) + a known-answer toy graph.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parseLineGraph } from "../../src/viewers/geom/lineGraph.ts";
let passed = 0; const t = (n: string, f: () => void) => { f(); passed++; console.log("ok -", n); };
t("toy graph: segments, a chain, a vanishing point with its supporters", () => {
  const g = parseLineGraph({ nodes: [{ node_id: 1, node_type: "Image", properties: { width: 100, height: 50 } }, { node_id: 2, node_type: "Segment", properties: { x1: 0, y1: 0, x2: 10, y2: 10 } }, { node_id: 3, node_type: "Segment", properties: { x1: 0, y1: 20, x2: 10, y2: 10 } }, { node_id: 4, node_type: "Chain", properties: {} }, { node_id: 5, node_type: "VanishingPoint", properties: { x: 10, y: 10, supporters: 2, inside_image: true } }],
    edges: [{ edge_type: "Contains", from_node: 4, to_node: 2 }, { edge_type: "ConnectedTo", from_node: 2, to_node: 5 }, { edge_type: "ConnectedTo", from_node: 3, to_node: 5 }] });
  assert.equal(g.segments.length, 2); assert.equal(g.chains[0].members[0], 2); assert.equal(g.segments[0].chain, 4); assert.deepEqual(g.vanishing[0].segments, [2, 3]); assert.equal(g.width, 100);
});
const PY = path.join(os.homedir(), "ozone-models", "tools-venv", "bin", "python"); const EX = path.resolve(import.meta.dirname, "..", "..", "..", "tools", "graph-mcp", "graph_extract.py");
const IMG = path.join(os.homedir(), "ozone-data", "real", "image");
if (fs.existsSync(PY) && fs.existsSync(IMG)) {
  for (const f of fs.readdirSync(IMG).filter((n) => /\.(jpg|png)$/i.test(n))) {
    t(`REAL ${f}: extractor graph parses; every Segment/Chain/VanishingPoint node is returned`, () => {
      const raw = execFileSync(PY, [EX, "lines", path.join(IMG, f)], { encoding: "utf8", maxBuffer: 1 << 28 }); const j = JSON.parse(raw.trim().split("\n").pop()!);
      const g = parseLineGraph(j);
      assert.equal(g.segments.length, j.nodes.filter((n: any) => n.node_type === "Segment").length); assert.equal(g.vanishing.length, j.nodes.filter((n: any) => n.node_type === "VanishingPoint").length); assert.equal(g.chains.length, j.nodes.filter((n: any) => n.node_type === "Chain").length);
      assert.ok(g.vanishing.every((v) => v.segments.length === v.supporters), "supporting segments match the recorded supporter count");
      console.log(`   ${f}: ${g.width}×${g.height} · ${g.segments.length} segments · ${g.chains.length} chains · ${g.vanishing.length} vanishing point(s)${g.vanishing.map((v) => ` (${v.x.toFixed(0)}, ${v.y.toFixed(0)}${v.inside ? "" : " outside"} ×${v.supporters})`).join("")}`);
      fs.mkdirSync(path.join(os.homedir(), "ozone-ui-test", "graphs"), { recursive: true }); fs.writeFileSync(path.join(os.homedir(), "ozone-ui-test", "graphs", f + ".lines.json"), JSON.stringify(j));
    });
  }
} else console.log("SKIPPED real extractor check (no tools-venv or real images)");
console.log(`\n${passed} passed`);
