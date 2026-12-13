// node --test tools/agent-responder/test/responder.test.mjs
// No model is called here: the host is a fake MCP server (a stdio script) and the engine is a fake process. The real engines are exercised
// by hand (see README, "Checked"), because they spend a subscription's quota.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { buildPrompt, contextText, isAnswerable, modelCallParts, shapeReport, McpClient, processOnce, ENGINES } from "../responder.mjs";

test("the prompt puts the context first and the instruction last, and the system only when the engine has no system flag", () => {
  const parts = modelCallParts({ kind: "model_call", instruction: "Is this a verb?", system: "Answer yes or no.", context: ["fact one", { k: 1 }] });
  assert.equal(parts.instruction, "Is this a verb?");
  const withSys = buildPrompt(parts, { includeSystem: true });
  assert.ok(withSys.startsWith("System instructions:\nAnswer yes or no."));
  assert.ok(withSys.endsWith("Is this a verb?"));
  assert.ok(withSys.indexOf("Context:") < withSys.indexOf("Is this a verb?"));
  assert.ok(!buildPrompt(parts, { includeSystem: false }).includes("System instructions"));
  assert.equal(contextText(undefined), "");
  assert.equal(contextText(null), "");
});

test("a report carries the answer under response (the field the host reads first), and a failure is reported as a failure", () => {
  assert.deepEqual(shapeReport("  yes  "), { response: "yes" });
  assert.equal(shapeReport("", undefined).success, false);
  assert.equal(shapeReport("x", "engine died").success, false);
  assert.match(shapeReport("", "engine died").error, /engine died/);
});

test("only a pending model_call is answerable", () => {
  assert.equal(isAnswerable({ id: "ar-0123456789abcdef", status: "pending", input: { kind: "model_call", instruction: "x" } }), true);
  assert.equal(isAnswerable({ id: "ar-0123456789abcdef", status: "answered", input: { kind: "model_call" } }), false);
  assert.equal(isAnswerable({ id: "ar-0123456789abcdef", status: "pending", input: { task: "do work" } }), false);
  assert.equal(isAnswerable(null), false);
});

function fakeHost(dir, requests) {
  const reports = path.join(dir, "reports.jsonl");
  const script = path.join(dir, "fake-ozone-mcp.mjs");
  fs.writeFileSync(script, `
import fs from 'node:fs';
const REQ = ${JSON.stringify(requests)};
let buf='';
process.stdin.on('data',d=>{buf+=d;let i;while((i=buf.indexOf('\\n'))>=0){const l=buf.slice(0,i);buf=buf.slice(i+1);if(!l.trim())continue;const m=JSON.parse(l);
 if(m.method==='initialize') out(m.id,{protocolVersion:'2024-11-05',capabilities:{tools:{}},serverInfo:{name:'fake',version:'0'}});
 else if(m.method==='tools/call'){
  if(m.params.name==='ozone_agent_requests') out(m.id,{content:[{type:'text',text:JSON.stringify({agent:'x',requests:REQ})}]});
  else if(m.params.name==='ozone_agent_report'){ fs.appendFileSync(${JSON.stringify(reports)}, JSON.stringify(m.params.arguments)+'\\n'); out(m.id,{content:[{type:'text',text:'{"success":true}'}]}); }
  else out(m.id,{content:[{type:'text',text:'unknown tool'}],isError:true});
 }}});
function out(id,result){process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\\n');}
`);
  return { script, reports };
}

function fakeEngine(dir, body) {
  const f = path.join(dir, "engine.mjs");
  fs.writeFileSync(f, body);
  process.env.RESPONDER_ENGINE_ARGV = JSON.stringify([process.execPath, f]);
}

test("one pass answers the model call, leaves the agent-provider step, and a second pass answers nothing twice", async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "responder-test-"));
  const reqs = [
    { id: "ar-aaaaaaaaaaaaaaaa", status: "pending", tool: "agent_x", input: { kind: "model_call", instruction: "Say hi.", system: "Be brief.", context: "ctx" } },
    { id: "ar-bbbbbbbbbbbbbbbb", status: "pending", tool: "agent_x", input: { step: "write the file" } },
  ];
  const { script, reports } = fakeHost(dir, reqs);
  fakeEngine(dir, `let s='';process.stdin.on('data',d=>s+=d);process.stdin.on('end',()=>process.stdout.write('ENGINE SAW '+s.length+' chars; has system: '+s.includes('Be brief.')+'\\n'));`);
  const mcp = new McpClient(process.execPath, [script], process.env);
  await mcp.start();
  const seen = new Set();
  const engine = { name: "custom", run: ENGINES.custom };
  const r1 = await processOnce({ mcp, agent: "x", engine, timeoutMs: 20000, dryRun: false, seen });
  const r2 = await processOnce({ mcp, agent: "x", engine, timeoutMs: 20000, dryRun: false, seen });
  mcp.stop();
  assert.equal(r1.answered, 1);
  assert.equal(r2.answered, 0, "nothing is answered twice");
  const lines = fs.readFileSync(reports, "utf8").trim().split("\n").map((l) => JSON.parse(l));
  assert.equal(lines.length, 1, "the agent-provider step is left for a live session, not answered by a bare model");
  assert.equal(lines[0].id, "ar-aaaaaaaaaaaaaaaa");
  assert.match(lines[0].result.response, /ENGINE SAW \d+ chars; has system: true/);
});

test("an engine that fails is reported as a failure, never as an answer", async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "responder-test-"));
  const reqs = [{ id: "ar-cccccccccccccccc", status: "pending", tool: "agent_x", input: { kind: "model_call", instruction: "Say hi." } }];
  const { script, reports } = fakeHost(dir, reqs);
  fakeEngine(dir, `process.stderr.write('boom');process.exit(3);`);
  const mcp = new McpClient(process.execPath, [script], process.env);
  await mcp.start();
  await processOnce({ mcp, agent: "x", engine: { name: "custom", run: ENGINES.custom }, timeoutMs: 20000, dryRun: false, seen: new Set() });
  mcp.stop();
  const rep = JSON.parse(fs.readFileSync(reports, "utf8").trim());
  assert.equal(rep.result.success, false);
  assert.match(rep.result.error, /exited 3/);
  assert.equal(rep.result.response, undefined);
});

test("an engine that outlives its timeout is stopped and reported as a failure", async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "responder-test-"));
  const reqs = [{ id: "ar-dddddddddddddddd", status: "pending", tool: "agent_x", input: { kind: "model_call", instruction: "Say hi." } }];
  const { script, reports } = fakeHost(dir, reqs);
  fakeEngine(dir, `setTimeout(()=>{}, 60000);`);
  const mcp = new McpClient(process.execPath, [script], process.env);
  await mcp.start();
  await processOnce({ mcp, agent: "x", engine: { name: "custom", run: ENGINES.custom }, timeoutMs: 700, dryRun: false, seen: new Set() });
  mcp.stop();
  const rep = JSON.parse(fs.readFileSync(reports, "utf8").trim());
  assert.equal(rep.result.success, false);
  assert.match(rep.result.error, /did not finish within/);
});

test("--dry-run answers nothing", async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "responder-test-"));
  const reqs = [{ id: "ar-eeeeeeeeeeeeeeee", status: "pending", tool: "agent_x", input: { kind: "model_call", instruction: "Say hi." } }];
  const { script, reports } = fakeHost(dir, reqs);
  const mcp = new McpClient(process.execPath, [script], process.env);
  await mcp.start();
  const r = await processOnce({ mcp, agent: "x", engine: { name: "custom", run: ENGINES.custom }, timeoutMs: 1000, dryRun: true, seen: new Set() });
  mcp.stop();
  assert.equal(r.answered, 0);
  assert.equal(fs.existsSync(reports), false);
});
