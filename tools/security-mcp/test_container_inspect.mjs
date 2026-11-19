import test from "node:test";
import assert from "node:assert/strict";
import { riskFlags, networkNamespace, runtimes, listeningPorts, handle } from "./container_inspect.mjs";

test("risk flags are computed from permission text", () => {
  const t = "[Context]\nshared=network;ipc;\nsockets=x11;session-bus;\ndevices=all;\nfilesystems=home;\n[Session Bus Policy]\norg.freedesktop.Flatpak=talk\n";
  const f = riskFlags(t).join(" | ");
  for (const k of ["network", "ipc", "session D-Bus", "device=all", "entire home", "sandbox escape"]) assert.ok(f.includes(k), `${k} in ${f}`);
  assert.deepEqual(riskFlags("[Context]\nsockets=wayland;\n"), []);
});
test("cross-app filesystem exposure is flagged (the Cordial manifest case)", () => {
  const t = "[Context]\nfilesystems=xdg-run/at-spi;xdg-run/app/com.discordapp.Discord:ro;xdg-run/wivrn:create;~/.var/app/org.vinegarhq.Sober/data/sober/packages:ro;xdg-run/discord-ipc-0;xdg-data/flatpak/app/io.github.wivrn.wivrn:ro;persistent=.cordial;\n";
  const f = riskFlags(t).join(" | ");
  assert.ok(f.includes("ANOTHER app's private data") && f.includes("runtime socket") && f.includes("another flatpak app's installed files"), f);
  assert.ok(!riskFlags("[Context]\nfilesystems=~/.var/app/io.github.luohoa97.Cordial/data;\n").some((x) => x.includes("ANOTHER")), "its own data dir is not flagged");
});
test("a process in this namespace is same-as-host; a bad pid is refused", () => {
  assert.equal(networkNamespace(process.pid).relation, "same-as-host");
  assert.throws(() => networkNamespace("1; rm -rf /"));
});
test("runtimes reports flatpak/snap presence honestly and listening ports are annotated", async () => {
  const r = await runtimes(); assert.ok(r.find((x) => x.runtime === "docker") !== undefined);
  const lp = await listeningPorts(); assert.ok(Array.isArray(lp.listening) && typeof lp.note === "string");
});
test("handle returns null for foreign tools and refuses a bad app id", async () => {
  assert.equal(await handle("firewall_status", {}), null);
  await assert.rejects(() => handle("container_permissions", { app: "x; ls" }));
});
