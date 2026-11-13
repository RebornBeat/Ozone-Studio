// TPV-10 engine view run feed (2026-11-12). READ-ONLY. Checks the two routes the 3D engine's task selector and traversal animation read:
// GET /callgraph/runs (every recorded run, joined to its task) and GET /callgraph/events (one run's stage events + finished calls after a cursor).
import { suite, HOST, api } from "./tpv.mjs";
const s = suite("tpv-10-engine-visual");

let strict = false;
try {
  const anon = await fetch(HOST + "/callgraph/runs");
  strict = anon.status === 401;
  s.pass("E0", "strict-session state read", `anonymous GET /callgraph/runs -> HTTP ${anon.status} (strict=${strict})`);
} catch (e) { s.fail("E0", "host reachable", String(e)); process.exit(s.finish() ? 1 : 0); }
if (strict) {
  const anon = await fetch(HOST + "/callgraph/events?trace_id=x");
  s.check("E1", "GET /callgraph/events refuses an anonymous caller on a strict host", anon.status === 401, `HTTP ${anon.status}`);
  const anonMeta = await fetch(HOST + "/callgraph/meta");
  s.check("E1b", "GET /callgraph/meta refuses an anonymous caller on a strict host", anonMeta.status === 401, `HTTP ${anonMeta.status}`);
} else s.skip("E1", "anonymous refusal", "host is not in strict-session mode");

try {
  const r = await api("GET", "/callgraph/runs");
  s.check("E2", "GET /callgraph/runs answers {success, runs[]} newest first", r.status === 200 && r.json?.success === true && Array.isArray(r.json?.runs)
    && r.json.runs.every((x, i, a) => i === 0 || a[i - 1].last_ts_ms >= x.last_ts_ms), `${r.json?.runs?.length ?? "?"} run(s)`);
  const run = r.json?.runs?.[0];
  if (!run) s.skip("E3", "events of a real run", "no run recorded yet (run a walk first)");
  else {
    s.check("E3", "a run row carries trace_id, first/last ts, stages, failed, task_id (null when no task)", typeof run.trace_id === "string" && typeof run.first_ts_ms === "number" && typeof run.last_ts_ms === "number" && "task_id" in run, JSON.stringify(run));
    const all = await api("GET", `/callgraph/events?trace_id=${encodeURIComponent(run.trace_id)}&after_ms=0`);
    const ev = all.json?.events ?? [];
    s.check("E4", "GET /callgraph/events returns time-ordered stage/call events and a cursor", all.json?.success === true && ev.every((e, i, a) => i === 0 || a[i - 1].ts_ms <= e.ts_ms) && typeof all.json?.next === "number", `${ev.length} event(s), next ${all.json?.next}`);
    const none = await api("GET", `/callgraph/events?trace_id=${encodeURIComponent(run.trace_id)}&after_ms=${all.json?.next ?? 0}`);
    s.check("E5", "asking with the cursor returns only newer events (none for a finished run)", none.json?.success === true && Array.isArray(none.json?.events) && none.json.events.length === 0 || run.task_status === "Running", `${none.json?.events?.length ?? "?"} newer event(s)`);
    if (run.task_id !== null) {
      const byTask = await api("GET", `/callgraph/events?task_id=${run.task_id}&after_ms=0`);
      s.check("E6", "events resolve by task id to the same trace", byTask.json?.trace_id === run.trace_id, `${byTask.json?.trace_id} vs ${run.trace_id}`);
    } else s.skip("E6", "events by task id", "the newest run has no task");
  }
  const meta = await api("GET", "/callgraph/meta?after_ms=0");
  s.check("E8", "GET /callgraph/meta answers {success, loops[], events[] each tagged with its loop, next} in time order", meta.status === 200 && meta.json?.success === true && Array.isArray(meta.json?.loops) && Array.isArray(meta.json?.events)
    && meta.json.events.every((e, i, a) => typeof e.loop === "string" && typeof e.call_site === "string" && (i === 0 || a[i - 1].ts_ms <= e.ts_ms)) && typeof meta.json?.next === "number", `${meta.json?.events?.length ?? "?"} meta call(s) across loops [${(meta.json?.loops ?? []).join(", ")}]`);
  const nothing = await api("GET", "/callgraph/events");
  s.check("E7", "no id answers an empty event list, not an error", nothing.json?.success === true && Array.isArray(nothing.json?.events) && nothing.json.events.length === 0, JSON.stringify(nothing.json));
} catch (e) { s.fail("E9", "authenticated run-feed checks", String(e)); }
process.exit(s.finish() ? 1 : 0);
