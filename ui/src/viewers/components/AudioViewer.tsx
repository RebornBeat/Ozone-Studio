/**
 * AudioViewer — NATIVE audio viewer for the RAW samples (decoded in the browser): waveform (min/max envelope — no peak is dropped), spectrogram (STFT, dB), loudness curve,
 * detected onsets and the tempo grid, click-to-seek playback, and the studies the graph recorded for the file (key / tempo / dynamics from music_study). Chords, key and sections
 * are computed by tools/ears-mcp/music_study.py and shown here only through the graph's recorded summary (the recorder truncates its metrics line, so the viewer shows the readable
 * sentences); this viewer does not recompute them. Selection bus: kind "time", ids = [milliseconds].
 */
import React, { useEffect, useMemo, useRef, useState } from "react";
import { envelope, spectrogram, loudness, onsetsAndTempo, type Tempo } from "../geom/audioAnalysis";
import type { StudyView } from "../geom/studyParse";
import { findStudiesFor } from "../data/studyLookup";
import { setViewerSelection, useViewerSelection } from "../selectionBus";

const COLS = 1200;
const cmap = (t: number): [number, number, number] => { // dark blue → purple → orange → pale yellow
  const x = Math.max(0, Math.min(1, t));
  const stops: [number, number, number][] = [[8, 10, 40], [70, 20, 120], [200, 60, 90], [250, 170, 60], [255, 250, 200]];
  const p = x * (stops.length - 1), i = Math.min(stops.length - 2, Math.floor(p)), f = p - i;
  return [0, 1, 2].map((k) => Math.round(stops[i][k] + (stops[i + 1][k] - stops[i][k]) * f)) as [number, number, number];
};

export const AudioViewer: React.FC<{ file: File }> = ({ file }) => {
  const [info, setInfo] = useState<{ seconds: number; sr: number; channels: number } | null>(null);
  const [tempo, setTempo] = useState<Tempo | null | undefined>(undefined);
  const [err, setErr] = useState<string | null>(null);
  const [studies, setStudies] = useState<StudyView[]>([]);
  const [url, setUrl] = useState<string | null>(null);
  const [t, setT] = useState(0);
  const [show, setShow] = useState({ waveform: true, spectrogram: true, loudness: true, onsets: true, grid: true });
  const wave = useRef<HTMLCanvasElement>(null), spec = useRef<HTMLCanvasElement>(null), loud = useRef<HTMLCanvasElement>(null), audio = useRef<HTMLAudioElement>(null);
  const bus = useViewerSelection();
  const ext = bus && bus.source !== "audio-viewer" && bus.kind === "time" ? bus.ids[0] / 1000 : null;
  useEffect(() => { if (ext != null && audio.current) { audio.current.currentTime = ext; setT(ext); } }, [ext]);

  useEffect(() => {
    let dead = false; let u: string | null = null;
    (async () => {
      try {
        u = URL.createObjectURL(file); setUrl(u);
        const ctx = new OfflineAudioContext(1, 1, 44100);
        const buf = await ctx.decodeAudioData(await file.arrayBuffer());
        const n = buf.length, mono = new Float32Array(n);
        for (let c = 0; c < buf.numberOfChannels; c++) { const d = buf.getChannelData(c); for (let i = 0; i < n; i++) mono[i] += d[i] / buf.numberOfChannels; }
        if (dead) return;
        setInfo({ seconds: buf.duration, sr: buf.sampleRate, channels: buf.numberOfChannels });
        const t0 = performance.now();
        const env = envelope(mono, COLS), sp = spectrogram(mono, COLS), ld = loudness(mono, COLS);
        const tmp = onsetsAndTempo(mono, buf.sampleRate);
        const ms = performance.now() - t0;
        if (dead) return;
        setTempo(tmp);
        const w = wave.current; if (w) { w.width = COLS; w.height = 120; const g = w.getContext("2d")!; g.fillStyle = "#10151c"; g.fillRect(0, 0, COLS, 120); g.strokeStyle = "#4fc3f7"; g.beginPath(); for (let c = 0; c < COLS; c++) { g.moveTo(c + 0.5, 60 - env.max[c] * 58); g.lineTo(c + 0.5, 60 - env.min[c] * 58); } g.stroke(); }
        const s = spec.current; if (s) {
          const H = 220; s.width = COLS; s.height = H; const g = s.getContext("2d")!; const img = g.createImageData(COLS, H);
          let mx = -200; for (let i = 0; i < sp.db.length; i++) if (sp.db[i] > mx) mx = sp.db[i];
          const bins = sp.bins, maxBin = Math.floor(bins * (11025 / (buf.sampleRate / 2))); // show up to 11 kHz
          for (let y = 0; y < H; y++) { const b = Math.min(bins - 1, Math.floor(((H - 1 - y) / H) * Math.min(bins, maxBin))); for (let c = 0; c < COLS; c++) { const v = (sp.db[c * bins + b] - (mx - 90)) / 90; const [r, gg, bb] = cmap(v); const o = (y * COLS + c) * 4; img.data[o] = r; img.data[o + 1] = gg; img.data[o + 2] = bb; img.data[o + 3] = 255; } }
          g.putImageData(img, 0, 0);
        }
        const l = loud.current; if (l) { l.width = COLS; l.height = 60; const g = l.getContext("2d")!; g.fillStyle = "#10151c"; g.fillRect(0, 0, COLS, 60); g.strokeStyle = "#ffb74d"; g.beginPath(); for (let c = 0; c < COLS; c++) { const y = 58 - Math.max(0, Math.min(1, (ld[c] + 60) / 60)) * 56; if (c) g.lineTo(c + 0.5, y); else g.moveTo(0, y); } g.stroke(); }
        (window as any).__audioStudy = { ms, seconds: buf.duration, sr: buf.sampleRate, channels: buf.numberOfChannels, bpm: tmp?.bpm ?? null, alternatives: tmp?.alternatives ?? [], onsets: tmp?.onsets.length ?? 0 };
        (window as any).__viewerReady = { viewer: "audio", seconds: buf.duration, bpm: tmp?.bpm ?? null };
      } catch (e) { if (!dead) setErr(e instanceof Error ? e.message : String(e)); }
    })();
    findStudiesFor(file.name).then((x) => { if (!dead) setStudies(x); });
    return () => { dead = true; if (u) URL.revokeObjectURL(u); };
  }, [file]);

  const seek = (e: React.MouseEvent<HTMLDivElement>) => {
    if (!info) return; const r = e.currentTarget.getBoundingClientRect(); const sec = ((e.clientX - r.left) / r.width) * info.seconds;
    if (audio.current) audio.current.currentTime = sec; setT(sec); setViewerSelection({ source: "audio-viewer", kind: "time", ids: [Math.round(sec * 1000)], label: `${sec.toFixed(2)} s` });
  };
  const grid = useMemo(() => { if (!tempo || !info || !tempo.onsets.length) return []; const beat = 60 / tempo.bpm; const out: number[] = []; for (let x = tempo.onsets[0]; x < info.seconds; x += beat) out.push(x); return out; }, [tempo, info]);
  if (err) return <div style={{ color: "#ff8a8a", fontSize: 12 }}>Could not decode {file.name}: {err}</div>;
  const pct = (sec: number) => (info ? `${(sec / info.seconds) * 100}%` : "0%");
  const strip = (ref: React.RefObject<HTMLCanvasElement>, visible: boolean, h: number) => (
    <div style={{ display: visible ? "block" : "none", position: "relative", height: h }}>
      <canvas ref={ref} style={{ width: "100%", height: h, display: "block" }} />
    </div>
  );
  return (
    <div>
      <div onClick={seek} style={{ position: "relative", border: "1px solid var(--color-border-faint)", borderRadius: 8, overflow: "hidden", cursor: "pointer", background: "#10151c" }} data-testid="audio-panel">
        {strip(wave, show.waveform, 120)}
        {strip(spec, show.spectrogram, 220)}
        {strip(loud, show.loudness, 60)}
        {info && show.grid && grid.map((x, i) => <div key={i} style={{ position: "absolute", top: 0, bottom: 0, left: pct(x), width: 1, background: "rgba(255,255,255,.14)", pointerEvents: "none" }} />)}
        {info && show.onsets && tempo?.onsets.map((x, i) => <div key={"o" + i} style={{ position: "absolute", top: 0, height: 8, left: pct(x), width: 1, background: "#69f0ae", pointerEvents: "none" }} />)}
        {info && <div style={{ position: "absolute", top: 0, bottom: 0, left: pct(t), width: 2, background: "#fff176", pointerEvents: "none" }} />}
      </div>
      {url && <audio ref={audio} src={url} controls onTimeUpdate={(e) => setT((e.target as HTMLAudioElement).currentTime)} style={{ width: "100%", marginTop: 6 }} />}
      <div style={{ display: "flex", gap: 10, flexWrap: "wrap", fontSize: 11.5, margin: "6px 0" }}>
        {(Object.keys(show) as (keyof typeof show)[]).map((k) => <label key={k}><input type="checkbox" checked={show[k]} onChange={() => setShow({ ...show, [k]: !show[k] })} /> {k}</label>)}
      </div>
      <div style={{ fontSize: 12, color: "var(--color-text-muted)", lineHeight: 1.5 }}>
        {info ? `${info.seconds.toFixed(1)} s · ${info.sr} Hz · ${info.channels} ch` : "Decoding…"}
        {tempo === null ? " · no clear tempo (too short)" : tempo ? ` · tempo about ${tempo.bpm.toFixed(1)} BPM (alternatives ${tempo.alternatives.map((b) => b.toFixed(1)).join(" / ") || "none"}) · ${tempo.onsets.length} onsets` : ""}
      </div>
      <div style={{ fontWeight: 700, margin: "8px 0 2px", fontSize: 12 }}>In the graph</div>
      {studies.length === 0 ? <div style={{ color: "var(--color-text-muted)", fontSize: 11.5 }}>No recorded study for this file name (run <code>music_study</code> on it).</div> :
        studies.map((s) => <div key={s.id} style={{ fontSize: 11.5, marginBottom: 4 }}><div>container {s.id} · {s.kind}</div>{s.summary.map((l, i) => <div key={i} style={{ color: "var(--color-text-muted)" }}>{l}</div>)}</div>)}
    </div>
  );
};
export default AudioViewer;
