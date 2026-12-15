//! Native Simrad EK80 `.raw` reader (datagrams XML0 / FIL1 / RAW3). Complex samples are pulse-compressed against the transmit replica (the
//! tapered chirp of each ping's Parameter datagram, passed through the file's own two filter stages) and turned into received electrical
//! power. Calibrated Sv and target strength (2026-12-14) follow Simrad's complex-sample relations as echopype states them: the file's own gain, equivalent beam angle,
//! transmit power, absorption (Francois & Garrison 1982 from the stated temperature, salinity, depth and acidity), effective pulse length. A channel the file
//! does not fully calibrate keeps received power only.
//! Read datagram by datagram: memory does not grow with the file.

use std::collections::BTreeMap;
use std::io::Read;

/// Receiver sampling rate before the filters, by transceiver type (Simrad hardware; not stored in every file).
fn base_rate(transceiver: &str) -> f64 {
    match transceiver.to_ascii_uppercase().as_str() { "GPT" => 500_000.0, "SBT" => 50_000.0, "WBT HP" => 187_500.0, "WBT LF" => 93_750.0, _ => 1_500_000.0 }
}

type C = (f64, f64);

/// What the file's Configuration states about one channel's transducer.
#[derive(Clone, Debug, Default)]
struct Cal { nominal_hz: f64, psi_db: f64, gains: Vec<f64>, sa: Vec<f64>, pulses: Vec<f64>, bw: Option<(f64, f64)>, offset: Option<(f64, f64)> }

fn list(s: &str, name: &str) -> Vec<f64> { attr(s, name).map(|v| v.split(';').filter_map(|x| x.trim().parse().ok()).collect()).unwrap_or_default() }

/// Sound absorption, dB per metre (Francois & Garrison 1982), f in Hz, depth in m taken as pressure in dbar (as echopype's EK80 path does).
pub fn absorption_fg(f_hz: f64, t: f64, s: f64, depth: f64, ph: f64, c: f64) -> f64 {
    let f = f_hz / 1000.0;
    let a1 = 8.86 / c * 10f64.powf(0.78 * ph - 5.0);
    let f1 = 2.8 * (s / 35.0).sqrt() * 10f64.powf(4.0 - 1245.0 / (t + 273.0));
    let a2 = 21.44 * s / c * (1.0 + 0.025 * t);
    let p2 = 1.0 - 1.37e-4 * depth + 6.2e-9 * depth * depth;
    let f2 = 8.17 * 10f64.powf(8.0 - 1990.0 / (t + 273.0)) / (1.0 + 0.0018 * (s - 35.0));
    let p3 = 1.0 - 3.83e-5 * depth + 4.9e-10 * depth * depth;
    let a3 = if t < 20.0 { 4.937e-4 - 2.59e-5 * t + 9.11e-7 * t * t - 1.5e-8 * t.powi(3) } else { 3.964e-4 - 1.146e-5 * t + 1.45e-7 * t * t - 6.5e-10 * t.powi(3) };
    (a1 * f1 * f * f / (f * f + f1 * f1) + a2 * p2 * f2 * f * f / (f * f + f2 * f2) + a3 * p3 * f * f) / 1000.0
}

/// Effective pulse length of a pulse-compressed transmit signal: the energy of its normalised autocorrelation over its peak, in seconds (`interval` = sample spacing).
fn tau_effective(y: &[C], interval: f64) -> Option<f64> {
    if y.is_empty() { return None; }
    let norm: f64 = y.iter().map(|v| v.0 * v.0 + v.1 * v.1).sum();
    if norm <= 0.0 { return None; }
    let flipped: Vec<C> = y.iter().rev().map(|v| (v.0, -v.1)).collect();
    let ac = convolve(y, &flipped);
    let p: Vec<f64> = ac.iter().map(|v| (v.0 * v.0 + v.1 * v.1) / (norm * norm)).collect();
    let top = p.iter().cloned().fold(0.0, f64::max);
    (top > 0.0).then(|| p.iter().sum::<f64>() / (top * (1.0 / interval)))
}

/// Calibrated (Sv, TS) in dB of one echo, or None when the file does not state what it needs. `r` is the range in metres, `p_db` the received power in dB re 1 W.
fn calibrate(cal: &Cal, pulse: &Pulse, tau_eff: Option<f64>, c: f64, env: (f64, f64, f64, f64), r: f64, p_db: f64) -> Option<(f64, f64, String)> {
    let (t, s, depth, ph) = env;
    let fc = (pulse.f0 + pulse.f1) / 2.0;
    if cal.gains.is_empty() || cal.pulses.is_empty() || !(fc > 0.0) || !(pulse.power > 0.0) || !(r > 0.0) { return None; }
    let near = cal.pulses.iter().enumerate().min_by(|a, b| (a.1 - pulse.tau).abs().total_cmp(&(b.1 - pulse.tau).abs()))?.0;
    let broadband = pulse.form == 1;
    // transducer gain at the pulse length; a broadband signal also loses what the beam pattern takes off axis (zero on axis)
    let b = match (broadband, cal.bw, cal.offset) { (true, Some((bw1, bw2)), Some((o1, o2))) => { let (a1, a2) = ((o1 / (bw1 / 2.0)).powi(2), (o2 / (bw2 / 2.0)).powi(2)); 0.5 * 6.0206 * (a1 + a2 - 0.18 * a1 * a2) } _ => 0.0 };
    let gain = *cal.gains.get(near)? - b;
    let psi = if broadband { cal.psi_db + 20.0 * (cal.nominal_hz / fc).log10() } else { cal.psi_db };
    let wavelength = c / fc;
    let alpha = absorption_fg(fc, t, s, depth, ph, c);
    let tau = if broadband { tau_eff? } else { pulse.tau };
    // the range the time-varied gain is applied at: the echo range less a quarter pulse (EK80 hardware)
    let rt = r - c * pulse.tau / 4.0;
    if !(rt > 0.0) { return None; }
    let sa = if broadband { 0.0 } else { *cal.sa.get(near).unwrap_or(&0.0) };
    let sv = p_db + 20.0 * rt.log10() + 2.0 * alpha * rt - 10.0 * (wavelength * wavelength * pulse.power * c / (32.0 * std::f64::consts::PI.powi(2))).log10() - 2.0 * gain - 10.0 * tau.log10() - psi - 2.0 * sa;
    let ts = p_db + 40.0 * rt.log10() + 2.0 * alpha * rt - 10.0 * (wavelength * wavelength * pulse.power / (16.0 * std::f64::consts::PI.powi(2))).log10() - 2.0 * gain;
    Some((sv, ts, format!("gain {gain} dB, equivalent beam angle {psi:.4} dB, absorption {alpha:.6} dB/m, effective pulse {tau:.4e} s, transmit power {} W, wavelength {wavelength:.6} m", pulse.power)))
}

/// Attribute `name` of the first element whose text is `s`.
fn attr<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let a = s.find(&key)? + key.len();
    Some(&s[a..a + s[a..].find('"')?])
}
fn num(s: &str, name: &str) -> Option<f64> { attr(s, name)?.split(';').next()?.parse().ok() }

fn convolve(a: &[C], b: &[C]) -> Vec<C> {
    let mut out = vec![(0.0, 0.0); a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() { out[i + j].0 += x.0 * y.0 - x.1 * y.1; out[i + j].1 += x.0 * y.1 + x.1 * y.0; }
    }
    out
}

#[derive(Clone, PartialEq)]
struct Pulse { form: i64, f0: f64, f1: f64, tau: f64, interval: f64, power: f64, slope: f64 }

struct Filters { stages: BTreeMap<i16, (Vec<C>, usize)> }

fn replica(p: &Pulse, f: &Filters, fs: f64) -> Vec<C> {
    let n = (p.tau * fs).floor() as usize;
    let a = std::f64::consts::PI * (p.f1 - p.f0) / p.tau;
    let b = 2.0 * std::f64::consts::PI * p.f0;
    let mut y: Vec<f64> = (0..n).map(|i| { let t = i as f64 / fs; (a * t * t + b * t).cos() }).collect();
    let l = (p.tau * fs * p.slope * 2.0).round() as usize;
    if l > 1 {
        let w: Vec<f64> = (0..l).map(|i| 0.5 * (1.0 - (2.0 * std::f64::consts::PI * i as f64 / (l as f64 - 1.0)).cos())).collect();
        let (w1, w2) = w.split_at(l / 2);
        for (v, g) in y.iter_mut().zip(w1) { *v *= g; }
        let start = n.saturating_sub(w2.len());
        for (v, g) in y[start..].iter_mut().zip(w2) { *v *= g; }
    }
    let top = y.iter().cloned().fold(f64::MIN, f64::max);
    let mut s: Vec<C> = y.into_iter().map(|v| (v / top, 0.0)).collect();
    for (coeff, decimation) in f.stages.values() { s = convolve(&s, coeff).into_iter().step_by((*decimation).max(1)).collect(); }
    s
}

pub struct Echo { pub ping: u32, pub time_s: f64, pub range_m: f64, pub travel_ms: f64, pub power_db: f64, pub phase_rad: f64, pub sv_db: Option<f64>, pub ts_db: Option<f64> }
pub struct Channel { pub calibration: Option<String>, pub id: String, pub echoes: Vec<Echo>, pub pings: u32, pub samples_per_ping: usize, pub sectors: usize, pub frequency_hz: (f64, f64), pub pulse_s: f64, pub transmit_power_w: f64, pub pulse_compressed: bool }
pub struct Recording { pub channels: Vec<Channel>, pub sound_speed_ms: f64, pub temperature_c: Option<f64>, pub salinity: Option<f64>, pub datagrams: BTreeMap<String, u64>, pub not_read: Vec<String> }

pub fn read(path: &str) -> Result<Recording, String> {
    let mut file = std::io::BufReader::new(std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?);
    let (mut transceivers, mut pulses, mut filters) = (BTreeMap::<String, (String, f64)>::new(), BTreeMap::<String, Pulse>::new(), BTreeMap::<String, Filters>::new());
    let mut replicas: BTreeMap<String, (Pulse, Vec<C>)> = BTreeMap::new();
    let mut channels: BTreeMap<String, Channel> = BTreeMap::new();
    let (mut sound, mut temperature, mut salinity, mut acidity, mut depth) = (None, None, None, None, None);
    let mut cals: BTreeMap<String, Cal> = BTreeMap::new();
    let mut datagrams: BTreeMap<String, u64> = BTreeMap::new();
    let mut not_read: BTreeMap<String, u64> = BTreeMap::new();
    let mut offset = 0u64;
    loop {
        let mut head = [0u8; 4];
        match file.read_exact(&mut head) { Ok(()) => {} Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break, Err(e) => return Err(format!("{path}: {e}")) }
        let len = i32::from_le_bytes(head);
        if len < 12 { return Err(format!("{path}: datagram at byte {offset} states length {len}")); }
        let mut d = vec![0u8; len as usize + 4];
        file.read_exact(&mut d).map_err(|_| format!("{path}: truncated datagram at byte {offset}"))?;
        if d[len as usize..] != head { return Err(format!("{path}: datagram at byte {offset} does not end with its length")); }
        offset += len as u64 + 8;
        let kind = String::from_utf8_lossy(&d[..4]).into_owned();
        *datagrams.entry(kind.clone()).or_insert(0) += 1;
        let time_s = u64::from_le_bytes(d[4..12].try_into().map_err(|_| "short header")?) as f64 / 1e7 - 11_644_473_600.0;   // Windows ticks → Unix
        let body = &d[12..len as usize];
        match kind.as_str() {
            "XML0" => {
                let x = String::from_utf8_lossy(body);
                if x.contains("<Configuration") {
                    for c in x.split("<Channel ").skip(1) {
                        let c = format!(" {c}");
                        let Some(id) = attr(&c, "ChannelID") else { continue };
                        let Some(nominal) = num(&c, "Frequency") else { continue };
                        cals.insert(id.to_string(), Cal { nominal_hz: nominal, psi_db: num(&c, "EquivalentBeamAngle").unwrap_or(f64::NAN), gains: list(&c, "Gain"), sa: list(&c, "SaCorrection"), pulses: list(&c, "PulseDuration"),
                            bw: num(&c, "BeamWidthAlongship").zip(num(&c, "BeamWidthAthwartship")), offset: num(&c, "AngleOffsetAlongship").zip(num(&c, "AngleOffsetAthwartship")) });
                    }
                    for t in x.split("<Transceiver ").skip(1) {
                        let t = format!(" {t}");   // the lookup needs the space the split removed
                        let t = t.as_str();
                        let z = num(t, "Impedance").ok_or("a transceiver states no impedance")?;
                        let ty = attr(t, "TransceiverType").unwrap_or("WBT").to_string();
                        for c in t.split("<Channel ").skip(1) { if let Some(id) = attr(&format!(" {c}"), "ChannelID") { transceivers.insert(id.to_string(), (ty.clone(), z)); } }
                    }
                } else if let Some(e) = x.split("<Environment ").nth(1).map(|e| format!(" {e}")) {
                    sound = num(&e, "SoundSpeed").or(sound);
                    temperature = num(&e, "Temperature").or(temperature);
                    salinity = num(&e, "Salinity").or(salinity);
                    acidity = num(&e, "Acidity").or(acidity);
                    depth = num(&e, "Depth").or(depth);
                } else if x.contains("<Parameter") {
                    for c in x.split("<Channel ").skip(1) {
                        let c = format!(" {c}");
                        let id = attr(&c, "ChannelID").ok_or("a parameter names no channel")?.to_string();
                        let need = |k: &str| num(&c, k).ok_or_else(|| format!("{path}: parameter of {id} states no {k}"));
                        let form = need("PulseForm")? as i64;
                        let (f0, f1) = match (num(&c, "FrequencyStart"), num(&c, "FrequencyEnd"), num(&c, "Frequency")) { (Some(a), Some(b), _) => (a, b), (_, _, Some(f)) => (f, f), _ => return Err(format!("{path}: parameter of {id} states no frequency")) };
                        pulses.insert(id.clone(), Pulse { form, f0, f1, tau: need("PulseDuration")?, interval: need("SampleInterval")?, power: need("TransmitPower")?, slope: need("Slope")? });
                    }
                }
            }
            "FIL1" => {
                if body.len() < 136 { return Err(format!("{path}: short filter datagram")); }
                let stage = i16::from_le_bytes([body[0], body[1]]);
                let id = String::from_utf8_lossy(body[4..132].split(|&b| b == 0).next().unwrap_or_default()).to_string(); // ends at the first NUL; bytes after it are leftovers
                let n = i16::from_le_bytes([body[132], body[133]]) as usize;
                let dec = i16::from_le_bytes([body[134], body[135]]) as usize;
                let c = body.get(136..136 + n * 8).ok_or_else(|| format!("{path}: filter of {id} is shorter than stated"))?;
                let coeff = c.chunks_exact(8).map(|w| (f32::from_le_bytes([w[0], w[1], w[2], w[3]]) as f64, f32::from_le_bytes([w[4], w[5], w[6], w[7]]) as f64)).collect();
                filters.entry(id.clone()).or_insert_with(|| Filters { stages: BTreeMap::new() }).stages.insert(stage, (coeff, dec));
                replicas.remove(&id);
            }
            "RAW3" => {
                if body.len() < 140 { return Err(format!("{path}: short sample datagram")); }
                let id = String::from_utf8_lossy(body[..128].split(|&b| b == 0).next().unwrap_or_default()).to_string(); // ends at the first NUL; bytes after it are leftovers
                let datatype = u16::from_le_bytes([body[128], body[129]]);
                let count = i32::from_le_bytes(body[136..140].try_into().map_err(|_| "short count")?) as usize;
                let sectors = (datatype >> 8) as usize;
                if datatype & 0xff != 8 || sectors == 0 { *not_read.entry(format!("{id}: sample type {} (only complex float32 is read)", datatype & 0xff)).or_insert(0) += 1; continue; }
                let data = body.get(140..140 + count * sectors * 8).ok_or_else(|| format!("{path}: {id}: fewer samples than stated"))?;
                let pulse = pulses.get(&id).ok_or_else(|| format!("{path}: samples of {id} before its parameters"))?.clone();
                let (ty, z_rx) = transceivers.get(&id).ok_or_else(|| format!("{path}: {id} is not in the configuration"))?.clone();
                let c = sound.ok_or_else(|| format!("{path}: no environment states the sound speed"))?;
                let filt = filters.get(&id).ok_or_else(|| format!("{path}: no filter for {id}"))?;
                let compress = pulse.form == 1;
                if compress && replicas.get(&id).is_none_or(|r| r.0 != pulse) { replicas.insert(id.clone(), (pulse.clone(), replica(&pulse, filt, base_rate(&ty)))); }
                let value = |s: usize, q: usize| -> C { let o = (s * sectors + q) * 8; (f32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]) as f64, f32::from_le_bytes([data[o + 4], data[o + 5], data[o + 6], data[o + 7]]) as f64) };
                // mean over the sectors first (the filter is linear), then the matched filter
                let mean: Vec<C> = (0..count).map(|s| { let t = (0..sectors).fold((0.0, 0.0), |m, q| { let v = value(s, q); if v.0.is_finite() && v.1.is_finite() { (m.0 + v.0, m.1 + v.1) } else { m } }); (t.0 / sectors as f64, t.1 / sectors as f64) }).collect();
                let out: Vec<C> = match replicas.get(&id).filter(|_| compress) {
                    Some((_, r)) => {
                        let norm: f64 = r.iter().map(|v| v.0 * v.0 + v.1 * v.1).sum();
                        (0..count).map(|k| { let mut m = (0.0, 0.0); for (j, h) in r.iter().enumerate() { let Some(x) = mean.get(k + j) else { break }; m.0 += x.0 * h.0 + x.1 * h.1; m.1 += x.1 * h.0 - x.0 * h.1; } (m.0 / norm, m.1 / norm) }).collect()
                    }
                    None => mean,
                };
                // electrical power into the transducer's 75 ohm from the voltage across the transceiver (Simrad complex-sample relation)
                let z_td = 75.0;
                let power = |v: C| sectors as f64 * (v.0 * v.0 + v.1 * v.1) / 8.0 * ((z_rx + z_td) / z_rx).powi(2) / z_td;
                // the transmit leakage lasts one pulse, and the matched filter spreads it over one more: the strongest echo is sought beyond both
                let first = (2.0 * pulse.tau / pulse.interval).ceil() as usize;
                let ch = channels.entry(id.clone()).or_insert_with(|| Channel { calibration: None, id: id.clone(), echoes: Vec::new(), pings: 0, samples_per_ping: count, sectors, frequency_hz: (pulse.f0, pulse.f1), pulse_s: pulse.tau, transmit_power_w: pulse.power, pulse_compressed: compress });
                ch.samples_per_ping = ch.samples_per_ping.max(count);
                if let Some((k, p)) = out.iter().enumerate().skip(first).map(|(k, &v)| (k, power(v))).max_by(|a, b| a.1.total_cmp(&b.1)).filter(|x| x.1 > 0.0) {
                    let t = k as f64 * pulse.interval;
                    let range = t * c / 2.0;
                    let tau_eff = replicas.get(&id).filter(|_| compress).and_then(|r| tau_effective(&r.1, pulse.interval));
                    let cal = cals.get(&id).filter(|k| k.psi_db.is_finite()).zip(temperature.zip(salinity)).zip(acidity).and_then(|((k, (te, sa)), ph)| calibrate(k, &pulse, tau_eff, c, (te, sa, depth.unwrap_or(0.0), ph), range, 10.0 * p.log10()));
                    ch.echoes.push(Echo { ping: ch.pings, time_s, range_m: range, travel_ms: t * 1000.0, power_db: 10.0 * p.log10(), phase_rad: out[k].1.atan2(out[k].0), sv_db: cal.as_ref().map(|x| x.0), ts_db: cal.as_ref().map(|x| x.1) });
                    if ch.calibration.is_none() { ch.calibration = cal.map(|x| x.2); }
                }
                ch.pings += 1;
            }
            _ => {}
        }
    }
    if channels.is_empty() { return Err(format!("{path}: no readable sample datagram{}", not_read.keys().next().map(|k| format!(" ({k})")).unwrap_or_default())); }
    Ok(Recording { channels: channels.into_values().collect(), sound_speed_ms: sound.ok_or("no sound speed")?, temperature_c: temperature, salinity, datagrams, not_read: not_read.into_iter().map(|(k, n)| format!("{k}: {n} datagrams")).collect() })
}
