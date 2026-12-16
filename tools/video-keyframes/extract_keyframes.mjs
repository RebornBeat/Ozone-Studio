// KEYFRAME EXTRACTOR (2026-12-16; EDITED, not run): the PRODUCER of keyframe provenance. Cuts still frames out of a video at STATED times with ffmpeg and writes, beside each frame, `<frame>.provenance.json`
//   { source_video: <file name>, source_hash: <sha256 of the video file>, timestamp_s: <the time asked, on the video's own clock>, fps: <from ffprobe> }
// so the image pipeline can carry those stated values into the image graph and tools/graph-mcp/crosslink.mjs can link the frame to its video moment on STATED evidence (a relative clock is evidence only
// within one stated source). Nothing is guessed: times are the ones the caller states (or `--every <s>` / `--count <n>` over the probed duration, both written down in the sidecar's `selection`).
// usage: node tools/video-keyframes/extract_keyframes.mjs <video> <out_dir> (--at 1.5,10,42 | --every 5 | --count 8)
// ffmpeg / ffprobe are run with execFile (no shell). It never deletes or overwrites a file: an existing frame is left and reported.
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
const run = promisify(execFile);

export async function probe(video) {
  const { stdout } = await run("ffprobe", ["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=r_frame_rate:format=duration", "-of", "json", video]);
  const j = JSON.parse(stdout); const [n, d] = String(j.streams?.[0]?.r_frame_rate ?? "0/1").split("/").map(Number);
  return { fps: d ? n / d : null, duration_s: Number(j.format?.duration) || null };
}
const sha256 = (f) => new Promise((res, rej) => { const h = crypto.createHash("sha256"); fs.createReadStream(f).on("data", (c) => h.update(c)).on("end", () => res(h.digest("hex"))).on("error", rej); });

export async function extract(video, outDir, selection) {
  const info = await probe(video); const hash = await sha256(video);
  let times;
  if (selection.at) times = selection.at;
  else if (selection.every && info.duration_s) { times = []; for (let t = 0; t < info.duration_s; t += selection.every) times.push(t); }
  else if (selection.count && info.duration_s) { times = Array.from({ length: selection.count }, (_, i) => (info.duration_s * (i + 0.5)) / selection.count); }
  else throw new Error("state the times: --at t1,t2 | --every s | --count n (the duration must be probeable for the last two)");
  fs.mkdirSync(outDir, { recursive: true });
  const base = path.basename(video).replace(/\.[^.]+$/, "");
  const out = [];
  for (const t of times) {
    if (!(t >= 0) || (info.duration_s && t > info.duration_s)) { out.push({ t, skipped: "outside the video's duration" }); continue; }
    const frame = path.join(outDir, `${base}_t${t.toFixed(3)}.png`);
    if (fs.existsSync(frame)) { out.push({ t, frame, skipped: "exists: left as it is" }); continue; }
    await run("ffmpeg", ["-v", "error", "-ss", String(t), "-i", video, "-frames:v", "1", frame]);
    fs.writeFileSync(`${frame}.provenance.json`, JSON.stringify({ source_video: path.basename(video), source_hash: hash, timestamp_s: t, fps: info.fps, selection: Object.keys(selection)[0], extractor: "tools/video-keyframes/extract_keyframes.mjs" }, null, 1), { flag: "wx" });
    out.push({ t, frame });
  }
  return { video, fps: info.fps, duration_s: info.duration_s, source_hash: hash, frames: out };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const [video, outDir, flag, val] = process.argv.slice(2);
  if (!video || !outDir || !flag || val == null) { console.error("usage: extract_keyframes.mjs <video> <out_dir> (--at 1.5,10 | --every 5 | --count 8)"); process.exit(2); }
  const sel = flag === "--at" ? { at: val.split(",").map(Number) } : flag === "--every" ? { every: Number(val) } : { count: Number(val) };
  extract(video, outDir, sel).then((r) => console.log(JSON.stringify(r, null, 1))).catch((e) => { console.error(String(e.message ?? e)); process.exit(1); });
}
