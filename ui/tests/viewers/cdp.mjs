// Minimal headless-Chromium driver over the DevTools protocol (no dependencies; Node >= 22 global WebSocket).
// usage: import { withPage } from "./cdp.mjs";  await withPage(async (page) => { await page.goto(url); await page.waitTitle(/READY/); await page.shot(path); const v = await page.eval("1+1"); });
import { spawn, execSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function withPage(fn, { width = 1300, height = 700, chromium = process.env.CHROMIUM ?? "chromium-browser", port = 9300 + Math.floor(Math.random() * 500) } = {}) {
  // snap chromium can only touch files under $HOME: keep its profile there
  const profile = fs.mkdtempSync(path.join(os.homedir(), "ozone-ui-test", "profile-"));
  const proc = spawn(chromium, ["--headless=new", "--no-sandbox", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--enable-precise-memory-info", "--js-flags=--expose-gc",
    `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, `--window-size=${width},${height}`, "about:blank"], { stdio: "ignore" });
  try {
    let targets;
    for (let i = 0; i < 400; i++) { try { targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json(); if (targets.some((t) => t.type === "page")) break; } catch { /* starting */ } await sleep(200); }
    const target = targets.find((t) => t.type === "page");
    const ws = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
    let id = 0; const pending = new Map();
    ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id && pending.has(d.id)) { pending.get(d.id)(d); pending.delete(d.id); } };
    const send = (method, params = {}) => new Promise((res, rej) => { const i = ++id; pending.set(i, (d) => (d.error ? rej(new Error(method + ": " + d.error.message)) : res(d.result))); ws.send(JSON.stringify({ id: i, method, params })); });
    await send("Page.enable"); await send("Runtime.enable");
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
    const page = {
      profile,
      /** summed resident memory (MB) of every process of THIS browser instance */
      rssMB() { try { const out = execSync(`ps -eo rss,args`, { encoding: "utf8" }); let kb = 0; for (const l of out.split("\n")) if (l.includes(profile)) kb += parseInt(l.trim().split(/\s+/)[0], 10) || 0; return kb / 1024; } catch { return NaN; } },
      send,
      async goto(url) { await send("Page.navigate", { url }); await sleep(300); },
      async eval(expr) { const r = await send("Runtime.evaluate", { expression: expr, returnByValue: true, awaitPromise: true }); if (r.exceptionDetails) throw new Error(JSON.stringify(r.exceptionDetails).slice(0, 300)); return r.result.value; },
      async waitTitle(re, timeoutMs = 120000) { const t0 = Date.now(); for (;;) { const t = await page.eval("document.title"); if (re.test(t)) return t; if (Date.now() - t0 > timeoutMs) throw new Error("timeout waiting for title " + re + " (last: " + t + ")"); await sleep(250); } },
      async shot(file) { const r = await send("Page.captureScreenshot", { format: "png" }); fs.writeFileSync(file, Buffer.from(r.data, "base64")); },
      async heapMB() { return (await page.eval("(performance.memory.usedJSHeapSize/1048576)")); },
    };
    return await fn(page);
  } finally {
    proc.kill("SIGKILL");
    try { fs.rmSync(profile, { recursive: true, force: true }); } catch { /* best effort */ }
  }
}
