#!/usr/bin/env node
// Live-surgery watcher ("Avatar mode"): ONE unified timeline of every feed a surgery wave produces, so the operator, Claude Code and meta
// all see the same real events. Read-only: it only GETs host routes and reads files; it never writes to a store.
//   node tools/live-surgery/watch.mjs --data-dir <zsei_data of the host under test> [--host http://127.0.0.1:50051] [--trace <id>] [--run <run_token>]
//        [--out <dir>] [--interval 3] [--once]
// Feeds: /callgraph/events (stages + finished model calls), /walk/feed (walk rows), /jurisdiction/held (open outbound holds), /monitor/summary,
// and files in the data dir: model_calls/{pipeline_zero_shot_calls,confetti_catch}.jsonl, methodology_gaps(.pending).json(l),
// methodology_reviews(.pending).json(l), awaiting_items.jsonl. Output: <out>/timeline.jsonl (machine) + stdout lines (human).
// EXPECTED-BEHAVIOUR FLAGS (each printed as FLAG <name>): third_country_call_while_held, confetti_caught, intent_phase_waiting,
// pending_side_file_nonempty, held_storm, stage_failed. A flag is evidence to review, never an automatic verdict.
import fs from "node:fs";
import path from "node:path";

const a = process.argv.slice(2);
const opt = (n, d) => { const i = a.indexOf(n); return i >= 0 ? a[i + 1] : d; };
const HOST = opt("--host", "http://127.0.0.1:50051");
const DATA = path.resolve(opt("--data-dir", "zsei_data"));
const OUT = path.resolve(opt("--out", path.join("docs/evidence/live-surgery", "watch-" + new Date().toISOString().replace(/[:.]/g, "-"))));
const INTERVAL = Number(opt("--interval", "3")) * 1000;
const ONCE = a.includes("--once");
let TRACE = opt("--trace", null);
const RUN = opt("--run", null);
fs.mkdirSync(OUT, { recursive: true });
const TL = path.join(OUT, "timeline.jsonl");
let token = "";
try { token = fs.readFileSync(path.join(DATA, ".internal_token"), "utf8").trim(); } catch { /* sessionless host */ }

const emit = (kind, detail, flag) => {
  const row = { ts: new Date().toISOString(), kind, ...(flag ? { flag } : {}), detail };
  fs.appendFileSync(TL, JSON.stringify(row) + "\n");
  console.log(`${row.ts.slice(11, 19)} ${flag ? "FLAG " + flag + " " : ""}${kind} ${typeof detail === "string" ? detail : JSON.stringify(detail).slice(0, 220)}`);
};
const get = async (p) => {
  try {
    const r = await fetch(HOST + p, { headers: token ? { "x-oz-internal": token } : {} });
    return r.ok ? await r.json() : { error: `HTTP ${r.status}` };
  } catch (e) { return { error: String(e.message ?? e) }; }
};
const lines = (f) => { try { return fs.readFileSync(path.join(DATA, f), "utf8").split("\n").filter((l) => l.startsWith("{")); } catch { return []; } };
const jsonArr = (f) => { try { const v = JSON.parse(fs.readFileSync(path.join(DATA, f), "utf8")); return Array.isArray(v) ? v : []; } catch { return []; } };

const seen = { zs: lines("model_calls/pipeline_zero_shot_calls.jsonl").length, conf: lines("model_calls/confetti_catch.jsonl").length,
  aw: lines("awaiting_items.jsonl").length, gaps: jsonArr("methodology_gaps.json").length, rev: jsonArr("methodology_reviews.json").length };
let cursorMs = 0, walkCursor = 0, lastHeld = -1;

async function tick() {
  if (!TRACE && RUN) {
    const w = await get(`/walk/feed?run_token=${encodeURIComponent(RUN)}`);
    if (w?.walk?.trace_id) { TRACE = w.walk.trace_id; emit("walk_resolved", { run: RUN, trace: TRACE }); }
  }
  if (TRACE) {
    const ev = await get(`/callgraph/events?trace_id=${TRACE}&after_ms=${cursorMs}`);
    for (const e of ev.events ?? []) {
      emit(e.stage_name ? "stage" : "call", { stage: e.stage, name: e.stage_name, pipeline: e.pipeline_id, ok: e.success, ms: e.duration_ms ?? e.latency_ms, summary: e.summary }, e.success === false && e.stage_name ? "stage_failed" : undefined);
    }
    if (ev.next) cursorMs = ev.next;
    const wf = await get(`/walk/feed?trace_id=${TRACE}&after=${walkCursor}`);
    for (const r of wf.rows ?? []) emit("walk_row", r);
    if (wf.next !== undefined) walkCursor = wf.next;
  }
  const held = await get("/jurisdiction/held");
  const nHeld = (held.held ?? []).length;
  if (nHeld !== lastHeld) { emit("held", { open: nHeld, reasons: [...new Set((held.held ?? []).map((h) => h.reason))].slice(0, 2) }, nHeld > 50 ? "held_storm" : undefined); lastHeld = nHeld; }
  const zs = lines("model_calls/pipeline_zero_shot_calls.jsonl");
  for (const l of zs.slice(seen.zs)) {
    let r; try { r = JSON.parse(l); } catch { continue; }
    if (r.success && nHeld > 0) emit("model_call", { site: r.call_site, pipeline: r.pipeline, model: r.model_used }, "third_country_call_while_held");
  }
  seen.zs = zs.length;
  const cf = lines("model_calls/confetti_catch.jsonl");
  for (const l of cf.slice(seen.conf)) { let r; try { r = JSON.parse(l); } catch { continue; } emit("confetti", { site: r.site, attempt: r.attempt, raw_chars: r.raw_chars }, "confetti_caught"); }
  seen.conf = cf.length;
  const aw = lines("awaiting_items.jsonl");
  if (aw.length !== seen.aw) { emit("awaiting_items", { rows: aw.length, delta: aw.length - seen.aw }); seen.aw = aw.length; }
  const g = jsonArr("methodology_gaps.json").length, rv = jsonArr("methodology_reviews.json").length;
  if (g !== seen.gaps || rv !== seen.rev) { emit("meta_logs", { gaps: g, reviews: rv }); seen.gaps = g; seen.rev = rv; }
  for (const f of ["methodology_gaps.pending.jsonl", "methodology_reviews.pending.jsonl"]) {
    const n = lines(f).length; if (n > 0) emit("pending_side_file", { file: f, rows: n }, "pending_side_file_nonempty");
  }
  if (TRACE) {
    const w = (await get(`/walk/feed?trace_id=${TRACE}&after=0`)).rows ?? [];
    for (const r of w) if (r.kind === "intent_phase_waiting" && !seen["ipw" + r.seq]) { seen["ipw" + r.seq] = 1; emit("intent_phase_waiting", r, "intent_phase_waiting"); }
  }
}
emit("watch_started", { host: HOST, data: DATA, trace: TRACE, run: RUN, out: OUT });
do { await tick(); if (ONCE) break; await new Promise((r) => setTimeout(r, INTERVAL)); } while (true);
