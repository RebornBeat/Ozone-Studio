// node --test tools/agent-responder/test/responder.test.mjs
// No model is called here: the host is a fake MCP server (a stdio script) and the engine is a fake process. The real engines are exercised
// by hand (see README, "Checked"), because they spend a subscription's quota.
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { buildPrompt, contextText, isAnswerable, modelCallParts, shapeReport, McpClient, processOnce, ENGINES,
  parseZcodeSelection, privateProviderConfig, zcodeAppCandidates, zcodeLauncher, classifyZcodeError, extractUrl, openerFor, hostModelEntry, zcodeBaseEnv, zcodeDataDir } from "../responder.mjs";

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

// ── ZCode: portable discovery, explicit selection, isolation, the person-only steps ───────────────────

test("a model selection is read in ZCode's own picker format, with or without a reasoning level", () => {
  assert.deepEqual(parseZcodeSelection("account:zai-individual-coding-plan/GLM-5.4$max"), { providerId: "account:zai-individual-coding-plan", modelId: "GLM-5.4", options: { reasoningLevel: "max" } });
  assert.deepEqual(parseZcodeSelection("account:zai-individual-coding-plan/GLM-5.3-Flash"), { providerId: "account:zai-individual-coding-plan", modelId: "GLM-5.3-Flash" });
  assert.throws(() => parseZcodeSelection("GLM-5.4"), /providerId\/modelId/);
  assert.throws(() => parseZcodeSelection(""), /providerId\/modelId/);
});

test("the private provider file carries no personal providers, only the chosen model", () => {
  const c = privateProviderConfig({ providerId: "p", modelId: "m", options: { reasoningLevel: "max" } });
  assert.equal(c.schemaVersion, 1);
  assert.deepEqual(c.config.providerConfigRules.providerRules, []);
  assert.deepEqual(c.config.defaultModelSelection, { providerId: "p", modelId: "m", options: { reasoningLevel: "max" } });
});

test("launcher discovery follows the platform: a Linux AppImage mount, a macOS app bundle, a Windows install, PATH, and an explicit override", () => {
  const have = new Set();
  const ex = (f) => have.has(f);
  const linux = { platform: "linux", env: {}, home: "/home/u", readdir: () => [".mount_ZCode-abc123", "other"], exists: ex, onPath: () => "" };
  assert.equal(zcodeLauncher(linux), null, "nothing installed: null, not a guess");
  have.add("/tmp/.mount_ZCode-abc123/zcode"); have.add("/tmp/.mount_ZCode-abc123/resources/glm/zcode.cjs");
  const l = zcodeLauncher(linux);
  assert.equal(l.cmd, "/tmp/.mount_ZCode-abc123/zcode");
  assert.deepEqual(l.prefix, ["/tmp/.mount_ZCode-abc123/resources/glm/zcode.cjs"]);
  assert.equal(l.env.ELECTRON_RUN_AS_NODE, "1", "run as the app runs it: its own Node, whose SQLite module matches");
  have.clear(); have.add("/Applications/ZCode.app/Contents/MacOS/ZCode"); have.add("/Applications/ZCode.app/Contents/Resources/glm/zcode.cjs");
  assert.equal(zcodeLauncher({ platform: "darwin", env: {}, home: "/Users/u", readdir: () => [], exists: ex, onPath: () => "" }).cmd, "/Applications/ZCode.app/Contents/MacOS/ZCode");
  const winExe = ["C:\\Users\\u\\AppData\\Local", "Programs", "ZCode", "ZCode.exe"].join("/");
  const wc = zcodeAppCandidates({ platform: "win32", env: { LOCALAPPDATA: "C:/Users/u/AppData/Local" }, home: "C:/Users/u", readdir: () => [] });
  assert.ok(wc.some((c) => c.exe.endsWith("ZCode.exe") && c.cjs.endsWith("zcode.cjs")), JSON.stringify(wc));
  have.clear();
  assert.deepEqual(zcodeLauncher({ platform: "linux", env: {}, home: "/h", readdir: () => [], exists: ex, onPath: () => "/usr/bin/zcode" }), { cmd: "/usr/bin/zcode", prefix: [], env: {}, source: "zcode on PATH" });
  const ov = zcodeLauncher({ platform: "linux", env: { RESPONDER_ZCODE_CMD: JSON.stringify(["node", "/x/zcode.cjs"]) }, home: "/h", readdir: () => [], exists: ex, onPath: () => "" });
  assert.deepEqual([ov.cmd, ov.prefix], ["node", ["/x/zcode.cjs"]]);
  assert.throws(() => zcodeLauncher({ platform: "linux", env: { RESPONDER_ZCODE_CMD: "[]" }, home: "/h", readdir: () => [], exists: ex, onPath: () => "" }), /non-empty/);
});

test("ZCode's own failures become actionable messages, and a person-only step says so", () => {
  const hint = "sign in once: zcode login zai";
  assert.match(classifyZcodeError("statusCode: 401 Error: Turn execution failed", hint), /HTTP 401.*not signed in.*sign in once/);
  assert.match(classifyZcodeError("Error: Select a model before sending a message", hint), /no usable model.*sign in once/);
  assert.match(classifyZcodeError("Error: System credential storage is unavailable. Unlock the OS credential store", hint), /^NEEDS YOU/);
  assert.match(classifyZcodeError("SQLite migration initialization failed for x", hint), /wrong Node|holds it/);
  assert.match(classifyZcodeError("HTTP 429 rate limit", hint), /rate limited or out of quota/);
});

test("the sign-in link is taken from the CLI's output and opened with the platform's own opener; nothing drives the page", () => {
  assert.equal(extractUrl("Open this URL to sign in:"), "");
  assert.equal(extractUrl(">>> https://chat.z.ai/api/oauth/authorize?client_id=a&state=b."), "https://chat.z.ai/api/oauth/authorize?client_id=a&state=b");
  assert.deepEqual(openerFor("linux", "https://x"), { cmd: "xdg-open", argv: ["https://x"] });
  assert.deepEqual(openerFor("darwin", "https://x"), { cmd: "open", argv: ["https://x"] });
  assert.equal(openerFor("win32", "https://x").cmd, "rundll32");
});

test("the CLI runs against the responder's own data folder, never the user's, and the host entry names the agent as an mcp model", () => {
  const env = zcodeBaseEnv({ env: { ELECTRON_RUN_AS_NODE: "1" } });
  assert.equal(env.ZCODE_DATA_BASE_DIR, process.env.ZCODE_DATA_BASE_DIR || zcodeDataDir());
  assert.ok(!zcodeDataDir().includes(path.join(os.homedir(), ".zcode")), "not the app's ~/.zcode");
  assert.equal(env.ELECTRON_RUN_AS_NODE, "1");
  const t = hostModelEntry("zcode");
  assert.match(t, /model_type = "mcp"/); assert.match(t, /api_endpoint = "mcp:agent:zcode"/); assert.match(t, /identifier = "zcode"/);
});

test("with concurrency 2 two answers run at the same time; with 1 they run one after the other", async () => {
  const mk = async (concurrency) => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "responder-test-"));
    const reqs = ["ar-1111111111111111", "ar-2222222222222222"].map((id) => ({ id, status: "pending", tool: "agent_x", input: { kind: "model_call", instruction: "Say hi." } }));
    const { script, reports } = fakeHost(dir, reqs);
    fakeEngine(dir, `process.stdin.on('data',()=>{});process.stdin.on('end',()=>setTimeout(()=>process.stdout.write('ok\\n'),700));`);
    const mcp = new McpClient(process.execPath, [script], process.env);
    await mcp.start();
    const t0 = Date.now();
    const r = await processOnce({ mcp, agent: "x", engine: { name: "custom", run: ENGINES.custom }, timeoutMs: 20000, dryRun: false, seen: new Set(), concurrency });
    const ms = Date.now() - t0;
    mcp.stop();
    assert.equal(r.answered, 2);
    assert.equal(fs.readFileSync(reports, "utf8").trim().split("\n").length, 2);
    return ms;
  };
  const serial = await mk(1), parallel = await mk(2);
  assert.ok(serial >= 1350, `serial ${serial} ms`);
  assert.ok(parallel < serial - 400, `parallel ${parallel} ms vs serial ${serial} ms`);
});

test("a failure whose message is on stdout (a usage limit) keeps that message", async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "responder-test-"));
  fakeEngine(dir, `process.stdout.write('You have hit your session limit\\n');process.exit(1);`);
  const r = await ENGINES.custom({ instruction: "x", system: "", context: "" }, { timeoutMs: 20000 });
  assert.equal(r.ok, false);
  assert.match(r.error, /exited 1: .*session limit/);
});

test("keeps asking for requests while an engine run is long, so the host does not count it absent", async () => {
  let polls = 0;
  const mcp = { tool: async (name) => {
    if (name === "ozone_agent_requests") { polls++; return JSON.stringify({ requests: polls === 1 ? [{ id: "r1", status: "pending", tool: "model_call", input: { kind: "model_call", instruction: "hi" } }] : [] }); }
    return "{}";
  } };
  const engine = { name: "slow", run: () => new Promise((r) => setTimeout(() => r({ ok: true, text: "ok" }), 250)) };
  await processOnce({ mcp, agent: "a", engine, timeoutMs: 1000, seen: new Set(), keepAliveMs: 50 });
  assert.ok(polls >= 3, `polled ${polls} times`);
});
