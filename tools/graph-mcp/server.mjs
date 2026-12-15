// Ozone-Studio graph MCP — turns a modality's RAW (or near-raw) file, traversed in chunks, into a real GRAPH (nodes + typed relationships) the host fans out (operator doctrine 2026-11-18).
// READ-ONLY on the input; fixed argv (python extractor in the Ears venv); the graph is recorded with tools/shared/graph_record.mjs (graphs/<modality>_<id>.json + a ModalityGraph container
// + edges to the subject's File container / sibling graphs). Extractors live in tools/graph-mcp/extractors/*.py (each header says what is built and what is not).
//   graph_modalities {}                 → modalities this tool can graph and the file types each accepts
//   graph_build {modality, path, record?, legacy?}  → for a format the HOST analyses: the host's ONE graph of the linked file (POST /graph/file; operator ruling
//     2026-11-30); for the tool's own formats / data products: extract + record. `legacy: true` runs the tool's own extractor for a host format as a labelled comparison.
// Env: OZONE_GRAPH_PORT (3289), OZONE_GRAPH_PYTHON (default ~/ozone-models/ears/ears-venv/bin/python).
import { createServer } from "node:http";
import { execFile } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { guardOk, internalTokenValue } from "../shared/guard.mjs";
import { recordGraph, dataDir } from "../shared/graph_record.mjs";
import { recordStudy, addEdges, edge, getContainer } from "../shared/study_record.mjs";
import { crosslink } from "./crosslink.mjs";

const PORT = Number(process.env.OZONE_GRAPH_PORT ?? 3289);
const HERE = path.dirname(fileURLToPath(import.meta.url));
const TOOLS_PY = path.join(os.homedir(), "ozone-models", "tools-venv", "bin", "python");   // numpy + sympy + shapely + trimesh + biopython + rdkit + opencv + scenedetect + tree-sitter (user-level venv)
const PY = process.env.OZONE_GRAPH_PYTHON ?? (fs.existsSync(TOOLS_PY) ? TOOLS_PY : path.join(os.homedir(), "ozone-models", "ears", "ears-venv", "bin", "python"));
const MODS = {
  code_symbols: { ext: [".rs", ".json"], graph: "structured" },
  identity_hub: { ext: [".json"], graph: "structured" },
  evidence_review: { ext: [".json"], graph: "structured" },
  protein_structure: { ext: [".pdb", ".ent", ".cif", ".mmcif"], graph: "structured" },   // 2026-11-26: residues, chain order, SS segments, every CA–CA contact   // E1 2026-11-26: accepted (YES) review findings
  corpus_index: { ext: [".json"], graph: "structured" },
  eeg_trials: { ext: [".json"], graph: "structured" },
  context_cells: { ext: [".jsonl"], graph: "structured" }, profile: { ext: [".json"], graph: "structured" }, run_record: { ext: [".json"], graph: "structured" }, span_events: { ext: [".jsonl"], graph: "structured" }, speech_links: { ext: [".jsonl"], graph: "structured" },
  phone_profile: { ext: [".json"], graph: "structured" },
  lexicon_timing: { ext: [".jsonl"], graph: "structured" },
  speech_corpus: { ext: [".jsonl"], graph: "structured" },
  mesh: { ext: [".obj", ".stl", ".glb", ".gltf", ".ply"], graph: "3d" }, pcb: { ext: [".kicad_pcb"], graph: "structured" }, dna: { ext: [".fa", ".fasta", ".fna"], graph: "structured" }, protein: { ext: [".faa", ".fasta"], graph: "structured" },
  radar: { ext: [".json"], graph: "structured" }, baseline: { ext: [".json"], graph: "structured" }, phylogeny: { ext: [".nwk", ".newick", ".tre", ".tree"], graph: "structured" }, expression: { ext: [".txt"], graph: "structured" }, regulatory: { ext: [".txt", ".tsv", ".csv"], graph: "structured" },
  chemistry: { ext: [".xyz"], graph: "structured" }, kinematics: { ext: [".urdf"], graph: "structured" },
  // LEGACY comparison modalities (2026-11-26): explicit `modality` only — `auto: false` keeps them out of the extension auto-pick so a .xyz / .urdf
  // still goes to the converged extractor by default (SUPERSEDED_CODE_REGISTER: retired after the native path is built, run and compared)
  chemistry_legacy: { ext: [".xyz"], graph: "structured", auto: false }, text_legacy: { ext: [".txt", ".md"], graph: "text", auto: false }, pcb_legacy: { ext: [".kicad_pcb"], graph: "structured", auto: false }, regulatory_legacy: { ext: [".txt", ".tsv", ".csv"], graph: "structured", auto: false }, phylogeny_legacy: { ext: [".nwk", ".newick", ".tre", ".tree"], graph: "structured", auto: false }, network_legacy: { ext: [".csv", ".json", ".gml"], graph: "structured", auto: false }, grid_legacy: { ext: [".npy", ".csv", ".mat"], graph: "image", auto: false }, signal_legacy: { ext: [".npz", ".npy", ".csv"], graph: "structured", auto: false }, geospatial_legacy: { ext: [".geojson", ".gpx"], graph: "structured", auto: false }, dna_legacy: { ext: [".fa", ".fasta", ".fna"], graph: "structured", auto: false }, protein_legacy: { ext: [".faa", ".fasta"], graph: "structured", auto: false }, kinematics_legacy: { ext: [".urdf"], graph: "structured", auto: false }, network: { ext: [".csv", ".json", ".gml"], graph: "structured" }, geospatial: { ext: [".geojson", ".gpx"], graph: "structured" },
  signal: { ext: [".npz", ".npy", ".csv"], graph: "structured" }, grid: { ext: [".npy", ".csv", ".mat"], graph: "image" }, audio: { ext: [".wav", ".mp3", ".flac", ".ogg", ".m4a"], graph: "audio" }, video: { ext: [".mp4", ".mkv", ".webm", ".mov", ".avi"], graph: "video" },
  lines: { ext: [".png", ".jpg", ".jpeg"], graph: "image" }, hue: { ext: [".png", ".jpg", ".jpeg"], graph: "image" },
  text: { ext: [".txt", ".md"], graph: "text" }, code: { ext: [".py", ".rs", ".js", ".mjs", ".ts"], graph: "code" }, math: { ext: [".math", ".txt"], graph: "structured" },
};
const AUTO = {   // auto-run analysis tools (autotool.py): tool -> accepted extensions + the study modality they record under
  autotool_scenes: { run: "scenes", ext: [".mp4", ".mkv", ".webm", ".mov", ".avi"], modality: "video", say: (r) => [`Native shot detection: ${r.native.scene_count} scenes over ${r.native.frames} frames at ${r.fps} fps (threshold ${r.native.threshold} — ${r.native.threshold_basis}; decoder ${r.decoder}).`] },
  autotool_mesh_check: { run: "mesh_check", ext: [".obj", ".stl", ".glb", ".gltf", ".ply"], modality: "3d", say: (r) => [`trimesh: ${r.watertight ? "watertight" : "open"}, ${r.winding_consistent ? "consistent" : "inconsistent"} winding, Euler number ${r.euler_number}${r.genus != null ? `, genus ${r.genus}` : ""}, ${r.bodies} bod${r.bodies === 1 ? "y" : "ies"}, ${r.faces} faces.`] },
  autotool_geo: { run: "geo", ext: [".geojson", ".json"], modality: "geospatial", say: (r) => [`shapely/pyproj: ${r.features.length} features, ${r.invalid} invalid; geodesic areas computed on the WGS84 ellipsoid.`] },
  autotool_protein: { run: "protein", ext: [".fa", ".fasta", ".faa"], modality: "proteomics", say: (r) => r.proteins.slice(0, 5).map((p) => `Protein ${p.id}: ${p.length} residues, mass ${p.molecular_weight} Da, isoelectric point ${p.isoelectric_point}, GRAVY ${p.gravy}, instability index ${p.instability_index}.`) },
  autotool_cinema: { run: "cinema", ext: [".mp4", ".mkv", ".webm", ".mov", ".avi"], modality: "video", say: (r) => [`Cinema: ${r.pacing.shots} shots, average length ${r.pacing.average_shot_length_s} s, rhythm CV ${r.pacing.shot_length_cv}.`, ...(r.composition_and_grade ? [`Grade: warm balance varies ${r.composition_and_grade.warm_balance_std_across_shots} across shots; ${JSON.stringify(r.composition_and_grade.value_key_counts)}.`] : []), ...(r.audio_visual_sync?.chance_median_distance_s != null ? [`Audio-visual sync: transitions ${r.audio_visual_sync.median_distance_to_nearest_onset_s} s from the nearest onset (chance ${r.audio_visual_sync.chance_median_distance_s} s).`] : [])] },
  autotool_vfx: { run: "vfx", ext: [".png", ".jpg", ".jpeg", ".webp", ".exr", ".tif", ".tiff"], modality: "image", second: true, say: (r) => [`VFX match: ${r.grain ? `grain ratio render/plate ${r.grain.ratio_render_over_plate}, ` : ""}${r.colour ? `colour deltaE of means ${r.colour.delta_e_of_means}, ` : ""}${r.matte ? `matte edge width ${r.matte.mean_edge_width_px} px` : "no alpha"}.`] },
  autotool_chem: { run: "chem", ext: [".sdf", ".smi", ".smiles"], modality: "chemistry", say: (r) => r.molecules.slice(0, 5).map((m) => `Molecule ${m.formula}: mass ${m.molecular_weight}, ${m.rings} rings, ${m.h_bond_donors} H-bond donors, ${m.h_bond_acceptors} acceptors, groups ${(Array.isArray(m.functional_groups) ? m.functional_groups.map((g) => g?.name ?? g?.group_type ?? String(g)) : Object.keys(m.functional_groups ?? {})).join(", ") || "none"}.`).concat(r.rejected?.length ? [`${r.rejected.length} of ${r.total} molecules rejected by the native parser (listed with errors).`] : []) },
};
const TOOLS = ["graph_modalities", "graph_build", "graph_crosslink", "judge_yes_no", "judge_measure", "phone_profile_export", "graph_query", "graph_index", "graph_hit", "graph_link", "graph_tokens", "capability_gap", ...Object.keys(AUTO)];
const run = (args, timeout) => new Promise((res) => execFile(PY, args, { timeout, maxBuffer: Infinity /* 2026-11-27: no fixed output cap (a large output failed the call) */, encoding: "utf8" }, (e, so, se) => res({ ok: !e, out: String(so ?? ""), err: String(se ?? e?.message ?? "").slice(-400) })));

async function handle(tool, input) {
  if (tool === "graph_modalities") return { success: true, output: Object.fromEntries(Object.entries(MODS).map(([k, v]) => [k, v.ext])) };
  if (AUTO[tool]) {
    const a = AUTO[tool]; const abs = path.resolve(String(input.path ?? ""));
    if (!fs.existsSync(abs) || !fs.statSync(abs).isFile()) throw new Error("`path` must be an existing file");
    if (!a.ext.includes(path.extname(abs).toLowerCase())) throw new Error(`${tool} accepts ${a.ext.join(" ")}`);
    let plate = null;
    if (a.second && input.plate) { plate = path.resolve(String(input.plate)); if (!fs.existsSync(plate) || !fs.statSync(plate).isFile()) throw new Error("`plate` must be an existing image file"); }
    const r = await run([path.join(HERE, "autotool.py"), a.run, abs, ...(plate ? [plate] : [])], 600000);
    const line = r.out.split("\n").reverse().find((l) => l.trim().startsWith("{"));
    if (!line) return { success: false, error: `${tool} produced no result: ${r.err}` };
    const out = JSON.parse(line); let rec = null;
    if (input.record !== false) rec = await recordStudy({ modality: a.modality, kind: tool, subject: path.basename(abs), summary: a.say(out), metrics: out });
    return { success: true, output: out, recorded_container_id: rec?.id ?? null };
  }
  if (tool === "judge_yes_no") {
    // YES/NO judgment through the host's strength-N vote chain (POST /judge/yes_no, internal token held by this tool server, never by a script). Sites: corpus_category_relevance, sound_class_assignment,
    // corpus_discovery_assist, baseline_outlier_review, lexeme_pronunciation, identity_equivalence, and (E1) diarization_review, channel_suspect, track_association, annotation_transfer, reaction_balance, isomer_review, and relationship_judgement (generic §3 kind 1). No confidence is produced or stored.
    const tok = internalTokenValue(); if (!tok) return { success: false, error: "no internal token available" };
    const host = process.env.OZONE_HOST ?? "http://127.0.0.1:50051";
    const res = await fetch(`${host}/judge/yes_no`, { method: "POST", headers: { "content-type": "application/json", "x-oz-internal": tok }, body: JSON.stringify({ site: input.site, question: input.question, context: input.context ?? "", n: input.n }), signal: AbortSignal.timeout(600000) });
    const j = await res.json().catch(() => ({}));
    return j.success ? { success: true, output: j } : { success: false, error: j.error ?? `host answered ${res.status}` };
  }
  if (tool === "judge_measure") {
    // JUDGE MEASUREMENT (2026-12-15, EDITED, not run): a judge is a model answering yes or no, so its accuracy is MEASURED, never assumed (master prompt 2b). Runs the known-answer cases of
    // tools/calibration/known_answers/judge_sites.json (answers derived from definitions, never from a paper, RDKit or another model) through the host's strength-N vote chain, from INSIDE
    // this tool server (which holds the internal token: no script does). {site?: one site, n?: vote strength, limit?: first N cases}. Report per site: cases, answered, "no judgment obtained"
    // (counted apart: never NO, never YES), agreement, the yes-rate on the YES class and on the NO class, EVERY miss with the context the judge saw, and whether the site may be trusted to REMOVE
    // anything (only a site that answers every known case correctly; otherwise it stays a nominator and its items stay marked unjudged). Never killed for time: a slow local model is waited for.
    const tok = internalTokenValue(); if (!tok) return { success: false, error: "no internal token available" };
    const host = process.env.OZONE_HOST ?? "http://127.0.0.1:50051";
    const file = path.join(HERE, "..", "calibration", "known_answers", "judge_sites.json");
    let cases = JSON.parse(fs.readFileSync(file, "utf8")).cases;
    if (input.site) cases = cases.filter((c) => c.site === input.site);
    if (Number.isFinite(Number(input.limit))) cases = cases.slice(0, Number(input.limit));
    const per = {}; const misses = []; const reasons = {};
    for (const c of cases) {
      const s = (per[c.site] ??= { cases: 0, answered: 0, no_judgment: 0, agree: 0, answered_YES: 0, answered_NO: 0, said_yes_on_YES: 0, said_yes_on_NO: 0 });
      s.cases++;
      let ans = null, why = null;
      try {
        const res = await fetch(`${host}/judge/yes_no`, { method: "POST", headers: { "content-type": "application/json", "x-oz-internal": tok }, body: JSON.stringify({ site: c.site, question: c.question, context: c.context, n: input.n }) });
        const j = await res.json().catch(() => ({}));
        if (j.success) ans = j.answer; else why = j.error ?? `host answered ${res.status}`;
      } catch (e) { why = String(e?.message ?? e); }
      if (ans !== "YES" && ans !== "NO") { s.no_judgment++; reasons[why ?? "no answer"] = (reasons[why ?? "no answer"] ?? 0) + 1; continue; }
      s.answered++; s[`answered_${c.expected}`]++; if (ans === "YES") s[`said_yes_on_${c.expected}`]++;
      if (ans === c.expected) s.agree++; else misses.push({ site: c.site, expected: c.expected, got: ans, context: c.context, why_expected: c.why });
    }
    const rows = Object.entries(per).map(([site, s]) => ({ site, cases: s.cases, answered: s.answered, no_judgment_obtained: s.no_judgment, agreement: `${s.agree}/${s.answered}`,
      yes_rate_on_YES_cases: `${s.said_yes_on_YES}/${s.answered_YES}`, yes_rate_on_NO_cases: `${s.said_yes_on_NO}/${s.answered_NO}`, misses: s.answered - s.agree,
      trusted_to_remove: s.answered > 0 && s.agree === s.answered && s.no_judgment === 0 }));
    return { success: true, output: { n: input.n ?? null, rows, misses, no_judgment_reasons: reasons, note: "a site that is not trusted_to_remove stays a nominator; re-measure after refining it; run once per model-chain order to measure the weakest model too" } };
  }
  if (tool === "capability_gap") {
    // E2 (EDITED 2026-11-26, uncompiled/untested): a review flag that shows a MISSING CAPABILITY (not a data question) becomes a durable capability gap the tool-creation closure consumes — POST /capability/gap with the internal token this tool server holds (never a script). {name, detail?}. Idempotent host-side (same kind+name is not duplicated).
    const name = String(input.name ?? "").trim(); if (!name) throw new Error("`name` is required");
    const tok = internalTokenValue(); if (!tok) return { success: false, error: "no internal token available" };
    const host = process.env.OZONE_HOST ?? "http://127.0.0.1:50051";
    const res = await fetch(`${host}/capability/gap`, { method: "POST", headers: { "content-type": "application/json", "x-oz-internal": tok }, body: JSON.stringify({ name, detail: input.detail ?? "" }) });
    const j = await res.json().catch(() => ({}));
    return j.success ? { success: true, output: j } : { success: false, error: j.error ?? `host answered ${res.status}` };
  }
  if (tool === "phone_profile_export") {
    // Y2 / X7 (EDITED 2026-11-25, uncompiled/untested): the GRAPH is the source of truth for fitted phone profiles; this writes the table file the Voice Box reads FROM the PhoneProfile graphs (modality `phone_profile`, written by the extractor of the same name) — a cache,
    // not a second copy of the truth. {graph_ids:[container ids of PhoneProfile graphs], out:"<path under ~/ozone-data or <data_dir>/voice/phone_tables>"}. Later ids override earlier ones phone by phone; nothing is invented (a Descriptor absent from the graph stays absent).
    const ids = Array.isArray(input.graph_ids) ? input.graph_ids.map(Number).filter(Number.isFinite) : [];
    if (!ids.length) throw new Error("`graph_ids` must be a non-empty array of PhoneProfile graph container ids");
    const out = path.resolve(String(input.out ?? "")); const okRoots = [path.join(os.homedir(), "ozone-data"), path.join(dataDir(), "voice")];
    if (!okRoots.some((r) => out.startsWith(r + path.sep))) throw new Error("`out` must be under ~/ozone-data or <data_dir>/voice");
    const table = { profile: `graph:${ids.join(",")}`, phones: {}, transitions: { in_ms: {}, out_ms: {}, onset: {}, offset: {} }, f0_model: {}, exported_from_graph: ids };
    for (const id of ids) {
      const gp = path.join(dataDir(), "graphs", `structured_${id}.json`); if (!fs.existsSync(gp)) throw new Error(`graph ${id} not found at ${gp}`);
      const g = JSON.parse(fs.readFileSync(gp, "utf8")); const N = new Map(g.nodes.map((n) => [n.node_id, n]));
      if (!g.nodes.some((n) => n.node_type === "PhoneProfile")) throw new Error(`graph ${id} is not a PhoneProfile graph`);
      for (const n of g.nodes) {
        if (n.node_type === "Phone") { const p = n.properties ?? {}; const e = {}; if (Array.isArray(p.formants_hz) && p.formants_hz.length === 3) e.f = p.formants_hz; for (const k of ["ms", "noise_hz", "burst_hz"]) if (typeof p[k] === "number") e[k] = p[k]; if (Object.keys(e).length) table.phones[n.name] = { ...(table.phones[n.name] ?? {}), ...e }; }
        else if (n.node_type === "Transition") { const p = n.properties ?? {}; if (p.kind === "default") table.transitions[n.name] = p.value; else if (table.transitions[p.kind] && p.key !== undefined) table.transitions[p.kind][p.key] = p.value; }
        else if (n.node_type === "F0Model") Object.assign(table.f0_model, Object.fromEntries(Object.entries(n.properties ?? {}).filter(([, v]) => typeof v === "number")));
      }
    }
    if (!Object.keys(table.f0_model).length) delete table.f0_model; if (!Object.values(table.transitions).some((v) => (typeof v === "object" ? Object.keys(v).length : v !== undefined))) delete table.transitions;
    fs.mkdirSync(path.dirname(out), { recursive: true }); fs.writeFileSync(out, JSON.stringify(table, null, 1));
    return { success: true, output: { out, phones: Object.keys(table.phones).length, has_transitions: Boolean(table.transitions), has_f0_model: Boolean(table.f0_model), from_graphs: ids } };
  }
  if (tool === "graph_query" || tool === "graph_index" || tool === "graph_hit") {
    // H1/H2/H18 (EDITED 2026-11-25, uncompiled/untested): the host's node-level graph query / index / usage-hit routes, reached with the internal token this tool server holds (never a script). graph_query {graph_ids, select, where, steps, group_by, aggregate, rows?, row_limit?}; graph_index {graph_ids}; graph_hit {container_id, keywords, context}.
    const tok = internalTokenValue(); if (!tok) return { success: false, error: "no internal token available" };
    const host = process.env.OZONE_HOST ?? "http://127.0.0.1:50051"; const route = { graph_query: "/graph/query", graph_index: "/graph/index", graph_hit: "/graph/hit" }[tool];
    const res = await fetch(`${host}${route}`, { method: "POST", headers: { "content-type": "application/json", "x-oz-internal": tok }, body: JSON.stringify(input) });
    const j = await res.json().catch(() => ({}));
    return j.success ? { success: true, output: j.result ?? j } : { success: false, error: j.error ?? `host answered ${res.status}` };
  }
  if (tool === "graph_tokens") {
    // K5 (EDITED 2026-11-25, uncompiled/untested): SAME-WORD RETRIEVAL across speakers — the per-token lookup the acoustic side lacks. {word, graph_ids | corpus, per_speaker?} → for every aligned occurrence of the word (Word —Contains→ Phone) the phone-position statistics over ALL matching tokens, nothing sampled:
    // per (phone, position): count, duration median/p10/p90 (exact quantiles) and a 1 ms duration histogram (mergeable). `per_speaker: true` also groups by the recording's speaker (Speaker —Contains→ Recording is reached by the `up` step). Graph ids come from the call or the corpus registry (~/ozone-data/voicebox/manifests/graph_containers.json).
    const word = String(input.word ?? "").trim(); if (!word) throw new Error("`word` is required");
    let ids = Array.isArray(input.graph_ids) ? input.graph_ids.map(Number) : null;
    if (!ids && input.corpus) { try { ids = JSON.parse(fs.readFileSync(path.join(os.homedir(), "ozone-data/voicebox/manifests/graph_containers.json"), "utf8"))[input.corpus]?.containers ?? null; } catch { ids = null; } }
    if (!ids?.length) throw new Error("give `graph_ids` or a `corpus` key present in graph_containers.json");
    const tok = internalTokenValue(); if (!tok) return { success: false, error: "no internal token available" };
    const host = process.env.OZONE_HOST ?? "http://127.0.0.1:50051";
    const forms = [...new Set([word, word.toLowerCase(), word.toUpperCase(), word[0].toUpperCase() + word.slice(1).toLowerCase()])];
    const q = { graph_ids: ids, select: "Word", where: [{ field: "name", op: "in", value: forms }], steps: [{ edge: "Contains", dir: "out", type: "Phone" }],
      // 2026-11-26: grouped by the phone's position INSIDE the word (`pos_in_word`; `index` is its position in the recording) and by its
      // Lexicon STRESS, so stressed and unstressed realisations are separate measurements (operator: stress is translated, not stripped)
      group_by: ["step0.name", "step0.pos_in_word", "step0.stress", ...(input.per_speaker ? ["step0.speaker"] : [])],
      aggregate: [{ op: "count" }, { op: "quantile", field: "step0.duration_ms", q: 0.1 }, { op: "quantile", field: "step0.duration_ms", q: 0.5 }, { op: "quantile", field: "step0.duration_ms", q: 0.9 }, { op: "hist", field: "step0.duration_ms", lo: 0, hi: 800, bins: 800 }] };
    const res = await fetch(`${host}/graph/query`, { method: "POST", headers: { "content-type": "application/json", "x-oz-internal": tok }, body: JSON.stringify(q) });
    const j = await res.json().catch(() => ({}));
    return j.success ? { success: true, output: { word, forms, graph_ids: ids, result: j.result ?? j, note: "every aligned token of the word in these graphs; `step0.speaker` only exists when the extractor wrote a speaker property on Phone nodes — otherwise group by recording through the lineage links" } } : { success: false, error: j.error ?? `host answered ${res.status}` };
  }
  if (tool === "graph_link") {
    // J8 (EDITED 2026-11-25, uncompiled/untested): CONTAINER-LEVEL LINEAGE. Span-out walks relationships BETWEEN containers; the recorder only linked a graph to its subject file and to graphs with an identical subject. {links:[{from, to, type, inverse?}]} writes `type` on `from` (→ `to`) and, when `inverse` is given, the inverse on `to`
    // (inbound reachability is not computed by span-out, so both directions are stored). Both containers must exist and be graph containers; a missing one is reported, never skipped silently. Types are the host's relation vocabulary (DerivedFrom, RelatedTo, PartOf, Contains, Mentions, ValidatedBy, Selects, ReferencedBy …).
    const links = Array.isArray(input.links) ? input.links : []; if (!links.length) throw new Error("`links` must be a non-empty array of {from,to,type,inverse?}");
    const done = [], failed = [];
    for (const l of links) {
      const from = Number(l.from), to = Number(l.to), type = String(l.type ?? "");
      if (!Number.isFinite(from) || !Number.isFinite(to) || !/^[A-Za-z][A-Za-z0-9]{1,40}$/.test(type)) { failed.push({ link: l, reason: "from/to must be container ids and type a relation name" }); continue; }
      const a = await getContainer(from), b = await getContainer(to);
      if (!a || !b) { failed.push({ link: l, reason: !a ? `container ${from} not found` : `container ${to} not found` }); continue; }
      const ok1 = await addEdges(from, [edge(to, type)]); const ok2 = l.inverse ? await addEdges(to, [edge(from, String(l.inverse))]) : true;
      (ok1 && ok2 ? done : failed).push(ok1 && ok2 ? { from, to, type, inverse: l.inverse ?? null } : { link: l, reason: "the host refused the relationship write" });
    }
    return { success: failed.length === 0, ...(failed.length ? { error: `${failed.length} of ${links.length} links failed: ${failed[0].reason}` } : {}), output: { linked: done.length, failed } };
  }
  if (tool === "graph_crosslink") return { success: true, output: await crosslink(input) };
  if (tool !== "graph_build") return { success: false, error: `unknown graph tool '${tool}' (${TOOLS.join(", ")})` };
  const abs = path.resolve(String(input.path ?? ""));
  if (!fs.existsSync(abs) || !fs.statSync(abs).isFile()) throw new Error("`path` must be an existing file");
  const ext = path.extname(abs).toLowerCase();
  let mod = input.modality;
  if (!mod) { const c = Object.entries(MODS).filter(([, v]) => v.ext.includes(ext) && v.auto !== false).map(([k]) => k); if (c.length !== 1) throw new Error(`modality is ambiguous for ${ext} (${c.join(", ")}) — pass \`modality\``); mod = c[0]; }
  if (!MODS[mod]) throw new Error(`unknown modality '${mod}' (${Object.keys(MODS).join(", ")})`);
  if (!MODS[mod].ext.includes(ext)) throw new Error(`${mod} accepts ${MODS[mod].ext.join(" ")}, not ${ext}`);
  // 2026-11-30 OPERATOR RULING (docs/GRAPH_PATH_DIVERGENCE_REVIEW_2026-11-30.md §8): ONE graph per file — the modality pipeline's Analyze →
  // CreateGraph run by the HOST (graph_on_link), layered by the walks' call sites. For a format the host owns, this tool does NOT build a second
  // graph: it returns the host's graph of the (linked) file. The tool's own extractor for that format runs only with `legacy: true` — a labelled
  // COMPARISON, returned inline and not recorded unless `record: true` is also given.
  if (hostOwned(mod, ext) && input.legacy !== true) return await hostGraph(abs, input.wait_s);
  const legacyRun = hostOwned(mod, ext) && input.legacy === true;
  if (mod === "speech_corpus" && input.shard !== false) {
    // NO CAP, NO REFUSAL (operator 2026-11-24 + doctrine "chunk, never refuse by size"): a corpus larger than the recorder's per-graph limit is recorded as SHARDS of whole speakers (each shard its own graph,
    // same Corpus name so the shards relate); every row is kept. A shard is closed when its estimated node count (recording + words + phones) would pass 30 000.
    memGuard(abs);
    const rows = fs.readFileSync(abs, "utf8").split("\n").filter((l) => l.trim()).map((l) => JSON.parse(l));
    const bySpk = new Map(); for (const r of rows) { const k = `${r.corpus ?? "unspecified"}|${r.speaker ?? "unknown"}`; (bySpk.get(k) ?? bySpk.set(k, []).get(k)).push(r); }
    const est = (rs) => rs.reduce((n, r) => n + 2 + String(r.text ?? "").split(/\s+/).filter(Boolean).length + (r.alignment?.length ?? 0), 0);
    const shards = []; let cur = [], curN = 0;
    for (const rs of bySpk.values()) { const n = est(rs); if (cur.length && curN + n > 30000) { shards.push(cur); cur = []; curN = 0; } cur.push(...rs); curN += n; }
    if (cur.length) shards.push(cur);
    const results = [];
    for (let i = 0; i < shards.length; i++) {
      const tmpd = fs.mkdtempSync(path.join(os.tmpdir(), "speech_corpus_")); const tmp = path.join(tmpd, `${path.basename(abs, ".jsonl")}.shard-${String(i).padStart(3, "0")}.jsonl`);
      fs.writeFileSync(tmp, shards[i].map((r) => JSON.stringify(r)).join("\n") + "\n");
      try { const o = await handle("graph_build", { ...input, path: tmp, shard: false }); results.push({ shard: i, ...(o.output ?? { error: o.error }), recordings: shards[i].length, subject_name: path.basename(abs) }); } finally { fs.rmSync(tmpd, { recursive: true, force: true }); }
    }
    const bad = results.filter((x) => !x.recorded_container_id);
    return { success: bad.length === 0, ...(bad.length ? { error: `${bad.length} of ${results.length} shards were not recorded: ${bad[0].record_note ?? bad[0].error}` } : {}), output: { modality: mod, shards: results.length, recordings: rows.length, speakers: bySpk.size, containers: results.map((x) => x.recorded_container_id), shard_results: results } };
  }
  memGuard(abs);   // guards the LOCAL extractor only (the host path streams)
  // a legacy comparison runs the ORIGINAL Python extractor (`<modality>_legacy`) when it exists; the 2026-11-26/27 "converged" wrappers
  // (text.py → StructureDocument, geo.py → structural_only, …) are superseded (GRAPH_PATH_DIVERGENCE_REVIEW §8; the register lists them)
  const runMod = legacyRun && MODS[`${mod}_legacy`] ? `${mod}_legacy` : mod;
  const r = await run([path.join(HERE, "graph_extract.py"), runMod, abs], 600000);
  const line = r.out.split("\n").reverse().find((l) => l.trim().startsWith("{"));
  if (!line) return { success: false, error: `extractor produced no result: ${r.err}` };
  const g = JSON.parse(line);
  const out = { modality: mod, nodes: g.nodes.length, edges: g.edges.length, summary: g.summary, node_types: Object.fromEntries(g.nodes.reduce((m, n) => m.set(n.node_type, (m.get(n.node_type) ?? 0) + 1), new Map())) };
  if (legacyRun) { out.legacy_comparison = true; out.note = "LEGACY comparison graph of the tool's own extractor — the file's graph is the host's (graph_build without legacy)"; }
  if (legacyRun ? input.record === true : input.record !== false) {
    const rec = await recordGraph({ modality: MODS[mod].graph, kind: mod, subject: path.basename(abs), nodes: g.nodes, edges: g.edges, summary: g.summary, analysis: g.analysis, entry_points: g.analysis?.entry_points, ...(Number.isFinite(Number(input.parent_id)) && input.parent_id !== undefined ? { parent_id: Number(input.parent_id) } : {}) });   // H22: record under the given parent (project/workspace scope) instead of the shared root
    out.recorded_container_id = rec.id; out.graph_file = rec.file ?? null; out.linked = rec.linked ?? null; if (!rec.id) out.record_note = rec.reason;
  }
  return { success: true, output: out };
}
// 2026-11-27 / 30: the fixed 512 MB refusal was replaced by a DATA-DERIVED guard (MemAvailable); it applies to the tool's LOCAL readers, which still
// load a file whole (the host path streams). A file that cannot fit in the memory available now is refused with streaming named as the fix.
function memGuard(abs) {
  const size = fs.statSync(abs).size;
  let avail = null; try { const m = fs.readFileSync("/proc/meminfo", "utf8").match(/MemAvailable:\s+(\d+) kB/); if (m) avail = Number(m[1]) * 1024; } catch {}
  if (avail !== null && size > avail) throw new Error(`file is ${size} bytes and only ${avail} bytes of memory are available: this extractor still loads files whole — it needs STREAMING (CAPLESS_HANDLING_REVIEW), not a smaller file`);
}
// Formats whose files the HOST analyses (modality_ext routes them to a modality pipeline). The graph-tool routes of the route table (.kicad_pcb,
// Newick, signal-layout .npz, .cif) and the tool's own data products (speech_corpus, eeg_trials, corpus_index, identity_hub, profile, run_record,
// radar study JSON, …) are not here: for them THIS tool's extractor is the one graph (on the native readers). 2026-11-30: moving them into host
// pipelines was NOT the design and was reverted (docs/GRAPH_PATH_DIVERGENCE_REVIEW_2026-11-30.md §13).
const HOST_OWNED = new Set(["text", "code", "lines", "hue", "audio", "video", "mesh", "dna", "protein", "chemistry", "kinematics", "geospatial", "math"]);
function hostOwned(mod, ext) {
  if (HOST_OWNED.has(mod)) return true;
  if (mod === "code_symbols") return ext === ".rs";
  if (mod === "protein_structure") return ext !== ".cif";
  return false;
}
async function hostGraph(abs, waitS) {
  const host = process.env.OZONE_HOST ?? "http://127.0.0.1:50051";
  const tok = internalTokenValue();
  const r = await fetch(`${host}/graph/file`, { method: "POST", headers: { "content-type": "application/json", ...(tok ? { "x-oz-internal": tok } : {}) },
    body: JSON.stringify({ path: abs, wait_s: Number.isFinite(Number(waitS)) ? Number(waitS) : 600 }) });
  const j = await r.json().catch(() => ({ success: false, error: `host /graph/file returned ${r.status} with no JSON` }));
  if (!j.success) return { success: false, error: j.error ?? `host /graph/file failed (${r.status})` };
  const row = j.result?.row ?? {};
  return { success: !j.result?.pending && !String(row.status ?? "").startsWith("failed"), output: { source: "host graph (graph_on_link: modality Analyze → CreateGraph)", ...j.result,
    graph_container_id: row.graph_container_id } };   // the ledger's key (no alternate-key chain)
}
const reply = (res, code, body) => { res.writeHead(code, { "Content-Type": "application/json" }); res.end(JSON.stringify(body)); };
const server = createServer((req, res) => {
  if (!guardOk(req, res)) return;
  if (req.method === "GET" && (req.url ?? "").startsWith("/status")) { handle("graph_modalities", {}).then((o) => reply(res, 200, o)); return; }
  if (req.method !== "POST" || !(req.url ?? "").startsWith("/call")) { reply(res, 404, { error: "POST /call or GET /status" }); return; }
  const chunks = []; let size = 0;
  req.on("data", (c) => { size += c.length; if (size > 1024 * 1024) { req.destroy(); return; } chunks.push(c); });
  req.on("end", async () => {
    let tool = "", input = {};
    try { const b = JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}"); tool = String(b?.tool ?? ""); input = b?.input ?? {}; } catch { reply(res, 400, { success: false, error: "invalid JSON body" }); return; }
    try { reply(res, 200, await handle(tool, input)); } catch (e) { reply(res, 200, { success: false, error: e instanceof Error ? e.message : String(e) }); }
  });
});
server.on("error", (e) => console.error(e.code === "EADDRINUSE" ? `[graph-mcp] :${PORT} in use` : e));
server.listen(PORT, "127.0.0.1", () => console.error(`[graph-mcp] /call on 127.0.0.1:${PORT} — ${TOOLS.join(", ")}`));
