// Register browser-mcp + browser-farm-mcp tools into the Ozone host registry
// (docs/NEW_MCP_GUIDE.md §1.4). Re-registration REPLACES and bumps server_version;
// the registry persists ({data_dir}/mcp_tool_registry.json), so re-run only when an endpoint changes.
//   node tools/register-browser-tools.mjs [browser|farm|android|security|document|ears|roblox|visual|ee|cad|affinity|graph|all]
//   node tools/register-browser-tools.mjs --prune agent_      (unregister stale rows by name prefix)
// (domorpher_agent family REMOVED 2026-10-31: fresh start; archived under ~/Projects/_archive)
// --prune <prefix> asks the host to drop every currently-registered tool whose name starts with
// <prefix> via POST /mcp/tools/unregister {name} (live host route; removes from the persisted
// registry too). Safe to combine: `--prune agent_ all`.
// Env: OZONE_HOST (http://127.0.0.1:50051), OZONE_BROWSER_PORT (3280), OZONE_FARM_PORT (3281),
//      OZONE_INTERNAL_TOKEN / OZONE_INTERNAL_TOKEN_FILE / OZONE_DATA_DIR (strict-session hosts)
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const HOST = process.env.OZONE_HOST ?? "http://127.0.0.1:50051";
const PLATFORM = `platform:${process.platform}/${process.arch}`;
const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
function internalToken() {
  if (process.env.OZONE_INTERNAL_TOKEN) return process.env.OZONE_INTERNAL_TOKEN;
  for (const c of [process.env.OZONE_INTERNAL_TOKEN_FILE, process.env.OZONE_DATA_DIR && path.join(process.env.OZONE_DATA_DIR, ".internal_token"),
    path.join(repo, "target", "release", "zsei_data", ".internal_token"), path.join(repo, "zsei_data", ".internal_token")].filter(Boolean)) {
    try { const v = fs.readFileSync(c, "utf8").trim(); if (v) return v; } catch { /* next */ }
  }
  return "";
}
const FAMILIES = {
  browser: { port: Number(process.env.OZONE_BROWSER_PORT ?? 3280), version: "0.1.0", tools: {
    browser_status: "browser MCP posture: locked?, allowlist, sessions",
    browser_open: "open an isolated headless browser session on an allowlisted URL",
    browser_navigate: "navigate a session to an allowlisted URL",
    browser_snapshot: "perceive the page: semantic outline + numbered interactive elements (untrusted data)",
    browser_click: "click an element by snapshot index / selector / x,y",
    browser_type: "type into an element (optional clear/submit)",
    browser_scroll: "scroll the page",
    browser_screenshot: "PNG screenshot -> file path for image-modality ingest",
    browser_eval: "evaluate JS in the page (disabled unless OZONE_BROWSER_ALLOW_EVAL=1)",
    browser_console: "recent console/exception lines (untrusted)",
    browser_close: "close a session",
    browser_download: "download an allowlisted document (pdf/office/text) to a file for document_extract",
  } },
  farm: { port: Number(process.env.OZONE_FARM_PORT ?? 3281), version: "0.1.0", tools: {
    farm_status: "Browser-Farm MCP posture + per-farm health",
    farm_profiles: "list farm profiles (secrets stripped)", farm_profile: "one farm profile",
    farm_profile_start: "start a farm profile", farm_profile_pause: "pause a farm profile", farm_profile_stop: "stop a farm profile",
    farm_navigate: "steer a farm profile to an allowlisted URL", farm_screenshot: "farm profile screenshot -> local file",
    farm_metrics: "profile memory/cpu/uptime", farm_state_get: "read farm shared state", farm_state_set: "write farm shared state (object)",
    farm_command: "issue a COMMAND to the Command Center profile via shared state", farm_result: "read the Command Center's RESULT record",
  } },
  android: { port: Number(process.env.OZONE_ANDROID_PORT ?? 3277), version: "0.3.0", tools: {
    android_otg_status: "OTG mode readiness: scrcpy present/--otg support, USB devices seen (probable phones), running state — no adb/USB debugging needed", android_otg_start: "start `scrcpy --otg` (this computer acts as USB keyboard+mouse for a phone with USB debugging OFF; fixed command, needs the desktop session)", android_otg_stop: "stop the managed scrcpy --otg", android_otg_log: "recent scrcpy --otg output",
    android_preflight: "adb/SDK/KVM/policy readiness (honest)", android_avd_list: "list emulator AVDs",
    android_emulator_start: "start a headless emulator AVD (OZONE_ANDROID_ALLOW_EMULATOR=1, needs usable KVM)", android_emulator_stop: "stop an emulator-NNNN (never a physical device)",
    android_shell: "run ONE allowlisted device command (locked unless OZONE_ANDROID_SHELL_ALLOW; confirm:true)",
    android_screenshot: "device screenshot -> PNG for image-modality ingest", android_input: "tap/swipe/text/keyevent",
    android_install: "install an APK from the apks dir", android_logcat: "last N logcat lines",
    android_ui_snapshot: "perceive the screen: numbered interactive elements via uiautomator (untrusted labels)", android_ui_tap_element: "tap an element by snapshot index or label text",
    android_term_open: "open a terminal-like session (tracked cwd)", android_term_exec: "run an allowlisted command in a session", android_term_close: "close a session",
    android_forward: "adb forward to a whitelisted device port (Termux sshd 8022)", android_termux_status: "is Termux installed on the device?",
  } },
  document: { port: Number(process.env.OZONE_DOCUMENT_PORT ?? 3282), version: "0.1.0", tools: {
    document_info: "document facts (format, size, PDF pages/metadata/encrypted) via pdfinfo",
    document_extract: "extract real text from pdf/docx/odt/pptx/xlsx/rtf/legacy-doc (poppler/unzip/LibreOffice; OCR only if tesseract present; honest error on no text)",
    document_images: "list embedded images in a PDF (pdfimages) for image-modality hand-off",
    document_formats: "which document backends are installed on this host (honest capability probe)",
  } },
  ears: { port: Number(process.env.OZONE_EARS_PORT ?? 3283), version: "0.1.0", tools: {
    ears_status: "this device's ears settings, detector availability and microphone presence (honest probe)",
    ears_detectors: "sound detectors this device can run: bootstrap YAMNet + any trained detectors",
    ears_identify: "identify sound classes (time-localised) in a LOCAL audio file — 'YOLO for sound'",
    speech_study: "speech study of a local audio file (the Voice Box evaluation ruler): F0 median/range/variability, formants F1-F3 by LPC, spectral tilt, pauses, syllable rate; cycle-level jitter/shimmer, HNR, bandwidths not computed",
    sound_baseline: "MEASURE a manifest of recordings with the native engine (any format; spec+codec recorded) and AGGREGATE a baseline (per individual/recording, per language/corpus); nonspeech:true for animals/instruments/environments; optionally record it as a study container; paths under ~/ozone-data",
    lexicon_phones: "resolve words to phones through the host Lexicon (language, words[]) — for aligner / error-analysis scripts; missing words are reported, never guessed",
    baseline_apply: "write an engine-measured baseline (sound_baseline output) as the voice profile baseline file the Voice Box samples its variation from (profile, baseline path, optional partition)",
    voice_render: "render text with the Voice Box through Ozone (host token, so the Lexicon is used) into files under ~/ozone-data; batch; FAILS if any render used a fallback — for evaluation harnesses",
    baseline_study: "RECORD a speech baseline (corpus_baseline.py aggregate JSON: per-speaker-first distributions per language/sex/corpus, continuity-corrected) as a study container with a summary; the graph form comes from graph-mcp modality `baseline`",
    lexicon_candidates: "heard-pronunciation candidates from cross-speaker word tables (JSONL); read-only summary by default; apply:true + confirmed:true posts them to /lexicon/learn as source heard (never auto-applied)",
    music_study: "music/mix study of a local audio file: key, tempo (with octave alternatives), dynamics, clipping, noise floor, spectral balance, stereo width (LUFS, chords, form not computed)",
    ears_listen: "record from this device's microphone and identify (refused unless the device setting is on AND consent is acknowledged)",
  } },
  roblox: { port: Number(process.env.OZONE_ROBLOX_PORT ?? 3284), version: "0.1.0", tools: {
    roblox_status: "what Roblox clients are installed on this device (Cordial player, Vinegar Studio, local forks), versions, running state",
    roblox_player_launch: "start the Roblox player (Cordial) — refused unless the device setting allow_launch is on",
    roblox_studio_launch: "start Roblox Studio via Vinegar — refused unless the device setting allow_launch is on",
    roblox_player_logs: "tail of the newest Roblox Player log (secrets redacted, read-only)",
    roblox_stop: "stop the running player or Studio app",
  } },
  visual: { port: Number(process.env.OZONE_VISUAL_PORT ?? 3220), version: "0.1.0", tools: {
    visual_describe: "capture the screen (or an ingested image) and analyse it through the image modality",
    visual_graph: "capture + analyse + create an image graph",
    visual_ingest: "analyse an already-captured image (base64) through the image modality",
    yolo_detect: "object detection (YOLO) on the screen, an ingested image or a camera frame",
    yolo_graph: "object detection + image graph",
    yolo_segment: "instance segmentation masks (polygons)",
    pose_detect: "human pose keypoints (COCO-17)",
    depth_estimate: "monocular relative depth",
    depth_graph: "detection + depth graph",
    scene_graph: "objects in 3x3 region cells + geometric relations",
    shape_detect: "lines and contour shapes (OpenCV)",
    art_study: "drawing/painting fundamentals measured from pixels: value structure (notan, 3 values), edge character, line directions, colour temperature in lights vs shadows, direction of light",
    camera_status: "this device's camera settings, available devices, whether capture is enabled and consented",
    camera_capture: "one frame from this device's camera as image_base64 — refused unless the device setting is on AND consent is acknowledged",
  } },
  ee: { port: Number(process.env.OZONE_EE_PORT ?? 3285), version: "0.1.0", tools: {
    ee_status: "KiCad (open source) availability and version",
    ee_erc: "KiCad electrical rules check on a copy of a .kicad_sch (read-only)",
    ee_drc: "KiCad design rules check on a copy of a .kicad_pcb (read-only)",
    ee_pcb_study: "PCB guide checks from a .kicad_pcb: layers, track widths, vias, right-angle vs 45 degree corners, ground plane, 100 nF decoupling distances",
  } },
  cad: { port: Number(process.env.OZONE_CAD_PORT ?? 3286), version: "0.1.0", tools: {
    cad_status: "FreeCAD (open source) availability",
    mesh_study: "3D modality StudyMesh on an .obj/.stl/.ply/.gltf/.glb: face-type shares, poles, edge uniformity, element quality, symmetry, proportions, watertightness",
    cad_graph: "CAD GRAPH from .FCStd (the document dependency graph: sketch -> feature -> body, constraints, geometry) or STEP / IGES / BREP (B-rep face adjacency), recorded so the host fans it out",
    cad_tessellate: "CAD -> MESH bridge: tessellate each final solid (or STEP/IGES/BREP shape) of a CAD file to OBJ at a stated deflection; optional mesh_study of each result (derived artefact; the B-rep stays the source)",
    cad_study: "CAD guide checks from a .FCStd/.step/.iges/.brep: sketch constraint state (fully constrained?), solid volume/area/faces by surface type/validity/bbox (read-only, slow startup)",
  } },
  affinity: { port: Number(process.env.OZONE_AFFINITY_PORT ?? 3287), version: "0.1.0", tools: {
    affinity_status: "the affinity runner's settings, the table's registered tools, processed-file count and what a folder scan would run",
    affinity_run: "start a background job running the tools assigned to a file's modality (from the affinity table) on one file, through the host's metered, reviewed /mcp/call; returns a job id",
    affinity_job: "state and per-tool results of an affinity_run job",
  } },
  craft: { port: Number(process.env.OZONE_CRAFT_PORT ?? 3288), version: "0.1.0", tools: {
    craft_modalities: "which modalities the craft-study tool can study and the file types each accepts",
    craft_study: "guide-derived study of a local file: video, geospatial (GeoJSON/GPX), dna (FASTA), proteomics (protein FASTA), chemistry (XYZ), kinematics (DH JSON/URDF), control (transfer function JSON), network (edge list), thermal (temperature CSV/NPY), depth (metre matrix), hyperspectral (NPZ cube), radar (FMCW NPZ), sonar (NPZ), imu (CSV/NPZ), eeg (CSV/NPZ), haptic (NPZ), electromagnetic (antenna pattern CSV), tolerance (stack-up JSON); recorded to the graph",
  } },
  re: { port: Number(process.env.OZONE_RE_PORT ?? 3260), version: "0.2.0", tools: {
    re_target_create: "declare a reverse-engineering TARGET with its PROFILE (kind, openness, owner, purpose, declared surfaces, allowed probes) and the jurisdiction/approval basis; no allowed probes => nothing is probe-able",
    re_target_list: "list declared RE targets",
    re_hypothesis_add: "record an unverified hypothesis about a target surface (no confidence field)",
    re_probe_record: "GATE + LOG one probe of a target: refused unless approval is recorded, the surface is declared and the probe is allowed; does not run the probe",
    re_finding_add: "record a yes/no FINDING citing its deciding probe containers; optional graduate_as hands a verified finding to the tool-creation path",
    re_profile_get: "a target's profile plus live counts of hypotheses, probes and findings",
  } },
  graph: { port: Number(process.env.OZONE_GRAPH_PORT ?? 3289), version: "0.1.0", tools: {
    capability_gap: "E2: record a MISSING CAPABILITY found by a review (e.g. undecided isomorphism = a canonicaliser is missing) as a durable capability gap the tool-creation closure consumes (POST /capability/gap; the internal token stays in graph-mcp)",
    graph_tokens: "same-word retrieval: every aligned token of a word across the graphs (per phone position: count, duration p10/p50/p90, 1 ms histogram; optional per speaker) — the per-token lookup for acoustics", graph_link: "container-level LINEAGE: write relationships between recorded graph containers (DerivedFrom, RelatedTo, PartOf, Mentions, ValidatedBy …) with their inverses so span-out can walk between graphs in both directions", graph_query: "node-level graph query over modality graph files: select by type/property, walk edges, group, aggregate (count/mean/hist/quantile) — the complete analytic reader (no caps)", graph_index: "build/refresh the in-memory index of graph files and report counts by node type", graph_hit: "record a usage hit for a graph entity (profile, context cell, table) so the system learns which matter",
    phone_profile_export: "write the Voice Box phone table file FROM PhoneProfile graph containers (graph = source of truth, file = cache); nothing invented", judge_yes_no: "YES/NO judgment by the host's strength-N vote chain for corpus and sound work (sites: corpus_category_relevance, sound_class_assignment, corpus_discovery_assist, baseline_outlier_review, lexeme_pronunciation, identity_equivalence, diarization_review, channel_suspect, track_association, annotation_transfer, reaction_balance, isomer_review, relationship_judgement); no confidence",
    graph_crosslink: "CROSS-MODALITY links between two recorded graphs (CAD / mesh / PCB ...): exact normalised-handle matches (component reference, part/object label) recorded as Link nodes + RelatedTo edges between the graph containers; no score, no fuzzy guessing",
    graph_modalities: "modalities the graph builder can turn from raw files into node + relationship graphs, and the file types each accepts",
    graph_build: "build a REAL graph (nodes + typed relationships, chunk traversal of the raw file) for mesh / pcb / dna / protein / chemistry / kinematics / network / geospatial / signal(EEG, IMU…) / grid / audio / video / text / code / math and record it so the host fans it out and keyword search reaches it",
    autotool_scenes: "NATIVE shot detection over every frame of a video (video pipeline MeasureFile; ffmpeg as the labelled decoder; clip-derived threshold)",
    autotool_mesh_check: "NATIVE 3D StudyMesh of an OBJ/STL/PLY/glTF: watertight, winding, Euler number, genus, volume, bodies, surface area, convex-hull volume ratio",
    autotool_geo: "NATIVE geospatial GeoStudy over every GeoJSON feature: validity with reason, WGS84 area (authalic sphere) and Vincenty perimeter/length, centroid",
    autotool_protein: "NATIVE proteomics pipeline over every record of a protein FASTA: mass, isoelectric point, GRAVY, aromaticity, composition-proxy fractions (instability index listed not_native_yet)",
    autotool_cinema: "cinematography measurements of a video: pacing / rhythm, per-shot composition and grading consistency, audio-visual sync with a chance baseline",
    autotool_vfx: "NATIVE image VisionStudy of a CG render (+ optional plate): alpha-matte edge width, grain vs plate, CIELAB colour match",
    autotool_chem: "NATIVE chemistry pipeline over every molecule of an SDF / SMILES file (no cap): formula, masses, SSSR rings, aromatic rings, Lipinski donors/acceptors, rotatable bonds, functional groups, graph-identity basis; parser rejects listed",
  } },
  threed: { port: Number(process.env.OZONE_THREED_PORT ?? 3250), version: "0.2.0", tools: {
    eeg_cap_costume_generate: "rat 3D asset (standalone workspace asset, NOT an EEG tool; historical tool name) via headless Blender -> glTF (known headless-hang limitation; hard timeout)",
    clock_generate: "3D analog clock via headless Blender -> GLB + STL + PNG render {time:'HH:MM', radius_m?, output_dir?}",
    cad_clock_generate: "solid-model (CAD / OpenCascade) clock -> STEP + STL {radius_mm?, output_dir?}; separate process from Blender, run them one at a time",
  } },
  security: { port: Number(process.env.OZONE_SECURITY_PORT ?? 3240), version: "0.2.0", tools: {
    exposure_report: "listeners split loopback/external, risky ports flagged",
    usb_ports: "read-only USB state from sysfs: every controller and port (connect_type, attached/not attached, over-current count, device) plus a hotplug-attached summary — answers 'is the cable detected at all?'",
    usb_events: "kernel USB/xHCI events for this or the previous boot: new-device, disconnect, xHC resume errors, port-disabled, enumeration failures, over-current, plus lsusb",
    crash_forensics: "why the last boot ended: OOM kills, memory-pressure notices, machine-check, thermal, kernel faults, clean-shutdown evidence, last lines — with a verdict",
    tool_servers: "which known tool servers are up/down and each registry row's auto_start opt-in (report only — the opt-in is the operator's)",
    memory_pressure: "RAM/swap, PSI memory pressure and the top resident processes",
    build_guard: "go/no-go before a heavy build: available memory vs the stated need and current pressure, with -j1 advice", security_status: "security-mcp self posture (privileged?, tools)",
    net_connections: "active TCP/UDP connections (ss -tunap), read-only",
    listening_ports: "listening sockets only (ss -tulnp), read-only",
    firewall_status: "nft/iptables firewall state, or an honest permission-denied report; never changes rules",
    process_top: "top processes by cpu|mem, live snapshot",
    container_runtimes: "which container/sandbox runtimes are installed (docker, podman, nerdctl, crictl, lxc, flatpak, snap, systemd-nspawn) + versions; read-only",
    container_list: "running containers / flatpak sandboxes per runtime and installed snaps; read-only",
    container_network_namespace: "is a process in this machine's network namespace or an isolated one (/proc/<pid>/ns/net); read-only",
    container_listening_ports: "listening sockets annotated with each process's network namespace (isolated-namespace sockets are invisible without root — said in the result); read-only",
    container_permissions: "a Flatpak app's manifest permissions + user overrides with risk flags (host/home filesystem, buses, device=all, Flatpak talk-name escape, network, ipc); read-only",
    download_check: "DOWNLOAD GATE: hash, magic-byte type vs extension, executable/active-content markers, archive listing (zip-slip, symlinks, bomb caps) WITHOUT extracting, optional local ClamAV; yes/no checks with evidence, never auto-run; url form quarantines (HTTP >=400 = not saved)",
    download_audit_dir: "run download_check over every file under a directory (chunked: offset/limit) — the retro-audit of ~/ozone-data/real and installs",
    "container-runtime-inspection": "provider identity row for the container inspection tools (alias of container_runtimes): the registry used to hold this name as a dead stdio stub",
    "security-mcp": "provider identity row for the security tool server (alias of security_status): the registry used to hold this name as a dead stdio stub",
  } },
};
const argv = process.argv.slice(2);
const pi = argv.indexOf("--prune");
const prunePrefix = pi >= 0 ? (argv[pi + 1] ?? "") : "";
if (pi >= 0) argv.splice(pi, 2);
const which = argv[0] ?? (pi >= 0 ? "none" : "all");
const OPT_IN = new Set([]); // no opt-in families (domorpher_agent removed 2026-10-31: fresh start)
const tok = internalToken();
const headers = { "Content-Type": "application/json", ...(tok ? { "x-oz-internal": tok } : {}) };
let ok = 0, bad = 0;
if (prunePrefix) {
  if (prunePrefix.length < 3) { console.error("--prune needs a prefix of at least 3 characters"); process.exit(2); }
  try {
    const lr = await fetch(`${HOST}/mcp/tools`, { headers });
    const lj = await lr.json();
    const names = (Array.isArray(lj) ? lj : lj.tools ?? []).map((t) => t.name).filter((n) => typeof n === "string" && n.startsWith(prunePrefix));
    for (const name of names) {
      const r = await fetch(`${HOST}/mcp/tools/unregister`, { method: "POST", headers, body: JSON.stringify({ name }) });
      const j = await r.json().catch(() => ({}));
      if (r.ok && j.success !== false) { ok++; console.error(`  - pruned ${name}`); } else { bad++; console.error(`  ✗ prune ${name}: HTTP ${r.status}`); }
    }
    console.error(`pruned ${names.length} tool(s) with prefix '${prunePrefix}'`);
  } catch (e) { bad++; console.error(`  ✗ prune: ${e.message}`); }
}
for (const [fam, f] of Object.entries(FAMILIES)) {
  if (which === "none") continue;
  if (which === "all" ? OPT_IN.has(fam) : which !== fam) continue;
  for (const [name, desc] of Object.entries(f.tools)) {
    try {
      const r = await fetch(`${HOST}/mcp/tools/register`, { method: "POST", headers, body: JSON.stringify({ name, transport: "http", endpoint: `http://127.0.0.1:${f.port}/call`, capabilities: [PLATFORM, "lang:node", "kind:mcp", desc], server_version: f.version }) });
      const j = await r.json().catch(() => ({}));
      if (r.ok && j.success !== false) { ok++; console.error(`  ✓ ${name}${j.replaced ? " (replaced)" : ""}`); } else { bad++; console.error(`  ✗ ${name}: HTTP ${r.status} ${j.error ?? ""}${r.status === 401 ? " — strict session host: needs x-oz-internal (build with the internal-token code + OZONE_DATA_DIR) or a session" : ""}`); }
    } catch (e) { bad++; console.error(`  ✗ ${name}: ${e.message}`); }
  }
}
console.error(`registered ${ok}, failed ${bad} @ ${HOST}`);
process.exit(bad ? 1 : 0);
