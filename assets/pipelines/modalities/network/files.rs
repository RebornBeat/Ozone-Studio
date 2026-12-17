//! Native readers for Nmap XML, NetFlow v5 / v9 / IPFIX export streams, Zeek `conn.log` and `ip neigh` output. Only what a record states is
//! returned; records that cannot be decoded are counted and named in `notes`.

#[derive(Debug, Clone, Default)]
pub struct Port { pub port: u16, pub protocol: String, /** the state the file states (nmap: open, closed, filtered, unfiltered, open|filtered, closed|filtered); None when the <port> states none: never a made-up word */ pub state: Option<String>, pub service: Option<String>, pub version: Option<String>, pub banner: Option<String> }
#[derive(Debug, Clone, Default)]
pub struct Host { pub addresses: Vec<String>, pub mac: Option<String>, pub name: Option<String>, pub status: Option<String>, pub ports: Vec<Port> }
#[derive(Debug, Clone, Default)]
pub struct Flow { pub src: String, pub dst: String, pub src_port: Option<u16>, pub dst_port: Option<u16>, pub protocol: u8, pub bytes: u64, pub packets: u64, pub start: f64, pub end: f64 }
#[derive(Debug, Clone, Default)]
pub struct Found { pub kind: &'static str, pub hosts: Vec<Host>, pub flows: Vec<Flow>, pub notes: Vec<String> }

pub fn nmap(path: &str) -> Result<Found, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let root = crate::xml::parse_xml(&text).map_err(|e| format!("{path}: {e}"))?;
    if root.name != "nmaprun" { return Err(format!("{path}: root element is <{}>, not <nmaprun>", root.name)); }
    let mut out = Found { kind: "Nmap XML", ..Default::default() };
    for h in root.all("host") {
        let mut host = Host { status: h.child("status").and_then(|s| s.attr("state")).map(String::from), ..Default::default() };
        for a in h.all("address") {
            match (a.attr("addrtype"), a.attr("addr")) { (Some("mac"), Some(v)) => host.mac = Some(v.to_string()), (_, Some(v)) => host.addresses.push(v.to_string()), _ => {} }
        }
        host.name = h.child("hostnames").and_then(|n| n.child("hostname")).and_then(|n| n.attr("name")).map(String::from);
        if let Some(ports) = h.child("ports") {
            for p in ports.all("port") {
                let Some(port) = p.attr("portid").and_then(|v| v.parse().ok()) else { continue };
                let service = p.child("service");
                let version = service.map(|s| ["product", "version"].iter().filter_map(|k| s.attr(k)).collect::<Vec<_>>().join(" ")).filter(|v| !v.is_empty());
                host.ports.push(Port { port, protocol: p.attr("protocol").unwrap_or("tcp").to_string(), state: p.child("state").and_then(|s| s.attr("state")).map(String::from),
                    service: service.and_then(|s| s.attr("name")).map(String::from), version, banner: p.all("script").find(|s| s.attr("id") == Some("banner")).and_then(|s| s.attr("output")).map(String::from) });
            }
        }
        if host.addresses.is_empty() { out.notes.push("a <host> states no address: not listed".to_string()); } else { out.hosts.push(host); }
    }
    out.notes.push(format!("{} host element(s) with an address", out.hosts.len()));
    Ok(out)
}

fn be(b: &[u8]) -> u64 { b.iter().fold(0u64, |a, &x| (a << 8) | x as u64) }

/// NetFlow v5 packets, or v9 / IPFIX messages with their templates, concatenated as exported.
pub fn netflow(path: &str) -> Result<Found, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let mut out = Found { kind: "NetFlow", ..Default::default() };
    let mut templates: std::collections::BTreeMap<(u64, u64), Vec<(u16, usize)>> = Default::default();   // (source, id) → (field, length)
    let (mut at, mut without_template) = (0usize, 0u64);
    let short = || format!("{path}: truncated export packet");
    while at + 4 <= b.len() {
        let version = be(&b[at..at + 2]);
        match version {
            5 => {
                let count = be(&b[at + 2..at + 4]) as usize;
                let header = b.get(at..at + 24).ok_or_else(short)?;
                let (uptime, secs, nanos) = (be(&header[4..8]) as f64, be(&header[8..12]) as f64, be(&header[12..16]) as f64);
                let boot = secs + nanos / 1e9 - uptime / 1000.0;
                for k in 0..count {
                    let r = b.get(at + 24 + k * 48..at + 72 + k * 48).ok_or_else(short)?;
                    out.flows.push(Flow { src: std::net::Ipv4Addr::new(r[0], r[1], r[2], r[3]).to_string(), dst: std::net::Ipv4Addr::new(r[4], r[5], r[6], r[7]).to_string(),
                        packets: be(&r[16..20]), bytes: be(&r[20..24]), start: boot + be(&r[24..28]) as f64 / 1000.0, end: boot + be(&r[28..32]) as f64 / 1000.0,
                        src_port: Some(be(&r[32..34]) as u16), dst_port: Some(be(&r[34..36]) as u16), protocol: r[38] });
                }
                at += 24 + count * 48;
            }
            9 | 10 => {
                let head = if version == 9 { 20 } else { 16 };
                let h = b.get(at..at + head).ok_or_else(short)?;
                let (source, export_time, uptime) = if version == 9 { (be(&h[16..20]), be(&h[8..12]) as f64, be(&h[4..8]) as f64) } else { (be(&h[12..16]), be(&h[4..8]) as f64, 0.0) };
                let boot = export_time - uptime / 1000.0;
                // IPFIX states its length; a v9 packet states a record count, so its sets run to the next version-9 header
                let mut p = at + head;
                let end = if version == 10 { at + be(&h[2..4]) as usize } else { b.len() };
                if end > b.len() || end < p { return Err(short()); }
                while p + 4 <= end {
                    let (set, len) = (be(&b[p..p + 2]), be(&b[p + 2..p + 4]) as usize);
                    if version == 9 && set == 9 && len >= 20 { break; }
                    if len < 4 || p + len > end { return Err(format!("{path}: a set of length {len} does not fit")); }
                    let body = &b[p + 4..p + len];
                    let template_set = if version == 9 { set == 0 } else { set == 2 };
                    if template_set {
                        let mut q = 0;
                        while q + 4 <= body.len() {
                            let (id, n) = (be(&body[q..q + 2]), be(&body[q + 2..q + 4]) as usize);
                            q += 4;
                            if id < 256 { break; }
                            let mut fields = Vec::with_capacity(n);
                            for _ in 0..n {
                                let f = body.get(q..q + 4).ok_or_else(short)?;
                                let (mut kind, length) = (be(&f[..2]) as u16, be(&f[2..4]) as usize);
                                q += 4;
                                if version == 10 && kind & 0x8000 != 0 { q += 4; kind = 0; }   // enterprise field: its length is used, its value not
                                fields.push((kind, length));
                            }
                            templates.insert((source, id), fields);
                        }
                    } else if set >= 256 {
                        match templates.get(&(source, set)) {
                            None => without_template += 1,
                            Some(fields) => {
                                let minimum: usize = fields.iter().map(|f| if f.1 == 65535 { 1 } else { f.1 }).sum();
                                let mut q = 0;
                                while minimum > 0 && q + minimum <= body.len() {
                                    let mut flow = Flow::default();
                                    let (mut first_ms, mut last_ms) = (None, None);
                                    for &(kind, mut length) in fields {
                                        if length == 65535 {
                                            length = *body.get(q).ok_or_else(short)? as usize; q += 1;
                                            if length == 255 { length = be(body.get(q..q + 2).ok_or_else(short)?) as usize; q += 2; }
                                        }
                                        let v = body.get(q..q + length).ok_or_else(short)?;
                                        q += length;
                                        match (kind, length) {
                                            (8, 4) => flow.src = std::net::Ipv4Addr::new(v[0], v[1], v[2], v[3]).to_string(),
                                            (12, 4) => flow.dst = std::net::Ipv4Addr::new(v[0], v[1], v[2], v[3]).to_string(),
                                            (27, 16) => flow.src = std::net::Ipv6Addr::from(<[u8; 16]>::try_from(v).map_err(|_| short())?).to_string(),
                                            (28, 16) => flow.dst = std::net::Ipv6Addr::from(<[u8; 16]>::try_from(v).map_err(|_| short())?).to_string(),
                                            (7, _) => flow.src_port = Some(be(v) as u16),
                                            (11, _) => flow.dst_port = Some(be(v) as u16),
                                            (4, _) => flow.protocol = be(v) as u8,
                                            (1, _) => flow.bytes = be(v),
                                            (2, _) => flow.packets = be(v),
                                            (22, _) => first_ms = Some(boot + be(v) as f64 / 1000.0),
                                            (21, _) => last_ms = Some(boot + be(v) as f64 / 1000.0),
                                            (152, _) => first_ms = Some(be(v) as f64 / 1000.0),
                                            (153, _) => last_ms = Some(be(v) as f64 / 1000.0),
                                            (150, _) => first_ms = Some(be(v) as f64),
                                            (151, _) => last_ms = Some(be(v) as f64),
                                            _ => {}
                                        }
                                    }
                                    (flow.start, flow.end) = (first_ms.unwrap_or(0.0), last_ms.unwrap_or(0.0));
                                    if !flow.src.is_empty() && !flow.dst.is_empty() { out.flows.push(flow); }
                                }
                            }
                        }
                    }
                    p += len;
                }
                at = if version == 10 { end } else { p };
            }
            v => return Err(format!("{path}: export version {v} at byte {at} is not NetFlow v5 / v9 or IPFIX")),
        }
    }
    if without_template > 0 { out.notes.push(format!("{without_template} data set(s) arrived before their template and are not decoded")); }
    out.notes.push(format!("{} flow records", out.flows.len()));
    if out.flows.is_empty() { return Err(format!("{path}: no flow record could be decoded")); }
    Ok(out)
}

/// Zeek `conn.log` (tab separated, `#fields` header). A directory is searched for `conn.log`; other logs there are not read.
pub fn zeek(path: &str) -> Result<Found, String> {
    let file = if std::path::Path::new(path).is_dir() { format!("{}/conn.log", path.trim_end_matches('/')) } else { path.to_string() };
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
    let mut fields: Vec<&str> = Vec::new();
    let mut out = Found { kind: "Zeek conn.log", ..Default::default() };
    for (n, line) in text.lines().enumerate() {
        if let Some(f) = line.strip_prefix("#fields\t") { fields = f.split('\t').collect(); continue; }
        if line.starts_with('#') || line.is_empty() { continue; }
        let cells: Vec<&str> = line.split('\t').collect();
        if fields.is_empty() || cells.len() != fields.len() { return Err(format!("{file}: line {} does not match the #fields header", n + 1)); }
        let get = |k: &str| fields.iter().position(|f| *f == k).map(|i| cells[i]).filter(|v| *v != "-" && *v != "(empty)");
        let number = |k: &str| get(k).and_then(|v| v.parse::<f64>().ok());
        let (Some(src), Some(dst)) = (get("id.orig_h"), get("id.resp_h")) else { return Err(format!("{file}: line {} states no endpoints", n + 1)) };
        let start = number("ts").unwrap_or(0.0);
        out.flows.push(Flow { src: src.to_string(), dst: dst.to_string(), src_port: number("id.orig_p").map(|v| v as u16), dst_port: number("id.resp_p").map(|v| v as u16),
            protocol: match get("proto") { Some("udp") => 17, Some("icmp") => 1, _ => 6 },
            bytes: (number("orig_bytes").unwrap_or(0.0) + number("resp_bytes").unwrap_or(0.0)) as u64, packets: (number("orig_pkts").unwrap_or(0.0) + number("resp_pkts").unwrap_or(0.0)) as u64,
            start, end: start + number("duration").unwrap_or(0.0) });
    }
    if out.flows.is_empty() { return Err(format!("{file}: no connection row")); }
    out.notes.push(format!("{} connections", out.flows.len()));
    Ok(out)
}

/// `ip neigh` / `ip -6 neigh`: `ADDR dev IF [lladdr MAC] [router] STATE`.
pub fn ip_neigh(path: &str) -> Result<Found, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut out = Found { kind: "ip neigh", ..Default::default() };
    for (n, line) in text.lines().enumerate() {
        let t: Vec<&str> = line.split_whitespace().collect();
        if t.is_empty() { continue; }
        if t[0].parse::<std::net::IpAddr>().is_err() { out.notes.push(format!("line {} does not start with an address: {line}", n + 1)); continue; }
        let after = |k: &str| t.iter().position(|w| *w == k).and_then(|i| t.get(i + 1)).map(|v| v.to_string());
        out.hosts.push(Host { addresses: vec![t[0].to_string()], mac: after("lladdr"), status: t.last().filter(|_| t.len() > 1).map(|v| v.to_string()), ..Default::default() });
    }
    if out.hosts.is_empty() { return Err(format!("{path}: no neighbour row")); }
    Ok(out)
}
