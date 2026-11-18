// Same model, viewer vs Blender headless: wall time + peak process memory. usage: node perf_mesh.mjs <levels> (needs blender, chromium, the harness served on 8765 from ~/ozone-ui-test/site)
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { withPage } from "./cdp.mjs";
const levels = process.argv[2] ?? "5";
const here = path.dirname(new URL(import.meta.url).pathname);
const data = path.join(os.homedir(), "ozone-ui-test", "data");
const obj = path.join(data, `suzanne_L${levels}.obj`);
if (!fs.existsSync(obj)) console.log(execFileSync("blender", ["-b", "--python", path.join(here, "blender_big_mesh.py"), "--", obj, levels], { encoding: "utf8" }).split("\n").filter((l) => l.startsWith("BIG_MESH")).join(""));
console.log("file", (fs.statSync(obj).size / 1e6).toFixed(1), "MB");
// Blender: its own timing (import + equivalent counts) and the process's peak RSS via /usr/bin/time -v
import { spawnSync } from "node:child_process";
const b = spawnSync("/usr/bin/time", ["-v", "blender", "-b", "--python", path.join(here, "blender_time_import.py"), "--", obj], { encoding: "utf8", maxBuffer: 1 << 28 });
const all = (b.stdout ?? "") + (b.stderr ?? "");
const bt = JSON.parse(/BLENDER_TIMES (\{.*\})/.exec(all)[1]);
const rss = +/Maximum resident set size \(kbytes\): (\d+)/.exec(all)[1] / 1024;
const wall = /Elapsed \(wall clock\) time \(h:mm:ss or m:ss\): ([\d:.]+)/.exec(all)[1];
console.log("BLENDER  headless:", JSON.stringify(bt), "| process wall", wall, "| peak RSS", rss.toFixed(0), "MB");
// Viewer: real-time CDP run; the harness reports parse / analyse timings from the worker
await withPage(async (page) => {
  const t0 = Date.now();
  await page.goto(`http://127.0.0.1:8765/viewer-harness.html?file=${encodeURIComponent("data/" + path.basename(obj))}`);
  const title = await page.waitTitle(/harness: (READY|ERROR|TIMEOUT)/, 600000);
  const wallMs = Date.now() - t0;
  await new Promise((r) => setTimeout(r, 1500));
  const peakish = page.rssMB();
  const v = await page.eval("JSON.stringify(window.__meshViewer)");
  const m = JSON.parse(v);
  console.log("VIEWER   :", JSON.stringify({ faces: m.faces, vertices: m.vertices, poles: m.poles, boundary: m.boundaryEdges, nonManifold: m.nonManifoldEdges, closed: m.closed, timings: m.timings, triangles: m.render.triangles }),
    "| page wall", wallMs, "ms (includes browser start-up + worker boot) | browser RSS (all processes)", peakish.toFixed(0), "MB | JS heap", (await page.heapMB()).toFixed(0), "MB");
  if (/ERROR|TIMEOUT/.test(title)) console.log("NOT READY:", title);
});
