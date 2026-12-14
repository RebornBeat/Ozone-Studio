//! Shared acoustic ENGINE core (written 2026-11-24, revamped from the WAV-only first cut) — the native, on-engine version of everything the Python study tools measure
//! (tools/ears-mcp/corpus_baseline.py, speech_study.py), so the sound/audio modality engines produce the same records the baseline/taxonomy uses
//! (docs/SOUND_MODALITY_AUDIT_AND_NATIVE_PLAN_2026-11-24.md). Every value is MEASURED from samples or ABSENT (None) — never defaulted. `ACOUSTICS_SPEC` is recorded with every row so a baseline
//! built by an older definition is recognisable (reproducibility).
//!   decode(): WAV, FLAC, MP3, Ogg/Vorbis, AAC/M4A (MP4), ALAC, AIFF, CAF, MKV/WebM-audio, ADPCM — by CONTENT (symphonia, pure Rust), any channel count mixed to mono, any sample rate (ultrasonic/hydrophone
//!   rates kept); formats it cannot read (Opus, WMA …) are an ERROR naming the ffmpeg tool call — nothing is guessed. `decode_errors` counts packets skipped as corrupt (reported, not hidden).
//!   describe(): general descriptors (level, centroid, flatness, tilt, onset rate, harmonic ratio, F0 where periodic).
//!   speech_study(): speech descriptors at 16 kHz — F0 track + octave-continuity correction, F1–F3 by LPC, tilt of voiced frames, pauses, syllable rate (parity with speech_study.py / corpus_baseline.py).

pub const ACOUSTICS_SPEC: &str = "acoustics-4 (2026-11-25: speech_study formants at 10 kHz, validated on synthetic ground truth)";

/// Mono f32 samples + sample rate (+ what was decoded).
pub struct Mono {
    pub x: Vec<f32>,
    pub sr: u32,
    pub channels: u16,
    pub codec: String,
    pub decode_errors: u32,
}

/// A WAV whose `data` chunk declares more bytes than the file holds (an interrupted copy): (declared seconds, seconds present). Decoders read
/// what is there without complaint, so callers must say it. `None` = not a WAV, or complete.
pub fn wav_truncation(b: &[u8]) -> Option<(f64, f64)> {
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" { return None; }
    let le = |o: usize| b.get(o..o + 4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) as usize);
    let (mut pos, mut bytes_per_s) = (12usize, 0usize);
    while pos + 8 <= b.len() {
        let n = le(pos + 4)?;
        if &b[pos..pos + 4] == b"fmt " { bytes_per_s = le(pos + 16)?; }
        if &b[pos..pos + 4] == b"data" {
            let present = b.len() - (pos + 8);
            // 0xFFFFFFFF = length not known when written (streamed): nothing to compare
            return (bytes_per_s > 0 && n != u32::MAX as usize && present < n).then(|| (n as f64 / bytes_per_s as f64, present as f64 / bytes_per_s as f64));
        }
        pos += 8 + n + (n & 1);
    }
    None
}

/// Decode ANY supported container/codec by content into mono f32 at the file's own rate. See the module header for the supported list and the error contract.
pub fn decode(bytes: Vec<u8>) -> Result<Mono, String> {
    let keep = bytes.clone();
    match decode_native(bytes) {
        Ok(m) => Ok(m),
        Err(native) => decode_ffmpeg(&keep).map_err(|f| format!("{native}; ffmpeg fallback: {f}")),
    }
}

/// Fallback for what the pure-Rust decoders cannot read (Opus, WMA, AMR, a video file's audio track …): the system `ffmpeg` converts to float WAV (own rate kept, mixed to mono), then the built-in WAV
/// parser reads it. The codec field says `ffmpeg(fallback)` so a baseline row records which path measured it. Missing ffmpeg = a clear error, never a guess.
fn decode_ffmpeg(bytes: &[u8]) -> Result<Mono, String> {
    let dir = std::env::temp_dir().join(format!("ozone_acoustics_{}_{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (src, out) = (dir.join("in.bin"), dir.join("out.wav"));
    let r = (|| -> Result<Mono, String> {
        std::fs::write(&src, bytes).map_err(|e| e.to_string())?;
        let o = std::process::Command::new("ffmpeg").args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i"]).arg(&src).args(["-vn", "-ac", "1", "-acodec", "pcm_f32le", "-f", "wav"]).arg(&out).output().map_err(|e| format!("ffmpeg not runnable ({e})"))?;
        if !o.status.success() { return Err(String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("ffmpeg failed").to_string()); }
        let mut m = parse_wav_mono(&std::fs::read(&out).map_err(|e| e.to_string())?)?;
        m.codec = "ffmpeg(fallback)".into();
        Ok(m)
    })();
    let _ = std::fs::remove_dir_all(&dir);
    r
}

fn decode_native(bytes: Vec<u8>) -> Result<Mono, String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
    use symphonia::core::errors::Error as SErr;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;
    let wav_fallback = bytes.clone();
    let mss = MediaSourceStream::new(Box::new(std::io::Cursor::new(bytes)), Default::default());
    let probed = match symphonia::default::get_probe().format(&Hint::new(), mss, &FormatOptions::default(), &MetadataOptions::default()) {
        Ok(p) => p,
        Err(_) => return parse_wav_mono(&wav_fallback).map(|mut m| { m.codec = "wav(builtin)".into(); m }).map_err(|_| "unrecognised audio container/codec: Opus, WMA and other formats need the ffmpeg tool call to produce a WAV or FLAC first".to_string()),
    };
    let mut format = probed.format;
    let track = format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or("no decodable audio track in this file")?;
    let (id, params) = (track.id, track.codec_params.clone());
    let codec = symphonia::default::get_codecs().get_codec(params.codec).map(|d| d.short_name.to_string()).unwrap_or_else(|| "unknown".into());
    let mut decoder = symphonia::default::get_codecs().make(&params, &DecoderOptions::default()).map_err(|e| format!("{codec}: no decoder ({e}); use the ffmpeg tool call to convert"))?;
    let (mut x, mut sr, mut ch, mut errs) = (Vec::<f32>::new(), params.sample_rate.unwrap_or(0), 1u16, 0u32);
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SErr::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SErr::ResetRequired) => break,
            Err(e) => {
                if x.is_empty() { return Err(format!("{codec}: {e}")); }
                errs += 1;
                break;
            }
        };
        if packet.track_id() != id { continue; }
        match decoder.decode(&packet) {
            Ok(buf) => {
                let spec = *buf.spec();
                sr = spec.rate;
                ch = spec.channels.count().max(1) as u16;
                let mut sb = SampleBuffer::<f32>::new(buf.capacity() as u64, spec);
                sb.copy_interleaved_ref(buf);
                for fr in sb.samples().chunks(ch as usize) { x.push(fr.iter().sum::<f32>() / ch as f32); }
            }
            Err(SErr::DecodeError(_)) => errs += 1,
            Err(e) => { if x.is_empty() { return Err(format!("{codec}: {e}")); } errs += 1; break; }
        }
    }
    if x.is_empty() || sr == 0 { return Err(format!("{codec}: decoded no audio samples")); }
    Ok(Mono { x, sr, channels: ch, codec, decode_errors: errs })
}

/// FFT-free band-limited resampler (windowed sinc, Hann, 16 taps per side). Used to bring a recording to 16 kHz for the speech measurements.
pub fn resample(x: &[f32], sr_in: u32, sr_out: u32) -> Vec<f32> {
    if sr_in == sr_out || x.is_empty() { return x.to_vec(); }
    let ratio = sr_out as f64 / sr_in as f64;
    let cutoff = ratio.min(1.0);
    let half = 16.0 / cutoff;
    let n_out = (x.len() as f64 * ratio).round() as usize;
    (0..n_out).map(|i| {
        let t = i as f64 / ratio;
        let (a, b) = (((t - half).ceil().max(0.0)) as usize, ((t + half).floor() as usize).min(x.len() - 1));
        let mut acc = 0.0f64;
        for j in a..=b {
            let d = j as f64 - t;
            let w = 0.5 + 0.5 * (std::f64::consts::PI * d / half).cos();
            let s = if d == 0.0 { 1.0 } else { (std::f64::consts::PI * d * cutoff).sin() / (std::f64::consts::PI * d * cutoff) };
            acc += x[j] as f64 * s * cutoff * w;
        }
        acc as f32
    }).collect()
}

/// Parse a RIFF/WAVE file (PCM 8/16/24/32, IEEE float 32/64, EXTENSIBLE) and mix to mono. Non-WAV input is an ERROR naming the converter (ffmpeg tool call) — nothing is guessed.
pub fn parse_wav_mono(b: &[u8]) -> Result<Mono, String> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file: decode other formats with the ffmpeg tool call and pass the WAV".to_string());
    }
    let (mut pos, mut fmt, mut data): (usize, Option<(u16, u16, u32, u16)>, Option<&[u8]>) = (12, None, None);
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let sz = u32::from_le_bytes([b[pos + 4], b[pos + 5], b[pos + 6], b[pos + 7]]) as usize;
        let body = &b[pos + 8..(pos + 8 + sz).min(b.len())];
        if id == b"fmt " && body.len() >= 16 {
            let mut tag = u16::from_le_bytes([body[0], body[1]]);
            let ch = u16::from_le_bytes([body[2], body[3]]);
            let sr = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            let bits = u16::from_le_bytes([body[14], body[15]]);
            if tag == 0xFFFE && body.len() >= 26 {
                tag = u16::from_le_bytes([body[24], body[25]]);
            }
            fmt = Some((tag, ch, sr, bits));
        } else if id == b"data" {
            data = Some(body);
        }
        pos += 8 + sz + (sz & 1);
    }
    let (tag, ch, sr, bits) = fmt.ok_or("WAV has no fmt chunk")?;
    let d = data.ok_or("WAV has no data chunk")?;
    if ch == 0 || sr == 0 {
        return Err("WAV fmt chunk is invalid (0 channels or 0 Hz)".to_string());
    }
    let bps = (bits / 8) as usize;
    if bps == 0 || !matches!((tag, bits), (1, 8) | (1, 16) | (1, 24) | (1, 32) | (3, 32) | (3, 64)) {
        return Err(format!("unsupported WAV encoding (format tag {tag}, {bits} bits)"));
    }
    let frames = d.len() / (bps * ch as usize);
    let mut x = Vec::with_capacity(frames);
    for f in 0..frames {
        let mut acc = 0f64;
        for c in 0..ch as usize {
            let o = (f * ch as usize + c) * bps;
            let s = &d[o..o + bps];
            acc += match (tag, bits) {
                (1, 8) => (s[0] as f64 - 128.0) / 128.0,
                (1, 16) => i16::from_le_bytes([s[0], s[1]]) as f64 / 32768.0,
                (1, 24) => (((s[0] as i32) << 8 | (s[1] as i32) << 16 | (s[2] as i32) << 24) >> 8) as f64 / 8388608.0,
                (1, 32) => i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64 / 2147483648.0,
                (3, 32) => f32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64,
                _ => f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]),
            };
        }
        x.push((acc / ch as f64) as f32);
    }
    Ok(Mono { x, sr, channels: ch, codec: format!("wav tag {tag} {bits}-bit"), decode_errors: 0 })
}

pub fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f64::consts::PI / len as f64;
        for s in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin());
                let (a, b) = (s + k, s + k + len / 2);
                let (tr, ti) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

/// One measured window. `None` = not measurable on this window (recorded as absent by the caller).
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Descriptors {
    pub duration_s: f64,
    pub level_dbfs: f64,
    pub spectral_centroid_hz: Option<f64>,
    pub spectral_flatness: Option<f64>,
    pub spectral_tilt_db_oct: Option<f64>,
    pub onset_rate_per_s: Option<f64>,
    pub harmonic_ratio: Option<f64>,
    pub f0_median_hz: Option<f64>,
    pub f0_range_st: Option<f64>,
    /// where the energy actually is (Welch spectrum of the window): strongest bin, and the frequencies below/above which 5 % of the energy lies — the sound's own measured band, needed for species whose calls are
    /// outside the speech range (infrasonic whale calls, ultrasonic bat calls)
    pub peak_hz: Option<f64>,
    pub band_lo_hz: Option<f64>,
    pub band_hi_hz: Option<f64>,
    pub bandwidth_hz: Option<f64>,
    /// the analysis band this row was measured with (so a row is reproducible and comparable only with rows of the same band)
    pub band: Option<Band>,
}

/// The frequency range the pitch search and spectral-tilt fit look in. The human-speech numbers (F0 60–4000 Hz, tilt 100–8000 Hz) were baked into the first version and would have made infrasonic or
/// ultrasonic sources invisible; a band is now an explicit, recorded parameter. Presets: `audible` (the original behaviour, kept for parity), `ultrasonic` (1 kHz–Nyquist), `infrasonic` (1–200 Hz),
/// `full` (1 Hz–Nyquist). Everything is clamped to the file's Nyquist.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Band {
    pub name: String,
    pub f0_min_hz: f64,
    pub f0_max_hz: f64,
    pub tilt_lo_hz: f64,
    pub tilt_hi_hz: f64,
}

impl Band {
    pub fn preset(name: &str, sr: u32) -> Option<Band> {
        let nyq = sr as f64 / 2.0 - 1.0;
        let (f0a, f0b, ta, tb): (f64, f64, f64, f64) = match name {
            "audible" => (60.0, 4000.0, 100.0, 8000.0),
            "ultrasonic" => (1000.0, 50000.0, 1000.0, 120000.0),
            "infrasonic" => (1.0, 100.0, 1.0, 200.0),
            "full" => (1.0, 50000.0, 1.0, 200000.0),
            _ => return None,
        };
        let b = Band { name: name.to_string(), f0_min_hz: f0a, f0_max_hz: f0b.min(nyq / 2.0), tilt_lo_hz: ta, tilt_hi_hz: tb.min(nyq) };
        if b.f0_min_hz >= b.f0_max_hz || b.tilt_lo_hz >= b.tilt_hi_hz { None } else { Some(b) }
    }
    /// Bands that exist for this sample rate, widest-coverage first: audible always (when the rate allows), ultrasonic when Nyquist > 20 kHz, infrasonic when the window is long enough (≥ 2 s).
    pub fn applicable(sr: u32, seconds: f64) -> Vec<Band> {
        let mut v: Vec<Band> = vec![];
        if let Some(b) = Band::preset("audible", sr) { v.push(b); }
        if sr as f64 / 2.0 > 20000.0 { if let Some(b) = Band::preset("ultrasonic", sr) { v.push(b); } }
        if seconds >= 2.0 { if let Some(b) = Band::preset("infrasonic", sr) { v.push(b); } }
        v
    }
}

fn percentile(v: &mut Vec<f64>, p: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let k = (p / 100.0) * (v.len() as f64 - 1.0);
    let (lo, hi) = (k.floor() as usize, k.ceil() as usize);
    v[lo] + (v[hi] - v[lo]) * (k - lo as f64)
}

/// Measure one window of samples. Windows shorter than 0.1 s return only duration + level.
pub fn describe(x: &[f32], sr: u32) -> Descriptors {
    describe_band(x, sr, &Band::preset("audible", sr).unwrap_or(Band { name: "audible".into(), f0_min_hz: 60.0, f0_max_hz: (sr as f64 / 4.0).min(4000.0), tilt_lo_hz: 100.0, tilt_hi_hz: sr as f64 / 2.0 - 1.0 }))
}

/// `describe` with an explicit analysis band (see `Band`). Pitch frames are at least 4 periods of the lowest F0 searched, so a 15 Hz call is measurable.
pub fn describe_band(x: &[f32], sr: u32, band: &Band) -> Descriptors {
    let n = x.len();
    let mut d = Descriptors { duration_s: n as f64 / sr as f64, band: Some(band.clone()), ..Default::default() };
    let ms = x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / n.max(1) as f64;
    d.level_dbfs = 20.0 * ms.sqrt().max(1e-9).log10();
    if n < (sr as usize) / 10 {
        return d;
    }
    // power spectrum of the whole window (Hann), zero-padded to a power of two
    let m = n.next_power_of_two();
    let (mut re, mut im) = (vec![0f64; m], vec![0f64; m]);
    for (i, v) in x.iter().enumerate() {
        re[i] = *v as f64 * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (n as f64 - 1.0)).cos());
    }
    fft(&mut re, &mut im);
    let half = m / 2;
    let p: Vec<f64> = (0..=half).map(|k| re[k] * re[k] + im[k] * im[k] + 1e-12).collect();
    let fq: Vec<f64> = (0..=half).map(|k| k as f64 * sr as f64 / m as f64).collect();
    let tot: f64 = p.iter().sum();
    d.spectral_centroid_hz = Some(fq.iter().zip(&p).map(|(f, q)| f * q).sum::<f64>() / tot);
    d.spectral_flatness = Some((p.iter().map(|q| q.ln()).sum::<f64>() / p.len() as f64).exp() / (tot / p.len() as f64));
    let sel: Vec<usize> = (0..fq.len()).filter(|&k| fq[k] >= band.tilt_lo_hz && fq[k] <= band.tilt_hi_hz.min(sr as f64 / 2.0 - 1.0)).collect();
    {
        let (mut c, mut got_lo, mut got_hi) = (0.0, false, false);
        d.peak_hz = Some(fq[(1..p.len()).max_by(|&a, &b| p[a].partial_cmp(&p[b]).unwrap()).unwrap_or(0)]);
        for (f, q) in fq.iter().zip(&p) {
            c += q;
            if !got_lo && c >= 0.05 * tot { d.band_lo_hz = Some(*f); got_lo = true; }
            if !got_hi && c >= 0.95 * tot { d.band_hi_hz = Some(*f); got_hi = true; }
        }
        d.bandwidth_hz = Some((fq.iter().zip(&p).map(|(f, q)| (f - d.spectral_centroid_hz.unwrap_or(0.0)).powi(2) * q).sum::<f64>() / tot).sqrt());
    }
    if sel.len() > 4 {
        let (xs, ys): (Vec<f64>, Vec<f64>) = (sel.iter().map(|&k| fq[k].log2()).collect(), sel.iter().map(|&k| 10.0 * p[k].log10()).collect());
        let (mx, my) = (xs.iter().sum::<f64>() / xs.len() as f64, ys.iter().sum::<f64>() / ys.len() as f64);
        let (sxy, sxx): (f64, f64) = xs.iter().zip(&ys).fold((0.0, 0.0), |a, (x, y)| (a.0 + (x - mx) * (y - my), a.1 + (x - mx) * (x - mx)));
        if sxx > 0.0 {
            d.spectral_tilt_db_oct = Some(sxy / sxx);
        }
    }
    // frames: 40 ms (hop 10 ms), or 4 periods of the lowest F0 searched when that is longer (infrasound)
    let size = ((0.040f64).max(4.0 / band.f0_min_hz) * sr as f64) as usize;
    let hop = (size / 4).max(1);
    if n < size + hop {
        return d;
    }
    let frames: Vec<&[f32]> = (0..=(n - size) / hop).map(|i| &x[i * hop..i * hop + size]).collect();
    let env: Vec<f64> = frames.iter().map(|f| (f.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / size as f64).sqrt()).collect();
    if env.len() > 4 {
        let diff: Vec<f64> = env.windows(2).map(|w| w[1] - w[0]).collect();
        let mut ad: Vec<f64> = diff.iter().map(|v| v.abs()).collect();
        let thr = percentile(&mut ad, 90.0);
        d.onset_rate_per_s = Some(diff.iter().filter(|v| **v > thr && **v > 0.0).count() as f64 / d.duration_s);
    }
    let (lo, hi_lag) = (((sr as f64 / band.f0_max_hz) as usize).max(2), (sr as f64 / band.f0_min_hz) as usize);
    // a pitch is only claimed for a window whose energy is mostly INSIDE the band: a 40 kHz tone has autocorrelation peaks at every multiple of its period, which an audible-band search would report as a spurious ~4 kHz F0
    let in_band: f64 = fq.iter().zip(&p).filter(|(f, _)| **f <= band.tilt_hi_hz).map(|(_, q)| *q).sum::<f64>() / tot;
    if in_band < 0.5 {
        return d;
    }
    let stride = (frames.len() / 120).max(1);
    let (mut f0s, mut hs): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
    for f in frames.iter().step_by(stride) {
        let mean = f.iter().map(|v| *v as f64).sum::<f64>() / size as f64;
        let g: Vec<f64> = f.iter().map(|v| *v as f64 - mean).collect();
        let e0: f64 = g.iter().map(|v| v * v).sum();
        if e0 < 1e-8 * size as f64 || hi_lag >= size {
            continue;
        }
        let ac: Vec<f64> = (0..=hi_lag).map(|l| g[..size - l].iter().zip(&g[l..]).map(|(a, b)| a * b).sum::<f64>() / (e0 + 1e-12)).collect();
        let Some(neg) = (1..=hi_lag).find(|&l| ac[l] < 0.0) else { continue }; // first zero crossing counted from lag 1 (acoustics-3): from `lo` it skipped the first peak for periods near the band's top edge
        let neg = neg.max(lo); // candidates only inside the band (the zero-crossing guard above must not let a lag below the band's top frequency win)
        if hi_lag + 1 - neg < 3 {
            continue;
        }
        let (mut k, mut best) = (neg, f64::MIN);
        for l in neg..=hi_lag {
            if ac[l] > best {
                best = ac[l];
                k = l;
            }
        }
        hs.push(best);
        if best > 0.5 {
            // sub-harmonic guard (acoustics-3): at few samples per period an exact integer multiple of the period can out-score the true period — take the SMALLEST local peak within 10 % of the best
            for l in (neg + 1)..hi_lag {
                if ac[l] >= 0.9 * best && ac[l] >= ac[l - 1] && ac[l] >= ac[l + 1] { k = l; break; }
            }
            let frac = if k > 0 && k < hi_lag { let (y0, y1, y2) = (ac[k - 1], ac[k], ac[k + 1]); let den = y0 - 2.0 * y1 + y2; if den != 0.0 { (0.5 * (y0 - y2) / den).clamp(-0.5, 0.5) } else { 0.0 } } else { 0.0 };
            f0s.push(sr as f64 / (k as f64 + frac));
        }
    }
    if !hs.is_empty() {
        d.harmonic_ratio = Some(percentile(&mut hs, 50.0));
    }
    if f0s.len() >= 8 {
        let med = percentile(&mut f0s.clone(), 50.0);
        d.f0_median_hz = Some(med);
        d.f0_range_st = Some(12.0 * (percentile(&mut f0s.clone(), 90.0) / percentile(&mut f0s, 10.0)).log2());
    }
    d
}


// ───────────────────────── spectral summary + event detection (replaces the sound engine's wrong time-domain "spectral" helpers) ─────────────────────────

/// Welch power spectrum (Hann, 50 % overlap, nfft ≤ 4096): (frequencies Hz, power). A window shorter than 32 samples has none.
pub fn welch(x: &[f32], sr: u32) -> Option<(Vec<f64>, Vec<f64>)> {
    if x.len() < 32 { return None; }
    let nfft = x.len().next_power_of_two().min(4096).max(32);
    let seg = nfft.min(x.len());
    let hop = (seg / 2).max(1);
    let mut acc = vec![0f64; nfft / 2 + 1];
    let mut count = 0usize;
    let mut st = 0usize;
    while st + seg <= x.len() {
        let (mut re, mut im) = (vec![0f64; nfft], vec![0f64; nfft]);
        for i in 0..seg { re[i] = x[st + i] as f64 * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (seg as f64 - 1.0)).cos()); }
        fft(&mut re, &mut im);
        for k in 0..=nfft / 2 { acc[k] += re[k] * re[k] + im[k] * im[k]; }
        count += 1;
        st += hop;
    }
    if count == 0 { return None; }
    Some(((0..=nfft / 2).map(|k| k as f64 * sr as f64 / nfft as f64).collect(), acc.into_iter().map(|p| p / count as f64 + 1e-18).collect()))
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct SpectralSummary {
    pub centroid_hz: f64,
    pub bandwidth_hz: f64,
    pub rolloff85_hz: f64,
    pub peak_hz: f64,
    /// frequencies below/above which 5 % of the energy lies — the measured band of the sound
    pub band_lo_hz: f64,
    pub band_hi_hz: f64,
    pub zero_crossing_rate: f64,
    /// 13 mel-frequency cepstral coefficients (40 mel filters over 0–Nyquist, log energy, DCT-II)
    pub mfcc: Vec<f64>,
}

pub fn spectral_summary(x: &[f32], sr: u32) -> Option<SpectralSummary> {
    let (fq, p) = welch(x, sr)?;
    let tot: f64 = p.iter().sum();
    let centroid = fq.iter().zip(&p).map(|(f, q)| f * q).sum::<f64>() / tot;
    let bw = (fq.iter().zip(&p).map(|(f, q)| (f - centroid).powi(2) * q).sum::<f64>() / tot).sqrt();
    let (mut c, mut roll, mut lo, mut hi) = (0.0, *fq.last().unwrap(), fq[0], *fq.last().unwrap());
    let (mut got_roll, mut got_lo, mut got_hi) = (false, false, false);
    for (f, q) in fq.iter().zip(&p) {
        c += q;
        if !got_lo && c >= 0.05 * tot { lo = *f; got_lo = true; }
        if !got_roll && c >= 0.85 * tot { roll = *f; got_roll = true; }
        if !got_hi && c >= 0.95 * tot { hi = *f; got_hi = true; }
    }
    let peak = fq[(1..p.len()).max_by(|&a, &b| p[a].partial_cmp(&p[b]).unwrap()).unwrap_or(0)];
    let zcr = x.windows(2).filter(|w| (w[0] >= 0.0) != (w[1] >= 0.0)).count() as f64 / x.len() as f64;
    // mel filterbank
    let mel = |f: f64| 2595.0 * (1.0 + f / 700.0).log10();
    let inv = |m: f64| 700.0 * (10f64.powf(m / 2595.0) - 1.0);
    let (nf, nyq) = (40usize, sr as f64 / 2.0);
    let pts: Vec<f64> = (0..nf + 2).map(|i| inv(mel(nyq) * i as f64 / (nf + 1) as f64)).collect();
    let logs: Vec<f64> = (0..nf).map(|m| {
        let e: f64 = fq.iter().zip(&p).map(|(f, q)| {
            let w = if *f >= pts[m] && *f <= pts[m + 1] { (f - pts[m]) / (pts[m + 1] - pts[m] + 1e-12) } else if *f > pts[m + 1] && *f <= pts[m + 2] { (pts[m + 2] - f) / (pts[m + 2] - pts[m + 1] + 1e-12) } else { 0.0 };
            w * q
        }).sum();
        (e + 1e-18).ln()
    }).collect();
    let mfcc: Vec<f64> = (0..13).map(|k| logs.iter().enumerate().map(|(i, l)| l * (std::f64::consts::PI * k as f64 * (i as f64 + 0.5) / nf as f64).cos()).sum()).collect();
    Some(SpectralSummary { centroid_hz: centroid, bandwidth_hz: bw, rolloff85_hz: roll, peak_hz: peak, band_lo_hz: lo, band_hi_hz: hi, zero_crossing_rate: zcr, mfcc })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Event {
    pub start_s: f64,
    pub end_s: f64,
    pub peak_db: f64,
    pub rms_db: f64,
    pub spectrum: Option<SpectralSummary>,
}

/// Energy-threshold event detection on 10 ms frames. The noise floor is the 10th percentile of the frame levels (NOT the file's mean power, which a loud event itself inflates); an event is a run
/// above floor + `threshold_db`, kept when its length is within [min_ms, max_ms]. Every event carries its MEASURED rms/peak dB and spectrum (band edges, peak frequency).
pub fn detect_events(x: &[f32], sr: u32, threshold_db: f64, min_ms: f64, max_ms: f64) -> Vec<Event> {
    detect_events_frame(x, sr, threshold_db, min_ms, max_ms, 10.0)
}

/// `detect_events` with an explicit frame length: the 10 ms default cannot see a 1–3 ms bat/dolphin pulse, so callers with ultrasonic material use 1 ms (the temporal resolution is the frame).
pub fn detect_events_frame(x: &[f32], sr: u32, threshold_db: f64, min_ms: f64, max_ms: f64, frame_ms: f64) -> Vec<Event> {
    let fl = ((sr as f64 * frame_ms / 1000.0) as usize).max(1);
    let fs = fl as f64 / sr as f64;
    let db: Vec<f64> = x.chunks(fl).map(|c| 10.0 * (c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / c.len() as f64).max(1e-12).log10()).collect();
    if db.is_empty() { return vec![]; }
    let floor = pct(&db, 10.0);
    let thr = floor + threshold_db;
    let (mut out, mut start): (Vec<Event>, Option<usize>) = (vec![], None);
    for i in 0..=db.len() {
        let on = i < db.len() && db[i] > thr;
        match (on, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                start = None;
                let ms = (i - s) as f64 * fs * 1000.0;
                if ms >= min_ms && ms <= max_ms {
                    let seg = &x[(s * fl).min(x.len())..(i * fl).min(x.len())];
                    let rms = 10.0 * (seg.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / seg.len().max(1) as f64).max(1e-12).log10();
                    out.push(Event { start_s: s as f64 * fs, end_s: i as f64 * fs, peak_db: db[s..i].iter().cloned().fold(f64::MIN, f64::max), rms_db: rms, spectrum: spectral_summary(seg, sr) });
                }
            }
            _ => {}
        }
    }
    out
}

/// Call-level summary of a window (taxonomy `call_level` descriptors): what a whole-window descriptor smears. Frame 1 ms when the file's Nyquist is above 48 kHz (ultrasonic pulses), else 10 ms.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct EventSummary {
    pub frame_ms: f64,
    pub count: usize,
    pub rate_per_s: Option<f64>,
    pub duration_ms_median: Option<f64>,
    pub interval_s_median: Option<f64>,
    pub band_lo_hz_median: Option<f64>,
    pub band_hi_hz_median: Option<f64>,
    pub peak_hz_median: Option<f64>,
    pub rms_db_median: Option<f64>,
}

pub fn event_summary(x: &[f32], sr: u32) -> EventSummary {
    let frame_ms = if sr > 96000 { 1.0 } else { 10.0 };
    let ev = detect_events_frame(x, sr, 12.0, frame_ms, 10000.0, frame_ms);
    let mut o = EventSummary { frame_ms, count: ev.len(), ..Default::default() };
    if ev.is_empty() { return o; }
    let dur = x.len() as f64 / sr as f64;
    o.rate_per_s = Some(ev.len() as f64 / dur);
    o.duration_ms_median = Some(pct(&ev.iter().map(|e| (e.end_s - e.start_s) * 1000.0).collect::<Vec<_>>(), 50.0));
    if ev.len() >= 2 { o.interval_s_median = Some(pct(&ev.windows(2).map(|w| w[1].start_s - w[0].end_s).collect::<Vec<_>>(), 50.0)); }
    let med = |f: &dyn Fn(&SpectralSummary) -> f64| -> Option<f64> { let v: Vec<f64> = ev.iter().filter_map(|e| e.spectrum.as_ref().map(|s| f(s))).collect(); if v.is_empty() { None } else { Some(pct(&v, 50.0)) } };
    o.band_lo_hz_median = med(&|s| s.band_lo_hz);
    o.band_hi_hz_median = med(&|s| s.band_hi_hz);
    o.peak_hz_median = med(&|s| s.peak_hz);
    o.rms_db_median = Some(pct(&ev.iter().map(|e| e.rms_db).collect::<Vec<_>>(), 50.0));
    o
}

// ───────────────────────── speech study (port of tools/ears-mcp/speech_study.py + corpus_baseline.continuity) ─────────────────────────

fn pct(v: &[f64], p: f64) -> f64 {
    let mut a = v.to_vec();
    percentile(&mut a, p)
}

fn frame_starts(n: usize, size: usize, hop: usize) -> Vec<usize> {
    if n < size { vec![] } else { (0..1 + (n - size) / hop).map(|i| i * hop).collect() }
}

/// F0 per 40 ms frame (hop 10 ms), 60–500 Hz, normalised autocorrelation peak > `thr`, parabolic interpolation; 0.0 = unvoiced.
pub fn f0_track(x: &[f32], sr: u32) -> Vec<f64> {
    let (size, hop) = ((0.040 * sr as f64) as usize, (0.010 * sr as f64) as usize);
    let (lo, hi) = ((sr as f64 / 500.0) as usize, (sr as f64 / 60.0) as usize);
    let thr = 0.35;
    frame_starts(x.len(), size, hop).into_iter().map(|st| {
        let f = &x[st..st + size];
        let mean = f.iter().map(|v| *v as f64).sum::<f64>() / size as f64;
        let g: Vec<f64> = f.iter().map(|v| *v as f64 - mean).collect();
        let e0: f64 = g.iter().map(|v| v * v).sum();
        if e0 < 1e-6 * size as f64 || hi >= size { return 0.0; }
        let ac: Vec<f64> = (lo..=hi).map(|l| g[..size - l].iter().zip(&g[l..]).map(|(a, b)| a * b).sum::<f64>() / (e0 + 1e-12)).collect();
        let mut k = 0;
        for i in 1..ac.len() { if ac[i] > ac[k] { k = i; } }
        if ac[k] > thr && k > 0 && k < ac.len() - 1 {
            let (y0, y1, y2) = (ac[k - 1], ac[k], ac[k + 1]);
            let den = y0 - 2.0 * y1 + y2;
            let fr = if den != 0.0 { 0.5 * (y0 - y2) / den } else { 0.0 };
            sr as f64 / ((lo + k) as f64 + fr)
        } else { 0.0 }
    }).collect()
}

/// Octave-continuity correction of an F0 track (corpus_baseline.continuity): a voiced frame more than 5 st from its 15-frame running median is moved by ±1 octave when that lands within 1.5 st of
/// the median, otherwise dropped. Returns (corrected track, share fixed, share dropped).
pub fn f0_continuity(f0: &[f64]) -> (Vec<f64>, f64, f64) {
    let idx: Vec<usize> = (0..f0.len()).filter(|&i| f0[i] > 0.0).collect();
    if idx.len() < 8 { return (f0.to_vec(), 0.0, 0.0); }
    let st: Vec<f64> = idx.iter().map(|&i| 12.0 * (f0[i] / 100.0).log2()).collect();
    let (win, dev, fix) = (15usize, 5.0, 1.5);
    let mut out = f0.to_vec();
    let (mut fixed, mut dropped) = (0usize, 0usize);
    for (j, &i) in idx.iter().enumerate() {
        let (lo, hi) = (j.saturating_sub(win / 2), (j + win / 2 + 1).min(idx.len()));
        let med = pct(&st[lo..hi], 50.0);
        if (st[j] - med).abs() > dev {
            if (st[j] + 12.0 - med).abs() <= fix { out[i] = f0[i] * 2.0; fixed += 1; }
            else if (st[j] - 12.0 - med).abs() <= fix { out[i] = f0[i] * 0.5; fixed += 1; }
            else { out[i] = 0.0; dropped += 1; }
        }
    }
    (out, fixed as f64 / idx.len() as f64, dropped as f64 / idx.len() as f64)
}

fn lpc(frame: &[f64], order: usize) -> Option<Vec<f64>> {
    let n = frame.len();
    let r: Vec<f64> = (0..=order).map(|l| frame[..n - l].iter().zip(&frame[l..]).map(|(a, b)| a * b).sum()).collect();
    if r[0] <= 0.0 { return None; }
    let mut a = vec![0.0; order + 1];
    a[0] = 1.0;
    let mut err = r[0];
    for i in 1..=order {
        let acc = r[i] + (1..i).map(|j| a[j] * r[i - j]).sum::<f64>();
        let k = -acc / err;
        let prev = a.clone();
        for j in 1..i { a[j] = prev[j] + k * prev[i - j]; }
        a[i] = k;
        err *= 1.0 - k * k;
        if err <= 0.0 { return None; }
    }
    Some(a)
}

type C = (f64, f64);
fn cmul(a: C, b: C) -> C { (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0) }
fn cdiv(a: C, b: C) -> C { let d = b.0 * b.0 + b.1 * b.1 + 1e-300; ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d) }

/// Roots of the monic polynomial z^n + a1 z^(n-1) + … + an (Durand–Kerner).
fn poly_roots(a: &[f64]) -> Vec<C> {
    let n = a.len() - 1;
    let mut z: Vec<C> = (0..n).map(|k| { let mut p = (1.0, 0.0); for _ in 0..k { p = cmul(p, (0.4, 0.9)); } p }).collect();
    for _ in 0..500 {
        let mut delta = 0.0f64;
        for i in 0..n {
            let mut pv = (1.0, 0.0);
            for c in &a[1..] { pv = cmul(pv, z[i]); pv = (pv.0 + c, pv.1); }
            let mut den = (1.0, 0.0);
            for j in 0..n { if j != i { den = cmul(den, (z[i].0 - z[j].0, z[i].1 - z[j].1)); } }
            let d = cdiv(pv, den);
            z[i] = (z[i].0 - d.0, z[i].1 - d.1);
            delta = delta.max(d.0.abs() + d.1.abs());
        }
        if delta < 1e-12 { break; }
    }
    z
}

/// Formants of one frame by LPC (order 12, pre-emphasis 0.97, Hamming): resonances 90–5000 Hz with bandwidth < 400 Hz, ascending.
pub fn formants(frame: &[f32], sr: u32) -> Vec<f64> {
    let m = frame.len();
    if m < 16 { return vec![]; }
    let pre: Vec<f64> = (0..m).map(|i| if i == 0 { frame[0] as f64 } else { frame[i] as f64 - 0.97 * frame[i - 1] as f64 }).collect();
    let w: Vec<f64> = (0..m).map(|i| pre[i] * (0.54 - 0.46 * (2.0 * std::f64::consts::PI * i as f64 / (m as f64 - 1.0)).cos())).collect();
    let Some(a) = lpc(&w, 12) else { return vec![] };
    let mut out: Vec<f64> = poly_roots(&a).into_iter().filter(|z| z.1 > 0.01).filter_map(|z| {
        let fq = z.1.atan2(z.0) * sr as f64 / (2.0 * std::f64::consts::PI);
        let bw = -(z.0 * z.0 + z.1 * z.1).sqrt().ln() * sr as f64 / std::f64::consts::PI;
        if fq > 90.0 && fq < 5000.0 && bw < 400.0 { Some(fq) } else { None }
    }).collect();
    out.sort_by(|a, b| a.partial_cmp(b).unwrap());
    out
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct SpeechStudy {
    pub seconds: f64,
    pub level_dbfs: f64,
    pub voiced_fraction: f64,
    pub f0_raw_median_hz: Option<f64>,
    pub f0_raw_range_st: Option<f64>,
    pub octave_fixed_share: f64,
    pub octave_dropped_share: f64,
    pub f0_median_hz: Option<f64>,
    pub f0_range_st: Option<f64>,
    pub tilt_db_oct: Option<f64>,
    pub syll_per_s: Option<f64>,
    pub pause_share: Option<f64>,
    pub pause_count: Option<usize>,
    pub f1_hz: Option<f64>,
    pub f2_hz: Option<f64>,
    pub f3_hz: Option<f64>,
    pub formant_frames_used: usize,
}

/// Speech descriptors of a window at 16 kHz (the caller resamples; see `resample`).
pub fn speech_study(x: &[f32], sr: u32) -> SpeechStudy {
    let mut o = SpeechStudy { seconds: x.len() as f64 / sr as f64, ..Default::default() };
    let ms = x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64;
    o.level_dbfs = 20.0 * ms.sqrt().max(1e-9).log10();
    let f0 = f0_track(x, sr);
    let voiced: Vec<bool> = f0.iter().map(|v| *v > 0.0).collect();
    if !f0.is_empty() { o.voiced_fraction = voiced.iter().filter(|b| **b).count() as f64 / f0.len() as f64; }
    let v: Vec<f64> = f0.iter().copied().filter(|v| *v > 0.0).collect();
    if v.len() >= 5 {
        o.f0_raw_median_hz = Some(pct(&v, 50.0));
        o.f0_raw_range_st = Some(12.0 * (pct(&v, 90.0) / pct(&v, 10.0)).log2());
    }
    let (g, fix, drop) = f0_continuity(&f0);
    o.octave_fixed_share = fix;
    o.octave_dropped_share = drop;
    let gv: Vec<f64> = g.iter().copied().filter(|v| *v > 0.0).collect();
    if gv.len() >= 8 {
        o.f0_median_hz = Some(pct(&gv, 50.0));
        o.f0_range_st = Some(12.0 * (pct(&gv, 90.0) / pct(&gv, 10.0)).log2());
    }
    // formants + tilt on voiced, reasonably loud 25 ms frames
    let (size, hop) = ((0.025 * sr as f64) as usize, (0.010 * sr as f64) as usize);
    let starts = frame_starts(x.len(), size, hop);
    let n = starts.len().min(f0.len());
    let rms: Vec<f64> = starts[..n].iter().map(|&s| (x[s..s + size].iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / size as f64).sqrt()).collect();
    let vr: Vec<f64> = (0..n).filter(|&i| voiced[i]).map(|i| rms[i]).collect();
    let (mut f1, mut f2, mut f3, mut tilts) = (vec![], vec![], vec![], vec![]);
    if !vr.is_empty() {
        let loud_thr = 0.25 * pct(&vr, 75.0);
        for i in 0..n {
            if !(voiced[i] && rms[i] > loud_thr) { continue; }
            let fr = &x[starts[i]..starts[i] + size];
            // formants through the VALIDATED path (10 kHz analysis, order 12, pre-emphasis 0.97: ground-truth grid 2026-11-25 — F1 3.6 %, F2 1.1 %, F3 0.7 %); the earlier 16 kHz estimate failed that grid (F1 error 184 %) so its Python parity is intentionally dropped for F1–F3
            let fr10 = resample(fr, sr, 10000);
            let fm = formants(&fr10, 10000);
            if fm.len() >= 3 { f1.push(fm[0]); f2.push(fm[1]); f3.push(fm[2]); }
            let (mut re, mut im) = (vec![0f64; 1024], vec![0f64; 1024]);
            for (j, v) in fr.iter().enumerate() { re[j] = *v as f64 * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * j as f64 / (size as f64 - 1.0)).cos()); }
            fft(&mut re, &mut im);
            let pts: Vec<(f64, f64)> = (0..=512).map(|k| (k as f64 * sr as f64 / 1024.0, re[k] * re[k] + im[k] * im[k] + 1e-12)).filter(|(f, _)| *f >= 100.0 && *f <= 4000.0).map(|(f, p)| (f.log2(), 10.0 * p.log10())).collect();
            if pts.len() > 4 {
                let (mx, my) = (pts.iter().map(|p| p.0).sum::<f64>() / pts.len() as f64, pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64);
                let (sxy, sxx) = pts.iter().fold((0.0, 0.0), |a, p| (a.0 + (p.0 - mx) * (p.1 - my), a.1 + (p.0 - mx) * (p.0 - mx)));
                if sxx > 0.0 { tilts.push(sxy / sxx); }
            }
        }
    }
    o.formant_frames_used = f1.len();
    if f1.len() >= 5 {
        o.f1_hz = Some(pct(&f1, 50.0).round());
        o.f2_hz = Some(pct(&f2, 50.0).round());
        o.f3_hz = Some(pct(&f3, 50.0).round());
    }
    if tilts.len() >= 5 { o.tilt_db_oct = Some(pct(&tilts, 50.0)); }
    // pauses + rate from the 20 ms energy envelope
    let (es, eh) = ((0.020 * sr as f64) as usize, (0.010 * sr as f64) as usize);
    let st = frame_starts(x.len(), es, eh);
    if !st.is_empty() && x.len() > es {
        let env: Vec<f64> = st.iter().map(|&s| (x[s..s + es].iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / es as f64).sqrt()).collect();
        let r = pct(&env, 95.0) + 1e-12;
        let quiet: Vec<bool> = env.iter().map(|e| 20.0 * (e / r + 1e-12).log10() < -35.0).collect();
        let (mut runs, mut c) = (vec![], 0usize);
        for q in &quiet { if *q { c += 1; } else if c > 0 { runs.push(c); c = 0; } }
        if c > 0 { runs.push(c); }
        let long: Vec<usize> = runs.into_iter().filter(|r| *r >= 15).collect();
        o.pause_count = Some(long.len());
        o.pause_share = Some(long.iter().sum::<usize>() as f64 / env.len() as f64);
        let len = env.len();
        let sm: Vec<f64> = (0..len).map(|i| (0..5i64).map(|k| { let j = i as i64 + k - 2; if j >= 0 && (j as usize) < len { env[j as usize] } else { 0.0 } }).sum::<f64>() / 5.0).collect();
        let thr = 0.3 * r;
        let peaks = (2..len.saturating_sub(2)).filter(|&i| sm[i] > thr && sm[i] > sm[i - 1] && sm[i] >= sm[i + 1] && sm[i] > sm[i - 2] && sm[i] >= sm[i + 2]).count();
        o.syll_per_s = Some(peaks as f64 / (x.len() as f64 / sr as f64));
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sine(f: f64, sr: u32, s: f64) -> Vec<f32> {
        (0..(sr as f64 * s) as usize).map(|i| (0.5 * (2.0 * std::f64::consts::PI * f * i as f64 / sr as f64).sin()) as f32).collect()
    }
    #[test]
    fn sine_is_tonal_with_right_f0_and_centroid() {
        let d = describe(&sine(220.0, 16000, 2.0), 16000);
        assert!((d.level_dbfs - -9.03).abs() < 0.2, "{}", d.level_dbfs);
        assert!((d.spectral_centroid_hz.unwrap() - 220.0).abs() < 15.0);
        assert!((d.f0_median_hz.unwrap() - 220.0).abs() < 6.0, "{:?}", d.f0_median_hz);
        assert!(d.harmonic_ratio.unwrap() > 0.8); // biased autocorrelation (same definition as the Python tool): a pure tone peaks at (size-lag)/size, not 1
        assert!(d.spectral_flatness.unwrap() < 0.05);
    }
    #[test]
    fn noise_is_flat_and_has_no_f0() {
        let mut s = 12345u64;
        let x: Vec<f32> = (0..32000).map(|_| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((s >> 33) as f32 / 1073741824.0) - 1.0 }).collect();
        let d = describe(&x, 16000);
        assert!(d.spectral_flatness.unwrap() > 0.5, "{:?}", d.spectral_flatness);
        assert!(d.f0_median_hz.is_none());
        assert!(d.harmonic_ratio.unwrap() < 0.5);
    }
    #[test]
    fn spectral_summary_of_a_tone_is_at_the_tone() {
        let s = spectral_summary(&sine(1000.0, 16000, 1.0), 16000).unwrap();
        assert!((s.peak_hz - 1000.0).abs() < 8.0, "{}", s.peak_hz);
        assert!((s.centroid_hz - 1000.0).abs() < 30.0);
        assert!(s.band_lo_hz < 1050.0 && s.band_hi_hz > 950.0 && s.band_hi_hz - s.band_lo_hz < 400.0);
        assert_eq!(s.mfcc.len(), 13);
    }
    #[test]
    fn detects_a_burst_with_its_measured_band() {
        let mut x = vec![0.0005f32; 16000 * 2];
        let t = sine(3000.0, 16000, 0.3);
        for (i, v) in t.iter().enumerate() { x[16000 + i] += *v; }
        let ev = detect_events(&x, 16000, 20.0, 50.0, 2000.0);
        assert_eq!(ev.len(), 1, "{ev:?}");
        assert!((ev[0].start_s - 1.0).abs() < 0.03 && (ev[0].end_s - 1.3).abs() < 0.03);
        let sp = ev[0].spectrum.as_ref().unwrap();
        assert!((sp.peak_hz - 3000.0).abs() < 20.0, "{}", sp.peak_hz);
        assert!(ev[0].rms_db > -12.0 && ev[0].rms_db < -8.0, "{}", ev[0].rms_db);
    }
    #[test]
    fn infrasonic_call_is_measurable_with_the_infrasonic_band() {
        // a 15 Hz tone (baleen-whale range) recorded at 1 kHz: the audible band (F0 >= 60 Hz) cannot see it, the infrasonic band can
        let x = sine(15.0, 1000, 20.0);
        let d = describe_band(&x, 1000, &Band::preset("infrasonic", 1000).unwrap());
        assert!((d.f0_median_hz.unwrap() - 15.0).abs() < 1.0, "{:?}", d.f0_median_hz);
        assert!((d.peak_hz.unwrap() - 15.0).abs() < 1.0, "{:?}", d.peak_hz);
        assert!(describe(&x, 1000).f0_median_hz.is_none());
    }
    #[test]
    fn ultrasonic_call_is_measurable_with_the_ultrasonic_band() {
        // a 40 kHz tone (bat range) at 250 kHz sampling
        let x = sine(40000.0, 250000, 1.0);
        let d = describe_band(&x, 250000, &Band::preset("ultrasonic", 250000).unwrap());
        assert!((d.peak_hz.unwrap() - 40000.0).abs() < 200.0, "{:?}", d.peak_hz);
        assert!((d.f0_median_hz.unwrap() - 40000.0).abs() < 1500.0, "{:?}", d.f0_median_hz);
        assert!(d.band_lo_hz.unwrap() > 30000.0 && d.band_hi_hz.unwrap() < 50000.0);
    }
    #[test]
    fn bands_follow_the_sample_rate() {
        assert_eq!(Band::applicable(16000, 1.0).len(), 1);
        assert!(Band::applicable(250000, 5.0).iter().any(|b| b.name == "ultrasonic") && Band::applicable(250000, 5.0).iter().any(|b| b.name == "infrasonic"));
    }
    #[test]
    fn event_summary_counts_pulses_and_their_band() {
        // five 2 ms, 40 kHz pulses at 250 kHz sampling, 100 ms apart: invisible to a 10 ms frame, found with the 1 ms frame
        let mut x = vec![0.0001f32; 250000];
        for k in 0..5 { let t = sine(40000.0, 250000, 0.002); for (i, v) in t.iter().enumerate() { x[25000 + k * 25000 + i] += *v; } }
        let s = event_summary(&x, 250000);
        assert_eq!(s.count, 5, "{s:?}");
        assert!((s.interval_s_median.unwrap() - 0.098).abs() < 0.01, "{:?}", s.interval_s_median);
        assert!((s.peak_hz_median.unwrap() - 40000.0).abs() < 1500.0, "{:?}", s.peak_hz_median);
        assert!(s.duration_ms_median.unwrap() >= 1.0 && s.duration_ms_median.unwrap() <= 4.0);
    }
    #[test]
    fn short_window_gives_only_level() {
        let d = describe(&sine(220.0, 16000, 0.05), 16000);
        assert!(d.spectral_centroid_hz.is_none() && d.f0_median_hz.is_none());
    }
    #[test]
    fn non_wav_is_an_error() {
        assert!(parse_wav_mono(b"ID3\x04\0\0\0\0\0\0notwav").is_err());
    }

    /// W1 (2026-11-24): the formant estimator `Measure` relies on recovers the resonances of a synthetic vowel (glottal pulse train through two resonators) within 12 %.
    #[test]
    fn formants_recover_a_synthetic_vowel() {
        let sr = 16000u32;
        let n = (sr as f64 * 0.4) as usize;
        let f0 = 110.0;
        let mut src = vec![0f64; n];
        let period = (sr as f64 / f0) as usize;
        for i in (0..n).step_by(period) { src[i] = 1.0; }
        // two-pole resonators at F1 = 700 Hz (bw 90) and F2 = 1200 Hz (bw 110), in series
        let res = |x: &[f64], f: f64, bw: f64| -> Vec<f64> {
            let r = (-std::f64::consts::PI * bw / sr as f64).exp();
            let th = 2.0 * std::f64::consts::PI * f / sr as f64;
            let (a1, a2) = (2.0 * r * th.cos(), -r * r);
            let mut y = vec![0f64; x.len()];
            for i in 0..x.len() { let y1 = if i >= 1 { y[i - 1] } else { 0.0 }; let y2 = if i >= 2 { y[i - 2] } else { 0.0 }; y[i] = x[i] + a1 * y1 + a2 * y2; }
            y
        };
        let y = res(&res(&src, 700.0, 90.0), 1200.0, 110.0);
        let peak = y.iter().fold(0f64, |m, v| m.max(v.abs())).max(1e-9);
        let x: Vec<f32> = y.iter().map(|v| (v / peak * 0.5) as f32).collect();
        let frame = &x[2000..2400];
        let f = formants(frame, sr);
        assert!(f.len() >= 2, "expected >= 2 resonances, got {f:?}");
        assert!((f[0] - 700.0).abs() < 0.12 * 700.0, "F1 {} vs 700", f[0]);
        assert!((f[1] - 1200.0).abs() < 0.12 * 1200.0, "F2 {} vs 1200", f[1]);
    }
}
