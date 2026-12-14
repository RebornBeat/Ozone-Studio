//! Native Simrad EK80 `.raw` reader (datagrams XML0 / FIL1 / RAW3). Complex samples are pulse-compressed against the transmit replica (the
//! tapered chirp of each ping's Parameter datagram, passed through the file's own two filter stages) and turned into received electrical
//! power. Absolute Sv / target strength need the gain calibration and absorption and are NOT computed: absent, not approximated.
//! Read datagram by datagram: memory does not grow with the file.

use std::collections::BTreeMap;
use std::io::Read;

/// Receiver sampling rate before the filters, by transceiver type (Simrad hardware; not stored in every file).
fn base_rate(transceiver: &str) -> f64 {
    match transceiver.to_ascii_uppercase().as_str() { "GPT" => 500_000.0, "SBT" => 50_000.0, "WBT HP" => 187_500.0, "WBT LF" => 93_750.0, _ => 1_500_000.0 }
}

type C = (f64, f64);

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

pub struct Echo { pub ping: u32, pub time_s: f64, pub range_m: f64, pub travel_ms: f64, pub power_db: f64, pub phase_rad: f64 }
pub struct Channel { pub id: String, pub echoes: Vec<Echo>, pub pings: u32, pub samples_per_ping: usize, pub sectors: usize, pub frequency_hz: (f64, f64), pub pulse_s: f64, pub transmit_power_w: f64, pub pulse_compressed: bool }
pub struct Recording { pub channels: Vec<Channel>, pub sound_speed_ms: f64, pub temperature_c: Option<f64>, pub salinity: Option<f64>, pub datagrams: BTreeMap<String, u64>, pub not_read: Vec<String> }

pub fn read(path: &str) -> Result<Recording, String> {
    let mut file = std::io::BufReader::new(std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?);
    let (mut transceivers, mut pulses, mut filters) = (BTreeMap::<String, (String, f64)>::new(), BTreeMap::<String, Pulse>::new(), BTreeMap::<String, Filters>::new());
    let mut replicas: BTreeMap<String, (Pulse, Vec<C>)> = BTreeMap::new();
    let mut channels: BTreeMap<String, Channel> = BTreeMap::new();
    let (mut sound, mut temperature, mut salinity) = (None, None, None);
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
                let ch = channels.entry(id.clone()).or_insert_with(|| Channel { id: id.clone(), echoes: Vec::new(), pings: 0, samples_per_ping: count, sectors, frequency_hz: (pulse.f0, pulse.f1), pulse_s: pulse.tau, transmit_power_w: pulse.power, pulse_compressed: compress });
                ch.samples_per_ping = ch.samples_per_ping.max(count);
                if let Some((k, p)) = out.iter().enumerate().skip(first).map(|(k, &v)| (k, power(v))).max_by(|a, b| a.1.total_cmp(&b.1)).filter(|x| x.1 > 0.0) {
                    let t = k as f64 * pulse.interval;
                    ch.echoes.push(Echo { ping: ch.pings, time_s, range_m: t * c / 2.0, travel_ms: t * 1000.0, power_db: 10.0 * p.log10(), phase_rad: out[k].1.atan2(out[k].0) });
                }
                ch.pings += 1;
            }
            _ => {}
        }
    }
    if channels.is_empty() { return Err(format!("{path}: no readable sample datagram{}", not_read.keys().next().map(|k| format!(" ({k})")).unwrap_or_default())); }
    Ok(Recording { channels: channels.into_values().collect(), sound_speed_ms: sound.ok_or("no sound speed")?, temperature_c: temperature, salinity, datagrams, not_read: not_read.into_iter().map(|(k, n)| format!("{k}: {n} datagrams")).collect() })
}
