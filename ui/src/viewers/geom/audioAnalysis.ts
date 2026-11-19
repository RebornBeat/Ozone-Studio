/**
 * Audio analysis for the viewer, from the RAW samples (decoded by the browser): waveform envelope, spectrogram (STFT), loudness curve, onsets and tempo.
 * PURE (no DOM). The tempo path mirrors tools/ears-mcp/music_study.py (spectral-flux onset envelope on a fine hop, autocorrelation, parabolic peak, double / half alternatives).
 * Chords, key and sections are NOT computed here (music_study.py computes them; the viewer shows what the graph recorded for the file).
 */
export function fft(re: Float64Array, im: Float64Array): void {
  const n = re.length;
  for (let i = 1, j = 0; i < n; i++) { let bit = n >> 1; for (; j & bit; bit >>= 1) j ^= bit; j ^= bit; if (i < j) { let t = re[i]; re[i] = re[j]; re[j] = t; t = im[i]; im[i] = im[j]; im[j] = t; } }
  for (let len = 2; len <= n; len <<= 1) {
    const ang = (-2 * Math.PI) / len, wr = Math.cos(ang), wi = Math.sin(ang);
    for (let i = 0; i < n; i += len) {
      let cr = 1, ci = 0;
      for (let j = 0; j < len / 2; j++) {
        const ur = re[i + j], ui = im[i + j], vr = re[i + j + len / 2] * cr - im[i + j + len / 2] * ci, vi = re[i + j + len / 2] * ci + im[i + j + len / 2] * cr;
        re[i + j] = ur + vr; im[i + j] = ui + vi; re[i + j + len / 2] = ur - vr; im[i + j + len / 2] = ui - vi;
        const nr = cr * wr - ci * wi; ci = cr * wi + ci * wr; cr = nr;
      }
    }
  }
}

/** per-column min / max of the samples (a waveform that never drops a peak) */
export function envelope(x: Float32Array, cols: number): { min: Float32Array; max: Float32Array } {
  const min = new Float32Array(cols), max = new Float32Array(cols);
  for (let c = 0; c < cols; c++) {
    const a = Math.floor((c * x.length) / cols), b = Math.max(a + 1, Math.floor(((c + 1) * x.length) / cols));
    let lo = Infinity, hi = -Infinity; for (let i = a; i < b && i < x.length; i++) { const v = x[i]; if (v < lo) lo = v; if (v > hi) hi = v; }
    min[c] = Number.isFinite(lo) ? lo : 0; max[c] = Number.isFinite(hi) ? hi : 0;
  }
  return { min, max };
}

/** magnitude spectrogram in dB (rows = frequency bins low→high, `cols` time columns), window 2048 Hann */
export function spectrogram(x: Float32Array, cols: number, n = 2048): { db: Float32Array; bins: number; cols: number } {
  const bins = n / 2;
  const db = new Float32Array(bins * cols);
  const win = new Float64Array(n); for (let i = 0; i < n; i++) win[i] = 0.5 - 0.5 * Math.cos((2 * Math.PI * i) / (n - 1));
  const re = new Float64Array(n), im = new Float64Array(n);
  for (let c = 0; c < cols; c++) {
    const centre = Math.floor(((c + 0.5) * x.length) / cols), start = centre - n / 2;
    for (let i = 0; i < n; i++) { const k = start + i; re[i] = (k >= 0 && k < x.length ? x[k] : 0) * win[i]; im[i] = 0; }
    fft(re, im);
    for (let b = 0; b < bins; b++) db[c * bins + b] = 20 * Math.log10(Math.hypot(re[b], im[b]) / n + 1e-9);
  }
  return { db, bins, cols };
}

/** short-time RMS in dBFS, one value per column */
export function loudness(x: Float32Array, cols: number): Float32Array {
  const out = new Float32Array(cols);
  for (let c = 0; c < cols; c++) { const a = Math.floor((c * x.length) / cols), b = Math.max(a + 1, Math.floor(((c + 1) * x.length) / cols)); let s = 0; for (let i = a; i < b && i < x.length; i++) s += x[i] * x[i]; out[c] = 10 * Math.log10(s / (b - a) + 1e-12); }
  return out;
}

export interface Tempo { bpm: number; alternatives: number[]; onsets: number[]; peakRatio: number; }
/** onsets (seconds) and tempo, mirroring music_study.py: mono at ~22 050 Hz, N = 2048 / hop 512 spectral flux, autocorrelation over 60–180 BPM, parabolic peak */
export function onsetsAndTempo(mono: Float32Array, sr: number): Tempo | null {
  const f = Math.max(1, Math.round(sr / 22050)), rate = sr / f;
  const m = new Float32Array(Math.floor(mono.length / f));
  for (let i = 0; i < m.length; i++) { let s = 0; for (let k = 0; k < f; k++) s += mono[i * f + k]; m[i] = s / f; }
  const N = 2048, H = 512, win = new Float64Array(N); for (let i = 0; i < N; i++) win[i] = 0.5 - 0.5 * Math.cos((2 * Math.PI * i) / (N - 1));
  const re = new Float64Array(N), im = new Float64Array(N);
  let prev: Float64Array | null = null; const flux: number[] = [];
  for (let s0 = 0; s0 + N <= m.length; s0 += H) {
    for (let i = 0; i < N; i++) { re[i] = m[s0 + i] * win[i]; im[i] = 0; }
    fft(re, im);
    const mag = new Float64Array(N / 2 + 1); for (let b = 0; b <= N / 2; b++) mag[b] = Math.hypot(re[b], im[b]);
    if (prev) { let d = 0; for (let b = 0; b <= N / 2; b++) d += Math.max(mag[b] - prev[b], 0); flux.push(d); }
    prev = mag;
  }
  if (flux.length < 80) return null;
  const mean = flux.reduce((a, b) => a + b, 0) / flux.length; const fl = flux.map((v) => v - mean);
  const fps = rate / H, lo = Math.floor((fps * 60) / 180), hi = Math.floor((fps * 60) / 60);
  let best = lo, bv = -Infinity, ac0 = 0; for (const v of fl) ac0 += v * v;
  const acAt = (lag: number) => { let s = 0; for (let i = 0; i + lag < fl.length; i++) s += fl[i] * fl[i + lag]; return s; };
  const ac: number[] = []; for (let lag = lo - 1; lag <= hi + 1; lag++) ac[lag] = acAt(lag);
  for (let lag = lo; lag <= hi; lag++) if (ac[lag] > bv) { bv = ac[lag]; best = lag; }
  const y0 = ac[best - 1], y1 = ac[best], y2 = ac[best + 1], den = y0 - 2 * y1 + y2, frac = den !== 0 ? 0.5 * (y0 - y2) / den : 0;
  const bpm = (60 * fps) / (best + frac);
  // onsets: local maxima of the flux above mean + 1 std
  const sd = Math.sqrt(fl.reduce((a, b) => a + b * b, 0) / fl.length); const onsets: number[] = [];
  for (let i = 1; i + 1 < flux.length; i++) if (fl[i] > sd && fl[i] >= fl[i - 1] && fl[i] > fl[i + 1]) onsets.push(((i + 1) * H) / rate);
  return { bpm, alternatives: [bpm * 2, bpm / 2].filter((b) => b >= 60 && b <= 200), onsets, peakRatio: ac0 ? bv / ac0 : 0 };
}
