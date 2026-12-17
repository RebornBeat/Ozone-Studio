// graph_crosslink {a, b, types?}: CROSS-MODALITY links between two recorded graphs (queue "Cross-links": CAD <-> mesh <-> PCB). Written 2026-11-22, NOT yet run.
// Reads both ModalityGraph containers' graph files, matches nodes by a NORMALISED HANDLE (lowercase alphanumerics of the name, plus a "reference" / "value" / "label" property when present;
// e.g. a PCB Component "U1" or mounting-hole part "mh1" with a CAD solid labelled "U1"/"MH1", or a mesh object named like a CAD feature). A match is a present edge; a pair with no match
// has none — there is no score. Exact-handle matching only (no fuzzy guessing); handles shorter than 2 characters and generic words are skipped and counted in `skipped`.
// Records one small "CrossLink" graph (Link nodes with the two node ids + types) and RelatedTo edges between the two graph containers (discovered_via ToolOutput).
import fs from "node:fs";
import path from "node:path";
import { getContainer, addEdges, edge } from "../shared/study_record.mjs";
import { recordGraph, dataDir } from "../shared/graph_record.mjs";
import { internalTokenValue } from "../shared/guard.mjs";

// 2026-12-17 (call-site row 179): no longer a filter. A generic name still nominates and the judge sees both nodes; kept as the record of which names are weak evidence.
const GENERIC = new Set(["body", "part", "mesh", "object", "node", "group", "default", "none", "board", "sketch", "cube", "plane", "origin", "scene", "root"]);
// K17 CROSS (EDITED 2026-11-25, not run): TYPED cross-modal relationships. When an exact-handle (or Lexeme-hub) link joins two graphs of these modalities, the Link carries the
// declared relationship type of the modality that owns it (direction from → to), and the two graph containers get one container edge of that type. No rule = plain Link.
// ExportsToMJCF additionally requires the kinematics graph's subject to be an MJCF file (.xml / .mjcf); ThermalBridgeTo is NOT here (it needs zone adjacency in the thermal graph).
const TYPED = [
  { a: ["image", "video", "chemistry", "dna"], b: ["text", "document"], type: "DescribedBy", from: "a" },
  { a: ["video"], b: ["audio", "speech", "music"], type: "SynchronizedWith", from: "a" },
  // 2026-12-03: audio and EEG graphs are described by text through the same exact-handle link as image / video (the reserved reasons claimed this rule; it did not exist)
  { a: ["audio", "speech", "music", "eeg"], b: ["text", "document"], type: "DescribedBy", from: "a" },
  { a: ["geospatial"], b: ["text", "document"], type: "GeocodedFrom", from: "a" },
  { a: ["sonar", "radar"], b: ["image"], type: "FormsImageOf", from: "a" },
  { a: ["sonar"], b: ["geospatial"], type: "GeoreferencedAt", from: "a" },
  { a: ["3D", "3d", "mesh"], b: ["audio", "speech", "music"], type: "SoundDescribes", from: "b" },
  { a: ["3D", "3d", "mesh"], b: ["hyperspectral"], type: "MaterialFrom126", from: "a" },
  // 2026-12-16 (cross-modal relation rules that did not exist; each only LABELS a link the exact-handle / identifier / spatiotemporal nominator already nominated and the judge confirmed)
  { a: ["audio", "speech"], b: ["text", "document"], type: "TranscribedTo", from: "a" },
  { a: ["video"], b: ["text", "document"], type: "TranscribedAs", from: "a" },
  { a: ["math", "chemistry", "dna", "image"], b: ["code"], type: "ImplementedBy", from: "a" },
  { a: ["math"], b: ["image"], type: "RepresentedBy", from: "a" },
  { a: ["image"], b: ["math", "chemistry"], type: "Represents", from: "a" },
  { a: ["image"], b: ["text", "document"], type: "Describes", from: "b" },
  { a: ["bci", "BCI"], b: ["kinematics"], type: "CommandsRobotJoint", from: "a" },
  { a: ["bci", "BCI"], b: ["eeg"], type: "ExtendedFromEEG", from: "a" },
  { a: ["thermal"], b: ["biology"], type: "AffectsBiologicalProcess", from: "a" },
  { a: ["sound"], b: ["sound"], type: "SameIndividualAs", from: "a" },
  { a: ["3D", "3d", "mesh"], b: ["kinematics"], type: "ExportsToMJCF", from: "a", when: (A, B) => /\.(xml|mjcf)$/i.test(String(B.subject ?? "")) },
];
function typedRule(A, B) {
  for (const r of TYPED) {
    if (r.a.includes(A.modality) && r.b.includes(B.modality) && (!r.when || r.when(A, B))) return { type: r.type, swap: r.from === "b" };
    if (r.a.includes(B.modality) && r.b.includes(A.modality) && (!r.when || r.when(B, A))) return { type: r.type, swap: r.from === "a" };
  }
  return null;
}

// JUDGE (2026-12-15, EDITED not run): an exact-handle match only NOMINATES. The host's yes/no strength-N vote (POST /judge/yes_no) sees BOTH nodes' real content (type, name, properties, the
// handle that nominated them) and decides: YES keeps the link, NO records it as `rejected_by_judge` (kept in the output, no edge), and when no judgment could be obtained (no token, host down,
// every vote failed) the link stays NOMINATED and is marked judged:false — never silently accepted as confirmed, never dropped. Site: identity_equivalence for a shared identifier handle,
// relationship_judgement when a typed rule names the relationship. The tools-are-guests doctrine: a tool's output nominates, the judge decides.
const brief = (n, g) => JSON.stringify({ graph_kind: g.kind, graph_subject: g.subject, modality: g.modality, node_type: n.node_type, name: n.name, content: String(n.content ?? "").slice(0, 400), properties: Object.fromEntries(Object.entries(n.properties ?? {}).filter(([, v]) => ["string", "number", "boolean"].includes(typeof v)).slice(0, 20)) });
async function judgeLink(site, question, context) {
  const tok = internalTokenValue(); if (!tok) return { judged: false, why: "no internal token available" };
  const host = process.env.OZONE_HOST ?? "http://127.0.0.1:50051";
  try {
    const res = await fetch(`${host}/judge/yes_no`, { method: "POST", headers: { "content-type": "application/json", "x-oz-internal": tok }, body: JSON.stringify({ site, question, context }) });
    const j = await res.json().catch(() => ({}));
    if (!j.success) return { judged: false, why: j.error ?? `host answered ${res.status}` };
    return { judged: true, yes: j.answer === "YES" };
  } catch (e) { return { judged: false, why: String(e.message ?? e) }; }
}
// STEP C (2026-12-16): a declared cross-modal REFERENCE node (CrossModalRef, CrossModalMaterialRef, CrossModalCommandRef ...) is a placeholder inside one graph; when a judged Link joins it to a node of the
// other graph the Link states `resolves_placeholder` and the side: the placeholder is resolved by the Link (both node ids), without rewriting the recorded graph file.
const placeholderOf = (n) => /^CrossModal\w*Ref$/.test(String(n?.node_type ?? ""));
// SPATIOTEMPORAL NOMINATOR (2026-12-16, step A): a sensor record and a geospatial region / point are linked ONLY on STATED evidence: an ABSOLUTE time (UTC / epoch seconds, never a relative clock, because
// every recording's own clock starts at 0 and would overlap every other) overlapping, AND a stated position inside the other's stated box (or two boxes intersecting). Both must state both; a record that states only one is
// counted in `not_verifiable`, never linked by default. It NOMINATES; the judge decides (relationship_judgement).
const SENSORS = new Set(["radar", "sonar", "electromagnetic", "thermal", "sound", "IMU", "imu", "audio", "image", "video", "depth", "hyperspectral"]);
const TKEYS = [["start_utc", "end_utc"], ["utc_start", "utc_end"], ["start_epoch_s", "end_epoch_s"], ["start_time_utc", "end_time_utc"]], TPOINT = ["utc", "timestamp_utc", "epoch_s", "time_utc"];
function absTime(n) {
  const p = n.properties ?? {};
  const val = (v) => typeof v === "number" ? (v >= 1e9 && v < 4e9 ? v : null) : typeof v === "string" ? (Number.isFinite(Date.parse(v)) ? Date.parse(v) / 1000 : null) : null;
  for (const [a, b] of TKEYS) { const x = val(p[a]), y = val(p[b]); if (x != null && y != null) return [Math.min(x, y), Math.max(x, y)]; }
  for (const k of TPOINT) { const x = val(p[k]); if (x != null) return [x, x]; }
  return null;
}
function geoOf(n) {
  const p = n.properties ?? {}; const num = (v) => typeof v === "number" && Number.isFinite(v) ? v : null;
  const lat = num(p.lat ?? p.latitude), lon = num(p.lon ?? p.longitude);
  if (lat != null && lon != null) return { box: [lon, lat, lon, lat] };
  const b = [num(p.min_lon), num(p.min_lat), num(p.max_lon), num(p.max_lat)];
  return b.every((x) => x != null) ? { box: b } : null;
}
const boxesMeet = (a, b) => a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3];
const norm = (s) => String(s ?? "").toLowerCase().replace(/[^a-z0-9]+/g, "");
async function loadGraph(id) {
  const c = await getContainer(id);
  const rel = c?.local_state?.storage?.object_store_path;
  if (!rel) throw new Error(`container ${id} has no graph file (is it a ModalityGraph?)`);
  return { c, g: JSON.parse(fs.readFileSync(path.join(dataDir(), rel), "utf8")) };
}
function handles(g, types) {
  const m = new Map(); let skipped = 0;
  for (const n of g.nodes) {
    if (types && !types.includes(n.node_type)) continue;
    const hs = new Set([norm(n.name), norm(n.properties?.reference), norm(n.properties?.label), norm(n.properties?.value), norm(n.properties?.accession), norm(n.properties?.gene), norm(n.properties?.identifier), norm(n.properties?.inchikey), norm(n.properties?.cid),
      // 2026-12-16 (call site 169, step A): more STATED identifiers a file can carry: a UniProt / PDB / Ensembl id, the file's own content hash (the same file in two modalities), and a gene symbol
      norm(n.properties?.uniprot), norm(n.properties?.pdb_id), norm(n.properties?.ensembl_id), norm(n.properties?.symbol), norm(n.properties?.sha256), norm(n.properties?.content_hash), norm(n.properties?.file_hash)].filter(Boolean));
    // an ORF's translation equal to a protein sequence (exact residue-for-residue equality of two STATED sequences, 20 residues or more so a short motif never links two records by chance)
    for (const k of ["translation", "protein_sequence", "sequence"]) { const q = norm(n.properties?.[k]); if (q.length >= 20) hs.add(`seq:${q}`); }
    // J14 (EDITED 2026-11-25, uncompiled/untested): the LEXEME HUB join — two nodes that reference the SAME Lexeme container (property `lexeme_container`, written by speech_links / eeg_trials) are linked even when their names differ (e.g. an EEG Trial's LexemeRef "pat" and an audio Word "Pat"). Exact container id, no fuzziness.
    if (n.properties?.lexeme_container != null) { const h = `lex:${n.properties.lexeme_container}`; (m.get(h) ?? m.set(h, []).get(h)).push(n); }
    for (const h of hs) { if (h.length < 2 || /^\d+$/.test(h)) { skipped++; continue; } (m.get(h) ?? m.set(h, []).get(h)).push(n); }
  }
  return { m, skipped };
}
export async function crosslink(input) {
  const a = Number(input.a), b = Number(input.b);
  if (!Number.isFinite(a) || !Number.isFinite(b) || a === b) throw new Error("`a` and `b` must be two different graph container ids");
  const [A, B] = [await loadGraph(a), await loadGraph(b)];
  const types = Array.isArray(input.types) ? input.types.map(String) : null;
  const ha = handles(A.g, types), hb = handles(B.g, types);
  const nodes = [{ node_type: "CrossLink", name: `${A.g.kind} <-> ${B.g.kind}`, content: `links between graph ${a} (${A.g.subject}) and graph ${b} (${B.g.subject})`, properties: { graph_a: a, graph_b: b, modality_a: A.g.modality, modality_b: B.g.modality } }];
  const edges = []; const rule = typedRule(A.g, B.g);
  const rejected = [], unjudged = []; let yes = 0;
  const judge = input.judge !== false;   // default ON; `judge:false` records the nominations unjudged (marked), for an offline run
  // A handle shared by many records on both sides nominates n x m pairs. They are searched by halves: a part is set aside only when the judge unanimously confirms
  // that nothing in one list is the same thing as anything in the other; otherwise the larger list is halved, down to single pairs, which get the vote below.
  const pairsToJudge = async (h, na, nb) => {
    if (!judge || na.length * nb.length <= 4) return na.flatMap((x) => nb.map((y) => [x, y]));
    const out = [], open = [[na, nb]];
    while (open.length) {
      const [xs, ys] = open.pop();
      if (xs.length === 1 && ys.length === 1) { out.push([xs[0], ys[0]]); continue; }
      const none = await judgeLink("identity_equivalence", `Is it true that NO record in list A names the same real-world thing as ANY record in list B? They were nominated because all of them carry the exact handle "${h}".`, `A:\n${xs.map((x) => brief(x, A.g)).join("\n")}\nB:\n${ys.map((y) => brief(y, B.g)).join("\n")}`);
      if (none.judged && none.yes) { rejected.push({ handle: h, a: `${xs.length} record(s)`, b: `${ys.length} record(s)` }); continue; }
      if (xs.length >= ys.length) { const m = xs.length >> 1; open.push([xs.slice(0, m), ys], [xs.slice(m), ys]); }
      else { const m = ys.length >> 1; open.push([xs, ys.slice(0, m)], [xs, ys.slice(m)]); }
    }
    return out;
  };
  for (const [h, na] of ha.m) {
    const nb = hb.m.get(h); if (!nb) continue;
    for (const [x, y] of await pairsToJudge(h, na, nb)) {
      let verdict = { judged: false, why: "judge switched off by the caller" };
      if (judge) {
        const site = rule ? "relationship_judgement" : "identity_equivalence";
        const question = rule ? `Does the relationship ${rule.type} hold between record A (graph ${A.g.kind}) and record B (graph ${B.g.kind})? The pair was nominated because both carry the exact handle "${h}".` : `Do record A and record B name the SAME real-world thing? They were nominated because both carry the exact handle "${h}"; a shared name alone is not proof.`;
        verdict = await judgeLink(site, question, `A: ${brief(x, A.g)}\nB: ${brief(y, B.g)}`);
      }
      if (verdict.judged && !verdict.yes) { rejected.push({ handle: h, a: `${x.node_type} ${x.name}`, b: `${y.node_type} ${y.name}` }); continue; }   // NO: no edge; reported, not hidden
      if (verdict.judged) yes++; else unjudged.push({ handle: h, why: verdict.why });
      const id = nodes.push({ node_type: "Link", name: h, content: `${A.g.kind}:${x.node_type} "${x.name}" = ${B.g.kind}:${y.node_type} "${y.name}"`, properties: { handle: h, a_node: x.node_id, a_type: x.node_type, a_name: x.name, b_node: y.node_id, b_type: y.node_type, b_name: y.name, judged: verdict.judged, ...(placeholderOf(x) || placeholderOf(y) ? { resolves_placeholder: true, placeholder_side: placeholderOf(x) ? "a" : "b" } : {}), ...(rule ? { relationship: rule.type, relationship_from: rule.swap ? "b" : "a" } : {}) } });
      edges.push({ from_node: 1, to_node: id, edge_type: "Contains" });
    }
  }
  // SHARED-SOURCE passes (2026-12-16, step A): a RELATIVE clock is valid evidence exactly when both records state the SAME source identity (one clock domain): a keyframe extracted from a video is on the video's own
  // clock; a decoded BCI command and a controller input of one session are on that session's clock; a service port is an identity, not a time. Each pass NOMINATES from STATED properties only (the producing
  // tool must write the provenance: source_video / source_hash, session_id, port(s)); a record that states a time but no source (or the reverse) is listed `not_verifiable`, never linked by default.
  const nominate = async (x, y, h, nominator, question, ctx, extra) => {
    let verdict = { judged: false, why: "judge switched off by the caller" };
    if (judge) verdict = await judgeLink("relationship_judgement", question, `A: ${brief(x, A.g)}\nB: ${brief(y, B.g)}\n${ctx}`);
    if (verdict.judged && !verdict.yes) { rejected.push({ handle: h, a: `${x.node_type} ${x.name}`, b: `${y.node_type} ${y.name}` }); return; }
    if (verdict.judged) yes++; else unjudged.push({ handle: h, why: verdict.why });
    const id = nodes.push({ node_type: "Link", name: h, content: `${A.g.kind}:${x.node_type} "${x.name}" ~ ${B.g.kind}:${y.node_type} "${y.name}" (${nominator})`, properties: { handle: h, nominator, a_node: x.node_id, a_type: x.node_type, a_name: x.name, b_node: y.node_id, b_type: y.node_type, b_name: y.name, judged: verdict.judged, ...extra, ...(rule ? { relationship: rule.type, relationship_from: rule.swap ? "b" : "a" } : {}) } });
    edges.push({ from_node: 1, to_node: id, edge_type: "Contains" }); shared++;
  };
  const num1 = (v) => (typeof v === "number" && Number.isFinite(v) ? v : null);
  const relTime = (n) => { const p = n.properties ?? {}, tr = n.time_range ?? p.time_range; const s0 = num1(tr?.start) ?? num1(p.start_time) ?? num1(p.time_s) ?? num1(p.timestamp_s) ?? num1(p.frame_time_s); if (s0 == null) return null; const e0 = num1(tr?.end) ?? num1(p.end_time) ?? s0; return [s0, Math.max(s0, e0)]; };
  const gap = (a, b) => Math.max(0, Math.max(a[0], b[0]) - Math.min(a[1], b[1]));
  const notShared = []; let shared = 0;
  const pair = (m1, m2) => { const ms = (g, set) => set.includes(g.modality); return ms(A.g, m1) && ms(B.g, m2) ? [A, B, false] : ms(B.g, m1) && ms(A.g, m2) ? [B, A, true] : null; };
  // (1) a video scene / frame / shot and an image keyframe taken from that video: the image states its source (source_video = the video's file name or hash) and its own timestamp on the video's clock
  const vi = pair(["video"], ["image"]);
  if (vi) {
    const [V, I] = vi; const vname = norm(path.basename(String(V.g.subject ?? "")).replace(/\.[^.]+$/, ""));
    const vh = new Set(V.g.nodes.flatMap((n) => [n.properties?.sha256, n.properties?.content_hash, n.properties?.file_hash].filter(Boolean).map(norm)));
    const fps = V.g.nodes.map((n) => num1(n.properties?.fps)).find((x) => x != null);
    for (const y of I.g.nodes) {
      const sv = norm(String(y.properties?.source_video ?? y.properties?.source_hash ?? "")); if (!sv) continue;
      if (!(vh.has(sv) || (vname.length >= 2 && (sv === vname || sv.endsWith(vname))))) continue;
      const ty = relTime(y); if (!ty) { notShared.push({ b: `${y.node_type} ${y.name}`, why: "the image names its source video but states no timestamp" }); continue; }
      const tol = fps ? 1 / fps : 0;
      for (const x of V.g.nodes) { if (!/frame|scene|shot/i.test(String(x.node_type))) continue; const tx = relTime(x); if (!tx || gap([ty[0] - tol, ty[1] + tol], tx) > 0) continue;
        const [xa, ya, gx, gy] = V === A ? [x, y, A, B] : [y, x, A, B];
        await nominate(xa, ya, `kf:${xa.node_id}-${ya.node_id}`, "shared-source-clock: keyframe of the video", `Is the image record the keyframe of this video moment? Nominated because the image states its source video and its timestamp falls inside the video record's stated time span (tolerance one frame period when fps is stated).`, `video span (s): ${tx.join("..")}; image timestamp (s): ${ty.join("..")}; fps: ${fps ?? "not stated"}`, { source: "video", time_video: tx, time_image: ty }); }
    }
  }
  // (2) a decoded BCI command and a controller input of the SAME stated session, within the STATED latency window (never an assumed one)
  const bk = pair(["bci", "BCI"], ["kinematics", "control"]);
  if (bk) {
    const [Bc, K] = bk;
    for (const x of Bc.g.nodes) { const sx = x.properties?.session_id; if (sx == null) continue; const tx = relTime(x); if (!tx) { notShared.push({ a: `${x.node_type} ${x.name}`, why: "a session id but no time" }); continue; }
      for (const y of K.g.nodes) { if (y.properties?.session_id !== sx) continue; const ty = relTime(y); if (!ty) continue;
        const w = num1(x.properties?.latency_window_s) ?? num1(y.properties?.latency_window_s);
        if (w == null) { notShared.push({ a: `${x.node_type} ${x.name}`, b: `${y.node_type} ${y.name}`, why: "same session, but no latency window is stated: none is assumed" }); continue; }
        if (gap(tx, ty) > w) continue;
        const [xa, ya] = Bc === A ? [x, y] : [y, x];
        await nominate(xa, ya, `cmd:${xa.node_id}-${ya.node_id}`, "shared-source-clock: command and controller input of one session", `Is the controller input the effect of the decoded BCI command? Nominated because both state session ${sx} and their times lie within the stated latency window of ${w} s.`, `command (s): ${tx.join("..")}; input (s): ${ty.join("..")}; stated window: ${w} s`, { session_id: sx, latency_window_s: w }); } }
  }
  // (3) a network service port and the code that implements it: an identity match, not a time: the code STATES the port (a `ports` property) or names it beside listen / bind / port in its own text
  const nc = pair(["network"], ["code"]);
  if (nc) {
    const [N, Cg] = nc;
    for (const x of N.g.nodes) { const port = num1(x.properties?.port) ?? num1(x.properties?.local_port) ?? num1(x.properties?.dst_port); if (port == null || port < 1 || port > 65535) continue;
      const re = new RegExp(`\\b(listen|bind|port|serve)\\w*[^\\n]{0,40}\\b${port}\\b`, "i");
      for (const y of Cg.g.nodes) { const ps = [].concat(y.properties?.ports ?? y.properties?.port ?? []).map(Number); const stated = ps.includes(port); const named = !stated && re.test(String(y.content ?? "")); if (!stated && !named) continue;
        const [xa, ya] = N === A ? [x, y] : [y, x];
        await nominate(xa, ya, `port:${port}:${xa.node_id}-${ya.node_id}`, `shared-identity: service port ${port}`, `Does this code implement the service listening on port ${port}? Nominated because the code ${stated ? "states" : "names beside listen / bind / port"} that port.`, `port: ${port}; basis: ${stated ? "stated ports property" : "text match beside listen / bind / port"}`, { port, basis: stated ? "stated" : "text" }); } }
  }
  // SPATIOTEMPORAL pass: only a geospatial graph against a sensor graph (the region the sensor looked at), stated absolute time AND stated position on both sides
  const notVerifiable = []; let spatiotemporal = 0;
  if ((A.g.modality === "geospatial" && SENSORS.has(B.g.modality)) || (B.g.modality === "geospatial" && SENSORS.has(A.g.modality))) {
    for (const x of A.g.nodes) for (const y of B.g.nodes) {
      const [tx, ty, gx, gy] = [absTime(x), absTime(y), geoOf(x), geoOf(y)];
      if (!gx || !gy) continue;                                   // no position on one side: nothing to compare
      if (!tx || !ty) { notVerifiable.push({ a: `${x.node_type} ${x.name}`, b: `${y.node_type} ${y.name}`, why: "one side states no absolute time" }); continue; }
      if (!(tx[0] <= ty[1] && ty[0] <= tx[1]) || !boxesMeet(gx.box, gy.box)) continue;
      const h = `st:${x.node_id}-${y.node_id}`; let verdict = { judged: false, why: "judge switched off by the caller" };
      if (judge) verdict = await judgeLink("relationship_judgement", `Does the sensor record B (graph ${B.g.kind}) belong to the place and time of record A (graph ${A.g.kind})? Nominated because B's stated position lies in A's stated box and their stated absolute times overlap.`, `A: ${brief(x, A.g)}\nB: ${brief(y, B.g)}\nA time (UTC s): ${tx.join("..")}; B time: ${ty.join("..")}; A box: ${gx.box.join(",")}; B box: ${gy.box.join(",")}`);
      if (verdict.judged && !verdict.yes) { rejected.push({ handle: h, a: `${x.node_type} ${x.name}`, b: `${y.node_type} ${y.name}` }); continue; }
      if (verdict.judged) yes++; else unjudged.push({ handle: h, why: verdict.why });
      const id = nodes.push({ node_type: "Link", name: h, content: `${A.g.kind}:${x.node_type} "${x.name}" ~ ${B.g.kind}:${y.node_type} "${y.name}" (stated time and position coincide)`, properties: { handle: h, nominator: "spatiotemporal", a_node: x.node_id, a_type: x.node_type, a_name: x.name, b_node: y.node_id, b_type: y.node_type, b_name: y.name, judged: verdict.judged, time_a: tx, time_b: ty, box_a: gx.box, box_b: gy.box, ...(rule ? { relationship: rule.type, relationship_from: rule.swap ? "b" : "a" } : {}) } });
      edges.push({ from_node: 1, to_node: id, edge_type: "Contains" }); spatiotemporal++;
    }
  }
  const links = nodes.length - 1;
  // the TYPED container edge needs at least one link the judge CONFIRMED; nominated-only links give the plain RelatedTo edge
  const typed = rule && yes > 0 ? rule.type : null;
  const out = { typed_relationship: typed, graph_a: { id: a, kind: A.g.kind, subject: A.g.subject, handles: ha.m.size }, graph_b: { id: b, kind: B.g.kind, subject: B.g.subject, handles: hb.m.size }, links, judged_yes: yes, rejected_by_judge: rejected, nominated_unjudged: unjudged.length, unjudged_reasons: [...new Set(unjudged.map((u) => u.why))], skipped_handles: ha.skipped + hb.skipped,
    not_verifiable_spatiotemporal: notVerifiable, spatiotemporal_links: spatiotemporal, shared_source_links: shared, not_verifiable_shared_source: notShared,
    not_computed: ["geometric correspondence (a shared name is not proof the shapes match; compare bbox/volume with mesh_study/cad_study)", "fuzzy / translated names", "positional alignment between CAD and PCB coordinate frames", "STEP C (resolving a CrossModalRef placeholder node inside a recorded graph to its target) is NOT done: the Link nodes of the CrossLink graph carry both node ids and both containers get the typed edge, but the recorded graph files themselves are not rewritten", "the shared-source nominators need the PRODUCING tool to write provenance (source_video and timestamp_s on a keyframe, session_id and latency_window_s on commands and inputs, ports on code): a graph that does not state it is listed not_verifiable, never linked"] };
  if (input.record !== false) {
    const rec = await recordGraph({ modality: "crosslink", kind: "crosslink", subject: `${A.g.subject}+${B.g.subject}`, nodes, edges, summary: [`CrossLink ${A.g.kind}(${a}) <-> ${B.g.kind}(${b}): ${links} exact-handle links.`] });
    out.recorded_container_id = rec.id;
    if (rec.id) { await addEdges(a, [edge(b, "RelatedTo")]); await addEdges(b, [edge(a, "RelatedTo")]); await addEdges(rec.id, [edge(a, "References"), edge(b, "References")]);
      if (typed) { const [f, t] = rule.swap ? [b, a] : [a, b]; await addEdges(f, [edge(t, typed)]); } }
  }
  return out;
}
