// live test (skips when the host is not reachable): node tools/shared/test_graph_record.mjs
import { recordGraph, deleteGraph, normaliseGraph } from "./graph_record.mjs";
import { zq } from "./study_record.mjs";
import assert from "node:assert/strict";
// pure checks first
assert.throws(() => normaliseGraph({ nodes: [] }), /no nodes/);
assert.throws(() => normaliseGraph({ nodes: [{ node_id: 1 }, { node_id: 1 }] }), /duplicate/);
assert.throws(() => normaliseGraph({ nodes: [{ node_id: 1 }], edges: [{ from_node: 1, to_node: 9, edge_type: "Contains" }] }), /missing node/);
const ok = normaliseGraph({ nodes: [{ node_type: "A", label: "alpha" }, { node_type: "B" }], edges: [{ from_node: 1, to_node: 2, edge_type: "Contains" }] });
assert.equal(ok.nodes[0].name, "alpha"); assert.equal(ok.nodes[1].name, "B#2"); assert.equal(ok.edges[0].weight, 1);
console.log("normalise ok");
const alive = await fetch(`${process.env.OZONE_HOST ?? "http://127.0.0.1:50051"}/health`, { signal: AbortSignal.timeout(3000) }).then((r) => r.ok).catch(() => false);
if (!alive) { console.log("host not reachable — live part skipped"); process.exit(0); }
const r = await recordGraph({ modality: "structured", kind: "selftest", subject: "zz_graph_selftest.bin", summary: ["self test graph with two nodes"], nodes: [{ node_type: "Root", name: "root thing", content: "the root" }, { node_type: "Leaf", name: "leaf thing" }], edges: [{ from_node: 1, to_node: 2, edge_type: "Contains" }] });
assert.ok(r.id, JSON.stringify(r));
const body = await zq({ GetContainerContent: { container_id: r.id } });
const txt = JSON.stringify(body);
assert.ok(txt.includes("root thing") && txt.includes("Contains"), "the host serves the graph file through GetContainerContent: " + txt.slice(0, 200));
const found = await zq({ SearchContainersByKeywords: { keywords: ["zz_graph_selftest.bin"] } });
assert.ok((found?.result?.Containers ?? []).includes(r.id), "keyword search reaches the graph");
await deleteGraph(r.id);
console.log("live ok: graph", r.id, r.file, "served by GetContainerContent, found by keyword, deleted");
