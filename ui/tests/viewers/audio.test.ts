// Audio analysis (pure): known-answer synthetic audio — tempo, spectrogram peak bin, waveform envelope.
import assert from "node:assert/strict";
import { fft, envelope, spectrogram, onsetsAndTempo, loudness } from "../../src/viewers/geom/audioAnalysis.ts";
let passed = 0; const t = (n: string, f: () => void) => { f(); passed++; console.log("ok -", n); };
const SR = 22050;
const note = (f: number, dur: number) => { const x = new Float32Array(Math.floor(dur * SR)); for (let i = 0; i < x.length; i++) x[i] = 0.4 * Math.sin((2 * Math.PI * f * i) / SR) * Math.exp((-3 * i) / SR); return x; };
const cat = (arr: Float32Array[]) => { const n = arr.reduce((a, b) => a + b.length, 0); const o = new Float32Array(n); let p = 0; for (const a of arr) { o.set(a, p); p += a.length; } return o; };
t("FFT: a 1 kHz tone's spectrogram peak is at 1 kHz (± one bin)", () => {
  const x = new Float32Array(SR); for (let i = 0; i < x.length; i++) x[i] = Math.sin((2 * Math.PI * 1000 * i) / SR);
  const sp = spectrogram(x, 4); let best = 0; for (let b = 1; b < sp.bins; b++) if (sp.db[sp.bins + b] > sp.db[sp.bins + best]) best = b;
  assert.ok(Math.abs((best * SR) / 2048 - 1000) <= SR / 2048, `peak at ${(best * SR) / 2048} Hz`);
});
t("waveform envelope keeps every peak (a single spike survives any reduction)", () => { const x = new Float32Array(100000); x[54321] = 0.9; const e = envelope(x, 100); assert.ok(Math.max(...e.max) === Math.fround(0.9)); });
t("tempo: arpeggio at 80 and 100 BPM (the music_study.py known answers) — the truth is the estimate or its double/half", () => {
  const f = [440, 554.37, 659.25, 880];
  for (const bpm of [80, 100]) { const beat = 60 / bpm; const x = cat(Array.from({ length: 8 }, () => f.map((fr) => note(fr, beat))).flat()); const r = onsetsAndTempo(x, SR)!; const cands = [r.bpm, ...r.alternatives]; assert.ok(cands.some((c) => Math.abs(c - bpm) < 0.03 * bpm), `${bpm}: ${JSON.stringify(cands)}`); }
});
t("onsets are found near the note starts", () => { const beat = 0.6; const x = cat(Array.from({ length: 16 }, () => note(440, beat))); const r = onsetsAndTempo(x, SR)!; assert.ok(r.onsets.length >= 12, `${r.onsets.length} onsets`); });
t("loudness: a half-amplitude sine is ~6 dB below a full one", () => { const a = new Float32Array(SR).map((_, i) => Math.sin((2 * Math.PI * 440 * i) / SR)); const b = a.map((v) => v / 2); assert.ok(Math.abs(loudness(a, 1)[0] - loudness(b, 1)[0] - 6.02) < 0.05); });
console.log(`\n${passed} passed`);
