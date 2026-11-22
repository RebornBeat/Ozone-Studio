// Schematic parsing + connectivity from geometry, cross-checked against KiCad's OWN netlist (kicad-cli sch export netlist) on real sheets.
// Run: node --experimental-strip-types ui/tests/viewers/sch.test.ts   (needs ~/Apps/kicad-*.AppImage and the real sheets in ~/ozone-data/real/pcb)
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parseSch, connectivity, hierarchicalConnectivity, parseSExpr, kids } from "../../src/viewers/geom/kicadSch.ts";
let passed = 0; const t = (n: string, f: () => void) => { f(); passed++; console.log("ok -", n); };

const MINI = `(kicad_sch (version 20250114) (lib_symbols (symbol "Device:R" (symbol "R_1_1" (pin passive line (at 0 3.81 270) (length 1.27) (name "~") (number "1")) (pin passive line (at 0 -3.81 90) (length 1.27) (name "~") (number "2")))))
 (symbol (lib_id "Device:R") (at 100 50 0) (unit 1) (property "Reference" "R1") (property "Value" "1k"))
 (symbol (lib_id "Device:R") (at 120 50 90) (unit 1) (property "Reference" "R2") (property "Value" "2k"))
 (wire (pts (xy 100 46.19) (xy 100 40) (xy 110 40)))
 (wire (pts (xy 110 40) (xy 116.19 40) (xy 116.19 50)))
 (label "SIG" (at 105 40 0)))`;
t("known-answer sheet: R1 pin1 (top) and R2 (rotated 90°) pin joined through wires and named by a label", () => {
  const m = parseSch(MINI);
  assert.equal(m.symbols.length, 2);
  const r1 = m.symbols[0]; assert.ok(Math.abs(r1.pins[0].x - 100) < 1e-9 && Math.abs(r1.pins[0].y - 46.19) < 1e-9, `R1 pin 1 at (${r1.pins[0].x}, ${r1.pins[0].y}): lib (0, 3.81) is ABOVE the symbol on a y-down sheet`);
  const r2 = m.symbols[1]; const p = r2.pins[0]; assert.ok(Math.abs(p.x - 116.19) < 1e-9 && Math.abs(p.y - 50) < 1e-9, `R2 pin 1 at (${p.x}, ${p.y}) after a 90° counter-clockwise rotation (up → left on the y-down sheet; the real-netlist test below is what validates this convention)`);
  const c = connectivity(m); const n = c.nets.find((x) => x.pins.some((q) => q.ref === "R1" && q.pin === "1"))!;
  assert.equal(n.name, "SIG"); assert.deepEqual(n.pins.map((q) => `${q.ref}.${q.pin}`).sort(), ["R1.1", "R2.1"]);
});

// HIERARCHY (hierarchicalConnectivity, 2026-11-22): known-answer root + child sheet. Root: R1.1 wired to the sheet pin "SIG"; child: hierarchical label "SIG" wired to R2.1. Same net across files.
const LIB = `(lib_symbols (symbol "Device:R" (symbol "R_1_1" (pin passive line (at 0 3.81 270) (length 1.27) (name "~") (number "1")) (pin passive line (at 0 -3.81 90) (length 1.27) (name "~") (number "2")))))`;
const ROOT = `(kicad_sch (version 20250114) ${LIB}
 (symbol (lib_id "Device:R") (at 100 50 0) (unit 1) (property "Reference" "R1") (property "Value" "1k"))
 (wire (pts (xy 100 46.19) (xy 100 30) (xy 120 30)))
 (sheet (at 120 25) (size 20 10) (property "Sheetname" "sub") (property "Sheetfile" "child.kicad_sch") (pin "SIG" input (at 120 30 180))))`;
const CHILD = `(kicad_sch (version 20250114) ${LIB}
 (symbol (lib_id "Device:R") (at 60 50 0) (unit 1) (property "Reference" "R2") (property "Value" "2k"))
 (wire (pts (xy 60 46.19) (xy 60 30) (xy 40 30)))
 (hierarchical_label "SIG" (at 40 30 180)))`;
t("hierarchy: sheet pin SIG joins R1.1 (root) with R2.1 (child instance 'sub')", () => {
  const root = parseSch(ROOT); assert.equal(root.sheets[0].pins?.[0].name, "SIG");
  const h = hierarchicalConnectivity(root, (f) => (f === "child.kicad_sch" ? parseSch(CHILD) : null));
  const n = h.nets.find((x) => x.pins.some((q) => q.ref === "R1" && q.pin === "1"))!;
  assert.deepEqual(n.pins.map((q) => `${q.ref}.${q.pin}`).sort(), ["R1.1", "sub/R2.1"]);
  assert.deepEqual(h.missing, []);
  const alone = connectivity(root).nets.find((x) => x.pins.some((q) => q.ref === "R1"))!; assert.equal(alone.pins.length, 1, "per-file connectivity alone does not cross sheets");
});
t("hierarchy: a missing child file is REPORTED, not skipped silently; a self-containing sheet is cut", () => {
  const root = parseSch(ROOT);
  assert.equal(hierarchicalConnectivity(root, () => null).missing.length, 1);
  const selfRef = parseSch(CHILD.replace("(hierarchical_label", `(sheet (at 0 0) (size 5 5) (property "Sheetname" "again") (property "Sheetfile" "child.kicad_sch"))\n (hierarchical_label`));
  const h = hierarchicalConnectivity(root, (f) => (f === "child.kicad_sch" ? selfRef : null)); assert.equal(h.cut.length, 1);
});

const REAL = path.join(os.homedir(), "ozone-data", "real", "pcb");
const KICAD = fs.existsSync(path.join(os.homedir(), "Apps")) ? fs.readdirSync(path.join(os.homedir(), "Apps")).find((n) => /^kicad.*\.AppImage$/i.test(n)) : undefined;
const sheet = path.join(REAL, "ecc83-pp.kicad_sch");
if (KICAD && fs.existsSync(sheet)) {
  t("REAL ecc83-pp.kicad_sch: nets derived from geometry == KiCad's own netlist (pin partition)", () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "ozone-sch-")); const net = path.join(dir, "x.net");
    execFileSync(path.join(os.homedir(), "Apps", KICAD), ["kicad-cli", "sch", "export", "netlist", "--format", "kicadsexpr", "-o", net, sheet], { stdio: "ignore", timeout: 200000 });
    const root = parseSExpr(fs.readFileSync(net, "utf8"))[0] as any[];
    const truth: { name: string; pins: string[] }[] = [];
    for (const nets of kids(root, "nets")) for (const n of kids(nets, "net")) {
      const name = String(((n.find((c: any) => Array.isArray(c) && c[0] === "name") as any[]) ?? [])[1] ?? "");
      const pins = kids(n, "node").map((nd: any) => `${(nd.find((c: any) => c[0] === "ref") as any[])[1]}.${(nd.find((c: any) => c[0] === "pin") as any[])[1]}`);
      truth.push({ name, pins });
    }
    const m = parseSch(fs.readFileSync(sheet, "utf8"));
    const c = connectivity(m);
    console.log(`   ${m.symbols.length} symbols (${m.symbols.filter((s) => s.power).length} power), ${m.wires.length} wires, ${m.junctions.length} junctions → ${c.nets.length} nets; KiCad's netlist: ${truth.length} nets, ${truth.reduce((a, x) => a + x.pins.length, 0)} pins`);
    const mismatches: string[] = [];
    for (const tn of truth) {
      const mine = new Set(tn.pins.map((p) => c.netOfPin.get(p)));
      if (mine.size !== 1 || mine.has(undefined)) { mismatches.push(`${tn.name}: pins ${tn.pins.join(",")} fall in ${mine.size} derived nets`); continue; }
      const idx = [...mine][0] as number; const got = c.nets[idx].pins.map((p) => `${p.ref}.${p.pin}`).sort().join(","); const want = [...tn.pins].sort().join(",");
      if (got !== want) mismatches.push(`${tn.name}: derived ${got} vs netlist ${want}`);
    }
    assert.equal(mismatches.length, 0, mismatches.join("\n"));
  });
} else console.log("SKIPPED real-sheet netlist cross-check (no KiCad AppImage or sheet)");
console.log(`\n${passed} passed`);
