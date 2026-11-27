// Ozone-Studio Ears MCP — sound identification as a TOOL stacked on the audio/sound modality (operator 2026-11-17: "ears should be a tool/MCP, per device, with settings
// per tool, a mic button / background mode like the camera YOLO, and trainable on top").
//
// The pattern is visual-mcp's and document-mcp's: the audio modality reports what the bytes decide (spectrogram, pitch …) and says that SOUND IDENTIFICATION is this tool's
// surface; this tool runs a detector, the modality/host persists the result as graph entities (SoundEvent / SoundClass, src/ears.rs). Every call goes through the host's
// metered, jurisdiction-gated /mcp/call. The command lines below are FIXED — nothing caller-supplied is ever executed.
//
// Tools (input is {input:{…}}):
//   ears_status    {}                       → this device's settings, detector availability, microphone presence (honest probe)
//   ears_detectors {}                       → detectors this device can run: the bootstrap YAMNet and any TRAINED detectors in <data>/ears/models/<id>/manifest.json
//   ears_identify  {path, hop_s?, top_k?}   → time-localised sound classes in a LOCAL audio file (presence spans per class)
//   ears_listen    {seconds?}               → record from this device's microphone (fixed arecord command), identify, delete the audio unless settings keep it.
//                                             REFUSED unless settings.listen is "push" or "background" AND settings.consent_acknowledged is true (default: off).
//
// PER-DEVICE SETTINGS: <data_dir>/tool_settings/ears-mcp.json (the data dir is per device; the host's /mcp/tools/settings route edits it, the UI panel uses that route):
//   { listen: "off"|"push"|"background", consent_acknowledged: false, device: "default", max_seconds: 10, window_s: 30, listen_s: 5,
//     keep_audio: false, detector: "yamnet", record_to_graph: true }
// "push"       = a person presses the microphone button in the UI (the UI calls ears_listen);   "background" = this server listens on its own every window_s seconds while the
// setting stays on (like the image tool's camera mode) and reports detections to the host (/ears/record) so they become graph entities. Off by default. A human voice is
// personal/biometric data: nothing is recorded without the operator's explicit consent flag, audio is deleted after identification unless keep_audio, nothing leaves the host.
//
// Env: OZONE_EARS_PORT (default 3283), OZONE_EARS_PYTHON / OZONE_EARS_SCRIPT / OZONE_EARS_MODEL / OZONE_EARS_CLASSES (the detector runtime; defaults: ~/ozone-models/ears/…),
// OZONE_ZSEI_DATA_DIR (the per-device data dir), OZONE_HOST (default http://127.0.0.1:50051).

import { createServer } from "node:http";
import { execFile } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import crypto from "node:crypto";
import { recordStudy } from "../shared/study_record.mjs";
import { guardOk, internalTokenValue } from "../shared/guard.mjs";
import { assertFitsInMemory } from "../shared/mem_guard.mjs";

const PORT = Number(process.env.OZONE_EARS_PORT ?? 3283);
const HERE = path.dirname(fileURLToPath(import.meta.url));
const DATA = process.env.OZONE_ZSEI_DATA_DIR ?? path.join(HERE, "..", "..", "zsei_data");
const PY = process.env.OZONE_EARS_PYTHON ?? path.join(os.homedir(), "ozone-models", "ears", "ears-venv", "bin", "python");
const SCRIPT = process.env.OZONE_EARS_SCRIPT ?? path.join(HERE, "..", "ears", "yamnet_detect.py"); // ONE detector script (tools/ears/) — not copied
const HOST = process.env.OZONE_HOST ?? "http://127.0.0.1:50051";
const TOOLS = ["ears_status", "ears_detectors", "ears_identify", "ears_listen", "music_study", "speech_study", "baseline_study", "lexicon_candidates", "voice_render", "sound_baseline", "lexicon_phones", "baseline_apply"];
const SPEECH_SCRIPT = path.join(HERE, "speech_study.py");
const MUSIC_SCRIPT = path.join(HERE, "music_study.py");
const AUDIO_EXT = new Set(["wav", "mp3", "flac", "ogg", "m4a", "aac", "opus", "webm"]);
const MAX_BYTES = Number(process.env.OZONE_EARS_MAX_BYTES ?? 200 * 1024 * 1024);   // 2026-11-27: no longer enforced (memory guard)
const startedAt = Date.now();

const DEFAULTS = { listen: "off", consent_acknowledged: false, device: "default", max_seconds: 10, window_s: 30, listen_s: 5, keep_audio: false, detector: "yamnet", record_to_graph: true };

function settings() {
  try {
    const raw = JSON.parse(fs.readFileSync(path.join(DATA, "tool_settings", "ears-mcp.json"), "utf8"));
    return { ...DEFAULTS, ...raw };
  } catch { return { ...DEFAULTS }; }
}

function run(cmd, args, { timeout = 120000 } = {}) {
  return new Promise((resolve) => {
    execFile(cmd, args, { timeout, maxBuffer: Infinity /* 2026-11-27: no fixed output cap (a large output failed the call) */, encoding: "utf8" }, (err, stdout, stderr) => {
      if (err && err.code === "ENOENT") resolve({ ok: false, missing: true, error: `${cmd} not installed` });
      else if (err) resolve({ ok: false, error: String(stderr || err.message).trim().slice(0, 400), stdout });
      else resolve({ ok: true, stdout, stderr });
    });
  });
}

function checkAudioPath(p) {
  const abs = path.resolve(String(p ?? ""));
  if (!p || !fs.existsSync(abs) || !fs.statSync(abs).isFile()) throw new Error("`path` must be an existing local audio file");
  const ext = path.extname(abs).slice(1).toLowerCase();
  if (!AUDIO_EXT.has(ext)) throw new Error(`'.${ext}' is not an audio type this tool reads (${[...AUDIO_EXT].join(", ")})`);
  assertFitsInMemory(fs.statSync(abs).size, "ears-mcp");   // 2026-11-27: was a fixed 200 MB (OZONE_EARS_MAX_BYTES) refusal
  return abs;
}

async function micProbe() {
  const r = await run("arecord", ["-l"], { timeout: 8000 });
  if (r.missing) return { present: false, reason: "arecord (alsa-utils) is not installed" };
  const cards = String(r.stdout ?? "").split("\n").filter((l) => /^card \d+:/.test(l));
  return cards.length ? { present: true, devices: cards.map((c) => c.trim()) } : { present: false, reason: "no capture device listed by `arecord -l`" };
}

function trainedDetectors() {
  const dir = path.join(DATA, "ears", "models");
  try {
    return fs.readdirSync(dir).map((id) => {
      try { return { id, ...JSON.parse(fs.readFileSync(path.join(dir, id, "manifest.json"), "utf8")) }; } catch { return null; }
    }).filter(Boolean);
  } catch { return []; }
}

async function identify(file, { hop_s, top_k } = {}) {
  const args = [SCRIPT, file];
  if (hop_s) args.push("--hop", String(Number(hop_s)));
  if (top_k) args.push("--top", String(Number(top_k)));
  const r = await run(PY, args, { timeout: 300000 });
  if (r.missing) return { success: false, error: `the detector runtime is not installed (${PY})` };
  const line = String(r.stdout ?? "").split("\n").reverse().find((l) => l.trim().startsWith("{"));
  if (!line) return { success: false, error: `the detector printed no result: ${String(r.error ?? "").slice(0, 300)}` };
  let v; try { v = JSON.parse(line); } catch { return { success: false, error: "unreadable detector output" }; }
  if (!v.success) return { success: false, error: v.error ?? "the detector failed" };
  return { success: true, output: { detector: v.detector, windows: v.windows, events: v.events } };
}

async function postHost(route, body) {
  const tok = internalTokenValue();
  if (!tok) return { ok: false, error: "no internal token available" };
  try {
    const res = await fetch(`${HOST}${route}`, { method: "POST", headers: { "content-type": "application/json", "x-oz-internal": tok }, body: JSON.stringify(body), signal: AbortSignal.timeout(30000) });
    return { ok: res.ok, body: await res.json().catch(() => ({})) };
  } catch (e) { return { ok: false, error: String(e) }; }
}

async function listen(seconds, source) {
  const s = settings();
  if (!["push", "background"].includes(s.listen)) return { success: false, error: "listening is OFF for this device (tool setting `listen` = off) — enable push-to-talk or background in the tool's settings" };
  if (s.consent_acknowledged !== true) return { success: false, error: "listening needs the operator's explicit consent: set `consent_acknowledged` in this tool's settings (a voice is personal data)" };
  const mic = await micProbe();
  if (!mic.present) return { success: false, error: `no microphone available: ${mic.reason}` };
  const dev = String(s.device ?? "default");
  if (!/^[A-Za-z0-9:_,.\-]+$/.test(dev)) return { success: false, error: "settings.device has characters that are not allowed" };
  const secs = Math.max(1, Math.min(Number(seconds ?? s.listen_s ?? 5), Number(s.max_seconds ?? 10)));
  const dir = path.join(DATA, "ears", "listen");
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 });
  const file = path.join(dir, `${Date.now()}-${crypto.randomBytes(3).toString("hex")}.wav`);
  const rec = await run("arecord", ["-q", "-D", dev, "-f", "S16_LE", "-r", "16000", "-c", "1", "-d", String(secs), file], { timeout: (secs + 10) * 1000 });
  if (!rec.ok) return { success: false, error: `recording failed: ${rec.error}` };
  try { fs.chmodSync(file, 0o600); } catch { /* best effort */ }
  const id = await identify(file);
  if (s.record_to_graph !== false && id.success) {
    await postHost("/ears/record", { path: file, spans: (id.output.events ?? []).map((e) => ({ label: e.label, start_time: e.start_s, end_time: e.end_s, detector: id.output.detector })), source: `ears-mcp:${source}` });
  }
  if (!s.keep_audio) { try { fs.unlinkSync(file); } catch { /* ignore */ } }
  if (!id.success) return id;
  return { success: true, output: { seconds: secs, source, kept_audio: s.keep_audio ? file : null, detector: id.output.detector, events: id.output.events } };
}

// BACKGROUND MODE: while settings.listen === "background" (and consent is acknowledged) listen every window_s seconds. Settings are re-read every tick, so switching it
// off (or withdrawing consent) stops it within a few seconds. Never overlaps itself.
let bgBusy = false;
let lastBg = 0;
setInterval(async () => {
  const s = settings();
  if (bgBusy || s.listen !== "background" || s.consent_acknowledged !== true) return;
  if (Date.now() - lastBg < Math.max(5, Number(s.window_s ?? 30)) * 1000) return;
  bgBusy = true;
  lastBg = Date.now();
  try { await listen(s.listen_s, "background"); } catch { /* a failed cycle is retried next window */ } finally { bgBusy = false; }
}, 3000).unref();

async function handle(tool, input) {
  switch (tool) {
    case "ears_status": {
      const s = settings();
      return { success: true, output: { tool: "ears-mcp", started_at: new Date(startedAt).toISOString(), settings: s, detector_runtime: { python: PY, present: fs.existsSync(PY), script: SCRIPT, script_present: fs.existsSync(SCRIPT) }, microphone: await micProbe(), listening_now: s.listen === "background" && s.consent_acknowledged === true } };
    }
    case "ears_detectors":
      return { success: true, output: { bootstrap: [{ id: "yamnet", classes: 521, source: "Google YAMNet (Apache-2.0), run as a tool" }], trained: trainedDetectors() } };
    case "ears_identify":
      return identify(checkAudioPath(input.path), { hop_s: input.hop_s, top_k: input.top_k });
    case "ears_listen":
      return listen(input.seconds, "push");
    case "speech_study": {
      // PARITY REFERENCE (2026-11-26; was "the Voice Box evaluation ruler", docs/VOICE_BOX_ANATOMY_AND_UNIQUENESS_2026-11-19.md S5): F0, formants (LPC), spectral tilt, pauses, syllable rate; the SAME measurement for our engine, the Piper reference and real recordings
      const file = checkAudioPath(input.path);
      const r = await run(PY, [SPEECH_SCRIPT, file], { timeout: 180000 });
      const line = String(r.stdout ?? "").split("\n").reverse().find((l) => l.trim().startsWith("{"));
      if (!line) return { success: false, error: `speech_study produced no result: ${String(r.error ?? "").slice(0, 200)}` };
      const o = JSON.parse(line);
      // 2026-11-26: labelled on every result and every recorded study — this Python study is the PARITY REFERENCE for the native engine; its
      // formants are NOT validated (Y17 grid: F1 up to 184 % off). Measurement of record = the audio engine's Measure / Describe.
      o.measurement_status = "PARITY REFERENCE ONLY — not the measurement of record (native audio Measure/Describe is); formants NOT validated";
      let rec = null;
      if (input.record !== false) {
        const f = o.f0 ?? {}, fm = o.formants_hz ?? {};
        rec = await recordStudy({ modality: "audio", kind: "speech_study", subject: path.basename(file), metrics: o, summary: [
          `Speech study: ${o.seconds} s, level ${o.level_dbfs} dBFS; voiced ${Math.round((f.voiced_fraction ?? 0) * 100)}% of frames.`,
          `Pitch: median ${f.median_hz ?? "n/a"} Hz, p10-p90 range ${f.range_semitones_p10_p90 ?? "n/a"} semitones, frame-to-frame change ${f.frame_to_frame_relative_change_median ?? "n/a"}.`,
          `Formants (median): F1 ${fm.F1?.median ?? "n/a"} Hz, F2 ${fm.F2?.median ?? "n/a"} Hz, F3 ${fm.F3?.median ?? "n/a"} Hz; spectral tilt ${o.spectral_tilt_db_per_octave_median ?? "n/a"} dB/octave.`,
          `Pauses: ${o.pauses?.count ?? "n/a"} (${Math.round((o.pauses?.share_of_time ?? 0) * 100)}% of time); about ${o.syllable_rate_per_s_estimate ?? "n/a"} syllables/s.`,
        ] });
      }
      return { success: true, output: o, recorded_container_id: rec?.id ?? null };
    }
    case "baseline_study": {
      // RECORD a baseline (corpus_baseline.py aggregate output) as a study container + summary (written 2026-11-23, NOT yet run). The graph form is built by graph-mcp's `baseline` extractor.
      const file = path.resolve(String(input.path ?? ""));
      if (!fs.existsSync(file) || !file.endsWith(".json")) throw new Error("`path` must be an existing baseline .json from corpus_baseline.py aggregate");
      const b = JSON.parse(fs.readFileSync(file, "utf8"));
      const o = b.overall ?? {};
      const g = (k, f = 0) => (o[k] ? o[k].median.toFixed(f) : "n/a");
      let rec = null;
      if (input.record !== false) rec = await recordStudy({ modality: "audio", kind: "baseline_study", subject: path.basename(file), metrics: b, summary: [
        `Baseline from ${b.speakers} speakers (${b.windows} windows); method: ${b.method}.`,
        `Centre: F0 ${g("f0_median_hz")} Hz, pitch range ${g("f0_range_st", 1)} st, tilt ${g("tilt_db_oct", 1)} dB/oct, rate ${g("syll_per_s", 1)} syll/s.`,
        `Octave errors corrected ${b.octave_fixed_share_mean}, dropped ${b.octave_dropped_share_mean} (shares of voiced frames); not computed: ${(b.not_computed ?? []).join("; ")}.`,
      ] });
      return { success: true, output: { speakers: b.speakers, windows: b.windows, languages: Object.keys(b.by_language ?? {}), overall: o }, recorded_container_id: rec?.id ?? null };
    }
    case "lexicon_candidates": {
      // heard-pronunciation CANDIDATES from cross-speaker word tables (voicebox-presentation/word_table.py → JSONL rows {language, word, phones, notation, evidence}). Default = a read-only summary.
      // `apply:true` posts each row to the host's /lexicon/learn as source `heard` and requires `confirmed:true` (the strength-N confirmation happened); a heard pronunciation outranks a rule-derived one.
      const file = path.resolve(String(input.path ?? ""));
      if (!fs.existsSync(file) || !file.endsWith(".jsonl")) throw new Error("`path` must be an existing candidates .jsonl");
      const rows = fs.readFileSync(file, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l));
      const out = { rows: rows.length, languages: [...new Set(rows.map((r) => r.language))], sample: rows.slice(0, 5) };
      if (!input.apply) return { success: true, output: out };
      if (input.confirmed !== true) return { success: false, error: "apply needs confirmed:true — the candidates must have passed the strength-N confirmation first (never auto-apply)" };
      let ok = 0, failed = 0;
      for (const r of rows) { const res = await postHost("/lexicon/learn", { language: r.language, word: r.word, phones: r.phones, notation: r.notation ?? "arpabet", source: "heard" }); if (res.ok && res.body?.success !== false) ok++; else failed++; }
      return { success: failed === 0, output: { ...out, applied: ok, failed } };
    }
    case "sound_baseline": {
      // MEASURE a manifest of recordings with the NATIVE engine (audio pipeline 103 `Describe`: any format, spec-versioned, codec recorded) and AGGREGATE into a baseline; optionally RECORD it as a study container
      // (written 2026-11-24). manifest rows: {path, corpus, language?, speaker, sex?, license, source, (domain, class, profile …)}; all paths under ~/ozone-data; `nonspeech:true` = general descriptors (animals, instruments,
      // environments …), default = speech descriptors. Output files go next to `out_dir` (under ~/ozone-data/derived). Failures of a file are rows with `error`, never silently dropped.
      const root = path.join(os.homedir(), "ozone-data") + path.sep;
      const manifest = path.resolve(String(input.manifest ?? "")), outDir = path.resolve(String(input.out_dir ?? ""));
      if (!manifest.startsWith(root) || !outDir.startsWith(root)) throw new Error("`manifest` and `out_dir` must be under ~/ozone-data");
      if (!fs.existsSync(manifest)) throw new Error("manifest not found");
      const bin = process.env.OZONE_AUDIO_BIN ?? path.join(HERE, "..", "..", "target", "pipelines", "release", "audio");
      if (!fs.existsSync(bin)) return { success: false, error: `audio engine binary missing (${bin})` };
      fs.mkdirSync(outDir, { recursive: true });
      const rows = path.join(outDir, "rows.jsonl"), base = path.join(outDir, "baseline.json");
      try { fs.rmSync(rows); } catch { /* none yet */ }
      const CB = path.join(HERE, "corpus_baseline.py");
      const m = await run(PY, ["-I", CB, "measure", manifest, rows, "--engine", bin, ...(input.nonspeech ? ["--nonspeech"] : [])], { timeout: 3600000 });
      if (!m.ok) return { success: false, error: `engine measurement failed: ${String(m.error ?? "").slice(0, 300)}` };
      const a = await run(PY, ["-I", CB, "aggregate", rows, base], { timeout: 600000 });
      if (!a.ok) return { success: false, error: `aggregation failed: ${String(a.error ?? "").slice(0, 300)}` };
      const b = JSON.parse(fs.readFileSync(base, "utf8"));
      const nrows = fs.readFileSync(rows, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l));
      const errors = nrows.filter((r) => r.error).length;
      let rec = null;
      if (input.record !== false) rec = await recordStudy({ modality: "audio", kind: "baseline_study", subject: path.basename(outDir), metrics: b, summary: [`Engine-measured baseline (${nrows[0]?.spec ?? "spec n/a"}): ${b.speakers} individuals/recordings, ${b.windows} windows; ${errors} files failed.`, `Method: ${b.method}.`] });
      return { success: true, output: { individuals: b.speakers, windows: b.windows, errors, spec: nrows.find((r) => r.spec)?.spec ?? null, baseline: base, rows }, recorded_container_id: rec?.id ?? null };
    }
    case "lexicon_phones": {
      // V5/V6/V7 (EDITED 2026-11-24, uncompiled/untested): resolve words to phones THROUGH the host Lexicon (token held here, never by a script) — the aligner / error-analysis scripts need the phones of a
      // transcript. {language, words:[…]} → {phones:{word:"P H O N E S"}, missing:[words with no entry]}; nothing is guessed for a missing word.
      // EDITED 2026-11-25: EVERY word is resolved — the old `.slice(0, 2000)` silently dropped the rest; now resolved in 2000-word host calls and merged
      const words = Array.isArray(input.words) ? input.words.map(String) : [];
      if (!words.length) throw new Error("`words` must be a non-empty array");
      const merged = {};
      for (let k = 0; k < words.length; k += 2000) {
        const rr = await postHost("/lexicon/resolve", { language: input.language ?? "en", words: words.slice(k, k + 2000), context: "ears-mcp:lexicon_phones" });
        if (!rr.ok || rr.body?.success !== true) return { success: false, error: `${rr.body?.error ?? rr.error ?? "the Lexicon did not answer"} (words ${k}–${Math.min(k + 2000, words.length) - 1} of ${words.length})` };
        Object.assign(merged, rr.body.words ?? {});
      }
      const r = { ok: true, body: { success: true, words: merged } };
      const phones = {}, classes = {}, variants = {}, missing = [];
      // A1 (EDITED 2026-11-25): the Lexicon's ALTERNATE pronunciations (`variants`, primary excluded) are passed through — they were dropped here before
      for (const w of words) { const e = r.body.words?.[w] ?? r.body.words?.[w.toLowerCase()]; if (e?.phones) { phones[w] = e.phones; if (e.class) classes[w] = e.class; if (Array.isArray(e.variants) && e.variants.length) variants[w] = e.variants; } else missing.push(w); }   // X12: the Lexicon's own word class (function / content …) rides along — no static word list anywhere
      return { success: true, output: { language: input.language ?? "en", phones, classes, variants, missing } };
    }
    case "baseline_apply": {
      // V10 (EDITED 2026-11-24, uncompiled/untested): turn an ENGINE-measured baseline (sound_baseline output, aggregate JSON) into the profile baseline file the Voice Box reads for sampled variation
      // (`<data_dir>/voice/baselines/<profile>.json`: spec, n, overall.{syll_per_s,f0_range_st,pause_share,f0_median_hz,…} each {median,p10,p90,n}). The file is a COPY of the measured distributions —
      // nothing is invented; a descriptor the baseline lacks is simply absent (the engine then stays fixed for it).
      const src = path.resolve(String(input.baseline ?? "")); const root = path.join(os.homedir(), "ozone-data") + path.sep;
      if (!src.startsWith(root) || !fs.existsSync(src)) throw new Error("`baseline` must be an existing baseline.json under ~/ozone-data");
      const profile = String(input.profile ?? "").replace(/[^A-Za-z0-9_.-]/g, "");
      if (!profile) throw new Error("`profile` (voice profile name) is required");
      const b = JSON.parse(fs.readFileSync(src, "utf8"));
      const group = input.group ? (b.by_language?.[input.group] ?? b.by_corpus?.[input.group] ?? b.by_language_sex?.[input.group] ?? b.by_category?.[input.group]) : null;   // Z12: per-class partitions (language|sex, category) so a voice is built from ITS class, not a pooled distribution // optional partition (e.g. a language) instead of the overall distribution
      const overall = group ?? b.overall; if (!overall) throw new Error("the baseline has no `overall` distributions");
      const keep = ["syll_per_s", "f0_range_st", "pause_share", "f0_median_hz", "tilt_db_oct", "f1_hz", "f2_hz", "f3_hz"];
      const out = { profile, source: src, partition: input.group ?? "overall", spec: input.spec ?? null, individuals: b.speakers ?? null, windows: b.windows ?? null, method: b.method ?? null, applied_at: new Date().toISOString(), overall: Object.fromEntries(keep.filter((k) => overall[k]).map((k) => [k, overall[k]])) };
      const dir = path.join(process.env.OZONE_ZSEI_DATA_DIR ?? path.join(HERE, "..", "..", "zsei_data"), "voice", "baselines"); fs.mkdirSync(dir, { recursive: true });
      const file = path.join(dir, `${profile}.json`); fs.writeFileSync(file, JSON.stringify(out, null, 1));
      return { success: true, output: { written: file, descriptors: Object.keys(out.overall) } };
    }
    case "voice_render": {
      // Render text with the Voice Box THROUGH OZONE (written 2026-11-24): the voice binary is started with the host's internal token like the host does, so the Lexicon is used (a bare CLI call has
      // none and silently fell back to letter-to-sound — found 2026-11-24, it confounded the voice diagnosis). BATCH: items [{text, out}], `profile_params`, `voice` (default avb), `language`.
      // Output files must be under ~/ozone-data. FAILS LOUDLY if any item reports an error/fallback (Lexicon unavailable, neural-fallback) — an evaluation must never be fed a silently degraded render.
      const bin = process.env.OZONE_VOICE_BIN ?? path.join(HERE, "..", "..", "target", "pipelines", "release", "voice");
      if (!fs.existsSync(bin)) return { success: false, error: `voice binary missing (${bin})` };
      const root = path.join(os.homedir(), "ozone-data") + path.sep;
      const tok = internalTokenValue(); if (!tok) return { success: false, error: "no internal token available" };
      const items = Array.isArray(input.items) ? input.items : [];
      if (!items.length) throw new Error("`items` must be a non-empty array of {text, out}");
      const res = [];
      for (const it of items) {
        const out = path.resolve(String(it.out ?? "")); if (!out.startsWith(root)) throw new Error("`out` must be under ~/ozone-data");
        const action = { action: "Speak", text: String(it.text ?? ""), voice: input.voice ?? "avb", speed: 1.0, play_locally: false, profile_params: input.profile_params ?? undefined, language: input.language ?? undefined, return_segments: input.return_segments ? true : undefined };
        const r = await new Promise((resolve) => execFile(bin, ["--input", JSON.stringify(action)], { timeout: 300000, maxBuffer: Infinity /* 2026-11-27: no fixed output cap (a large output failed the call) */, encoding: "utf8", env: { ...process.env, OZONE_INTERNAL_TOKEN: tok, OZONE_HOST: HOST, ...(input.table && String(input.table).startsWith(root) ? { OZONE_AVB_TABLES: String(input.table) } : {}), ...(typeof input.avb_off === "string" && /^[a-z,]*$/.test(input.avb_off) ? { OZONE_AVB_OFF: input.avb_off } : {}) } }, (e, so) => resolve({ e, so })));
        let j = null; try { j = JSON.parse(String(r.so ?? "").trim().split("\n").pop()); } catch { /* unreadable */ }
        if (!j || !j.audio_base64) { res.push({ out, ok: false, error: "no audio returned" }); continue; }
        fs.mkdirSync(path.dirname(out), { recursive: true }); fs.writeFileSync(out, Buffer.from(j.audio_base64, "base64"));
        if (input.return_segments && j.profiles?.segments) fs.writeFileSync(out.replace(/\.wav$/, "") + ".segments.json", JSON.stringify(j.profiles.segments));
        // K4 (EDITED 2026-11-25, uncompiled/untested): the engine's render PROVENANCE (tables / trajectories source, profile source = graph container or files, trajectory-cell COVERAGE) is kept beside every render so a WER change can be attributed to graph coverage (ladder.py / stage_wer.py read it).
        if (j.profiles) { const { segments, ...meta } = j.profiles; fs.writeFileSync(out.replace(/\.wav$/, "") + ".meta.json", JSON.stringify(meta)); }
        res.push({ out, ok: !j.error, error: j.error ?? null, engine: j.engine ?? null });
      }
      const bad = res.filter((x) => !x.ok);
      return bad.length ? { success: false, error: `${bad.length} of ${res.length} renders used a fallback or failed: ${bad[0].error}`, output: { results: res } } : { success: true, output: { results: res } };
    }
    case "music_study": {
      // what music-theory / mixing guides teach a person to listen for, measured from the samples (tools/ears-mcp/music_study.py — sources and what is NOT computed are in its header)
      const file = checkAudioPath(input.path);
      const r = await run(PY, [MUSIC_SCRIPT, file], { timeout: 180000 });
      const line = String(r.stdout ?? "").split("\n").reverse().find((l) => l.trim().startsWith("{"));
      if (!line) return { success: false, error: `music_study produced no result: ${String(r.error ?? "").slice(0, 200)}` };
      const o = JSON.parse(line);
      let rec = null;
      if (input.record !== false) {
        const k = o.key ? `key ${o.key.key}` : "no clear key";
        const t = o.tempo ? `tempo about ${o.tempo.bpm} BPM` : "no clear tempo";
        const d = o.dynamics, sp = o.spectrum;
        rec = await recordStudy({ modality: "audio", kind: "music_study", subject: path.basename(file), metrics: o, summary: [
          `Music/mix study: ${k}; ${t}.`,
          `Dynamics: peak ${d.peak_dbfs} dBFS, RMS ${d.rms_db} dB, dynamic range ${d.dynamic_range_db} dB, noise floor ${d.noise_floor_db} dB, ${Math.round(d.clipped_share * 10000) / 100}% clipped samples.`,
          `Spectrum: ${Math.round(sp.low_share * 100)}% low, ${Math.round(sp.mid_share * 100)}% mid, ${Math.round(sp.high_share * 100)}% high; centroid ${sp.centroid_hz} Hz.`,
          ...(o.stereo ? [`Stereo: side-to-mid ${o.stereo.side_to_mid_db} dB, L/R correlation ${o.stereo.lr_correlation}.`] : ["Mono source."]),
        ] });
      }
      return { success: true, output: o, recorded_container_id: rec?.id ?? null };
    }
    default:
      return { success: false, error: `unknown ears tool '${tool}' (${TOOLS.join(", ")})` };
  }
}

function reply(res, code, body) { res.writeHead(code, { "Content-Type": "application/json" }); res.end(JSON.stringify(body)); }

const server = createServer((req, res) => {
  if (!guardOk(req, res)) return; // loopback guard (tools/shared/guard.mjs)
  if (req.method === "GET" && (req.url ?? "").startsWith("/status")) { handle("ears_status", {}).then((o) => reply(res, 200, o)); return; }
  if (req.method !== "POST" || !(req.url ?? "").startsWith("/call")) { reply(res, 404, { error: "POST /call or GET /status" }); return; }
  const chunks = []; let size = 0;
  req.on("data", (c) => { size += c.length; if (size > 4 * 1024 * 1024) { if (!res.headersSent) reply(res, 413, { success: false, error: "body too large" }); req.destroy(); return; } chunks.push(c); });
  req.on("end", async () => {
    let tool = "", input = {};
    try { const b = JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}"); tool = String(b?.tool ?? ""); input = b?.input ?? {}; } catch { reply(res, 400, { success: false, error: "invalid JSON body" }); return; }
    try { reply(res, 200, await handle(tool, input)); } catch (e) { reply(res, 200, { success: false, error: e instanceof Error ? e.message : String(e) }); }
  });
});

server.on("error", (err) => { if (err.code === "EADDRINUSE") { console.error(`[ears-mcp] :${PORT} in use — skipping`); return; } console.error("[ears-mcp] server error:", err); });
server.listen(PORT, "127.0.0.1", () => { console.error(`[ears-mcp] /call on 127.0.0.1:${PORT} — ${TOOLS.join(", ")} (listen: ${settings().listen})`); });
