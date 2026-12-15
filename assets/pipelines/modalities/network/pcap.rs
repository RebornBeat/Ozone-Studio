//! NATIVE PACKET-CAPTURE READER (written 2026-12-03; compiled and tested; checked on public sample files 2026-12-14): classic pcap (µs / ns, either byte order) and pcapng (enhanced packet blocks).
//! Ethernet (with VLAN tags), raw IP, Linux cooked and BSD null link types; IPv4 / IPv6; TCP, UDP, SCTP, DCCP, ICMP. A FLOW is one direction of (source, destination, ports,
//! protocol); `idle_timeout` splits it. Bytes are the ORIGINAL packet lengths. Nothing about applications, encryption or paths is inferred (a capture states no hops).
//! Packets that cannot be used are COUNTED by reason, never dropped silently.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

#[derive(Debug, Clone, PartialEq)]
pub struct Flow { pub src: IpAddr, pub dst: IpAddr, pub src_port: Option<u16>, pub dst_port: Option<u16>, pub protocol: u8, pub packets: u64, pub bytes: u64, pub start: f64, pub end: f64, pub tcp_flags: u8 }

#[derive(Debug, Default)]
pub struct Capture { /// every Ethernet source address each IP was seen sending from
    pub macs: BTreeMap<IpAddr, std::collections::BTreeSet<[u8; 6]>>, /// per flow index, the application protocol its own payload shows
    pub applications: BTreeMap<usize, &'static str>, /// (outer source, outer destination, tunnel kind, inner source, inner destination) → packets
    pub encapsulated: BTreeMap<(IpAddr, IpAddr, &'static str, IpAddr, IpAddr), u64>, pub flows: Vec<Flow>, pub packets: u64, pub bytes: u64, pub first: Option<f64>, pub last: Option<f64>, pub unused: BTreeMap<String, u64> }

struct Packet<'a> { time: f64, link: u32, data: &'a [u8], original: u64 }

fn u16be(b: &[u8], i: usize) -> Option<u16> { Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?])) }
fn u32at(b: &[u8], i: usize, le: bool) -> Option<u32> { let a: [u8; 4] = b.get(i..i + 4)?.try_into().ok()?; Some(if le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) }) }
fn u16at(b: &[u8], i: usize, le: bool) -> Option<u16> { let a: [u8; 2] = b.get(i..i + 2)?.try_into().ok()?; Some(if le { u16::from_le_bytes(a) } else { u16::from_be_bytes(a) }) }

/// The inner frame of a tunnel: (tunnel kind, (link type for `network_layer`, bytes)). GRE carrying IPv4 / IPv6 / Ethernet, IP-in-IP (4), IPv6-in-IP (41), VXLAN (UDP 4789).
fn inner_packet<'a>(protocol: u8, t: &'a [u8]) -> Option<(&'static str, (u32, &'a [u8]))> {
    match protocol {
        4 => Some(("ipip", (101, t))),
        41 => Some(("ipv6-in-ip", (101, t))),
        47 => {
            let flags = *t.first()?;
            if flags & 0x40 != 0 { return None; } // routing present: obsolete form, not read
            let at = 4 + if flags & 0x80 != 0 { 4 } else { 0 } + if flags & 0x20 != 0 { 4 } else { 0 } + if flags & 0x10 != 0 { 4 } else { 0 };
            let kind = u16be(t, 2)?;
            match kind {
                0x0800 | 0x86dd => Some(("gre", (101, t.get(at..)?))),
                0x6558 => Some(("gre-ethernet", (1, t.get(at..)?))),
                _ => None,
            }
        }
        17 if u16be(t, 2) == Some(4789) => Some(("vxlan", (1, t.get(16..)?))),
        _ => None,
    }
}

/// (source, destination, protocol, transport header if this packet carries its start)
fn network_layer<'a>(link: u32, d: &'a [u8]) -> Result<(IpAddr, IpAddr, u8, Option<&'a [u8]>), String> {
    let ip: &[u8] = match link {
        1 => {
            let mut at = 12;
            let mut ethertype = u16be(d, at).ok_or("short frame")?;
            while ethertype == 0x8100 || ethertype == 0x88a8 { at += 4; ethertype = u16be(d, at).ok_or("short frame")?; }
            if ethertype != 0x0800 && ethertype != 0x86dd { return Err(format!("ethertype 0x{ethertype:04x} is not IP")); }
            d.get(at + 2..).ok_or("short frame")?
        }
        101 | 228 | 229 => d,
        113 => {
            let proto = u16be(d, 14).ok_or("short frame")?;
            if proto != 0x0800 && proto != 0x86dd { return Err(format!("cooked protocol 0x{proto:04x} is not IP")); }
            d.get(16..).ok_or("short frame")?
        }
        0 => d.get(4..).ok_or("short frame")?,
        other => return Err(format!("link type {other} is not read")),
    };
    match ip.first().map(|b| b >> 4) {
        Some(4) => {
            let header = (ip[0] & 0x0f) as usize * 4;
            if header < 20 || ip.len() < header { return Err("short IPv4 header".to_string()); }
            let src = Ipv4Addr::new(ip[12], ip[13], ip[14], ip[15]);
            let dst = Ipv4Addr::new(ip[16], ip[17], ip[18], ip[19]);
            let later_fragment = u16be(ip, 6).map_or(false, |f| f & 0x1fff != 0);
            Ok((src.into(), dst.into(), ip[9], (!later_fragment).then(|| &ip[header..])))
        }
        Some(6) => {
            if ip.len() < 40 { return Err("short IPv6 header".to_string()); }
            let addr = |at: usize| -> IpAddr { let mut a = [0u8; 16]; a.copy_from_slice(&ip[at..at + 16]); Ipv6Addr::from(a).into() };
            let mut next = ip[6];
            let mut at = 40;
            let mut later_fragment = false;
            loop {
                match next {
                    0 | 43 | 60 => { let h = ip.get(at..at + 2).ok_or("short IPv6 extension")?; next = h[0]; at += (h[1] as usize + 1) * 8; }
                    44 => { let h = ip.get(at..at + 8).ok_or("short IPv6 fragment header")?; next = h[0]; later_fragment = u16::from_be_bytes([h[2], h[3]]) >> 3 != 0; at += 8; }
                    _ => break,
                }
            }
            Ok((addr(8), addr(24), next, if later_fragment { None } else { ip.get(at..) }))
        }
        _ => Err("not an IP packet".to_string()),
    }
}

fn pcap_packets<'a>(b: &'a [u8], unused: &mut BTreeMap<String, u64>) -> Result<Vec<Packet<'a>>, String> {
    let magic = u32at(b, 0, true).ok_or("file too short")?;
    let (le, nanos) = match magic { 0xa1b2c3d4 => (true, false), 0xa1b23c4d => (true, true), 0xd4c3b2a1 => (false, false), 0x4d3cb2a1 => (false, true), _ => return Err("not a pcap or pcapng file".to_string()) };
    let link = u32at(b, 20, le).ok_or("short pcap header")? & 0xffff;
    let mut out = Vec::new();
    let mut at = 24;
    while at + 16 <= b.len() {
        let (sec, frac, included, original) = match (u32at(b, at, le), u32at(b, at + 4, le), u32at(b, at + 8, le), u32at(b, at + 12, le)) { (Some(a), Some(c), Some(d), Some(e)) => (a, c, d as usize, e), _ => break };
        let Some(data) = b.get(at + 16..at + 16 + included) else { *unused.entry("truncated record at the end of the file".to_string()).or_insert(0) += 1; break };
        out.push(Packet { time: sec as f64 + frac as f64 / if nanos { 1e9 } else { 1e6 }, link, data, original: original as u64 });
        at += 16 + included;
    }
    Ok(out)
}

fn pcapng_packets<'a>(b: &'a [u8], unused: &mut BTreeMap<String, u64>) -> Result<Vec<Packet<'a>>, String> {
    let mut out = Vec::new();
    let mut le = true;
    let mut interfaces: Vec<(u32, f64)> = Vec::new(); // (link type, seconds per timestamp unit)
    let mut at = 0;
    while at + 12 <= b.len() {
        // a section header states the byte order of everything after it
        if u32at(b, at, true) == Some(0x0a0d0d0a) {
            le = match u32at(b, at + 8, true) { Some(0x1a2b3c4d) => true, Some(0x4d3c2b1a) => false, _ => return Err("bad pcapng byte-order magic".to_string()) };
            interfaces.clear();
        }
        let (Some(kind), Some(length)) = (u32at(b, at, le), u32at(b, at + 4, le)) else { break };
        let length = length as usize;
        if length < 12 || length % 4 != 0 { return Err(format!("bad pcapng block length {length} at byte {at}")); }
        let Some(body) = b.get(at + 8..at + length - 4) else { *unused.entry("truncated block at the end of the file".to_string()).or_insert(0) += 1; break };
        match kind {
            1 => {
                let link = u16at(body, 0, le).ok_or("short interface block")? as u32;
                let mut unit = 1e-6;
                let mut o = 8;
                while let (Some(code), Some(len)) = (u16at(body, o, le), u16at(body, o + 2, le)) {
                    if code == 0 { break; }
                    if code == 9 && len >= 1 { if let Some(&r) = body.get(o + 4) { unit = if r & 0x80 == 0 { 10f64.powi(-(r as i32)) } else { 2f64.powi(-((r & 0x7f) as i32)) }; } }
                    o += 4 + (len as usize + 3) / 4 * 4;
                }
                interfaces.push((link, unit));
            }
            6 => {
                let (Some(iface), Some(high), Some(low), Some(captured), Some(original)) = (u32at(body, 0, le), u32at(body, 4, le), u32at(body, 8, le), u32at(body, 12, le), u32at(body, 16, le)) else { return Err("short enhanced packet block".to_string()) };
                match (interfaces.get(iface as usize), body.get(20..20 + captured as usize)) {
                    (Some(&(link, unit)), Some(data)) => out.push(Packet { time: (((high as u64) << 32) | low as u64) as f64 * unit, link, data, original: original as u64 }),
                    _ => *unused.entry("packet block naming an unknown interface or longer than its block".to_string()).or_insert(0) += 1,
                }
            }
            2 | 3 => *unused.entry("simple / obsolete packet block (no usable timestamp)".to_string()).or_insert(0) += 1,
            _ => {}
        }
        at += length;
    }
    Ok(out)
}

/// `idle_timeout_s` = 0 keeps one flow per key; `ports` = false reads to the IP level only.
/// The application protocol a transport payload itself shows, by its wire format (never by port number): HTTP request / status line, SSH
/// banner, TLS record carrying a handshake, DNS message whose question section parses to the end.
fn payload_protocol(protocol: u8, t: &[u8]) -> Option<&'static str> {
    let data = match protocol { 6 => t.get((t.get(12)? >> 4) as usize * 4..)?, 17 => t.get(8..)?, _ => return None };
    if data.is_empty() { return None; }
    if protocol == 6 {
        if data.starts_with(b"SSH-") { return Some("SSH"); }
        if data.starts_with(b"HTTP/1.") || [b"GET ".as_slice(), b"POST ", b"HEAD ", b"PUT ", b"DELETE ", b"OPTIONS "].iter().any(|m| data.starts_with(m)) { return Some("HTTP"); }
        if data.len() > 5 && data[0] == 0x16 && data[1] == 0x03 && matches!(data[5], 1 | 2) { return Some("TLS"); }
        return None;
    }
    // DNS: header, then `qdcount` names (length-prefixed labels) each with type and class
    if data.len() < 17 { return None; }
    let (flags, questions) = (u16be(data, 2)?, u16be(data, 4)?);
    if questions == 0 || questions > 4 || (flags >> 11) & 0xf > 2 || (flags & 0x0040) != 0 { return None; }
    let mut at = 12;
    for _ in 0..questions {
        loop { let n = *data.get(at)? as usize; at += 1; if n == 0 { break; } if n > 63 { return None; } if !data.get(at..at + n)?.iter().all(|c| c.is_ascii_graphic()) { return None; } at += n; }
        if !matches!(u16be(data, at + 2)? & 0x7fff, 1 | 3 | 255) { return None; }
        at += 4;
    }
    Some("DNS")
}

pub fn read(bytes: &[u8], idle_timeout_s: u32, ports: bool) -> Result<Capture, String> {
    let mut cap = Capture::default();
    let mut unused = BTreeMap::new();
    let packets = if bytes.starts_with(&[0x0a, 0x0d, 0x0d, 0x0a]) { pcapng_packets(bytes, &mut unused)? } else { pcap_packets(bytes, &mut unused)? };
    let mut open: BTreeMap<(IpAddr, IpAddr, Option<u16>, Option<u16>, u8), usize> = BTreeMap::new();
    for p in packets {
        let (src, dst, protocol, transport) = match network_layer(p.link, p.data) { Ok(v) => v, Err(e) => { *unused.entry(e).or_insert(0) += 1; continue; } };
        // ENCAPSULATION (2026-12-03): an inner IP packet carried by GRE, IP-in-IP, IPv6-in-IP or VXLAN is recorded against its outer address pair
        if let Some((kind, inner)) = transport.and_then(|t| inner_packet(protocol, t)) {
            if let Ok((inner_src, inner_dst, _, _)) = network_layer(inner.0, inner.1) {
                *cap.encapsulated.entry((src, dst, kind, inner_src, inner_dst)).or_insert(0) += 1;
            }
        }
        if !matches!(protocol, 6 | 17 | 132 | 33 | 1 | 58) { *unused.entry(format!("IP protocol {protocol} is not in the flow vocabulary")).or_insert(0) += 1; continue; }
        let has_ports = ports && matches!(protocol, 6 | 17 | 132 | 33);
        let (src_port, dst_port) = match transport.filter(|_| has_ports) { Some(t) => (u16be(t, 0), u16be(t, 2)), None => (None, None) };
        let flags = if protocol == 6 { transport.and_then(|t| t.get(13).copied()).unwrap_or(0) } else { 0 };
        if p.link == 1 { if let Some(m) = p.data.get(6..12).and_then(|m| <[u8; 6]>::try_from(m).ok()) { cap.macs.entry(src).or_default().insert(m); } }
        cap.packets += 1;
        cap.bytes += p.original;
        cap.first = Some(cap.first.map_or(p.time, |f| f.min(p.time)));
        cap.last = Some(cap.last.map_or(p.time, |l| l.max(p.time)));
        let key = (src, dst, src_port, dst_port, protocol);
        let current = open.get(&key).copied().filter(|&i| idle_timeout_s == 0 || p.time - cap.flows[i].end <= idle_timeout_s as f64);
        match current {
            Some(i) => {
                let f = &mut cap.flows[i];
                f.packets += 1;
                f.bytes += p.original;
                f.start = f.start.min(p.time);
                f.end = f.end.max(p.time);
                f.tcp_flags |= flags;
                if let Some(a) = transport.and_then(|t| payload_protocol(protocol, t)) { cap.applications.entry(i).or_insert(a); }
            }
            None => {
                if let Some(a) = transport.and_then(|t| payload_protocol(protocol, t)) { cap.applications.insert(cap.flows.len(), a); }
                open.insert(key, cap.flows.len());
                cap.flows.push(Flow { src, dst, src_port, dst_port, protocol, packets: 1, bytes: p.original, start: p.time, end: p.time, tcp_flags: flags });
            }
        }
    }
    cap.unused = unused;
    if cap.packets == 0 { return Err(format!("no IP packet could be read ({:?})", cap.unused)); }
    Ok(cap)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(flags: u8) -> Vec<u8> {
        let mut f = vec![0u8; 12];
        f.extend([0x08, 0x00]);
        f.extend([0x45, 0, 0, 40, 0, 0, 0, 0, 64, 6, 0, 0, 10, 0, 0, 1, 192, 0, 2, 9]);
        f.extend([0xc0, 0x00, 0x01, 0xbb, 0, 0, 0, 0, 0, 0, 0, 0, 0x50, flags, 0, 0, 0, 0, 0, 0]);
        f
    }

    fn file(times: &[u32]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(0xa1b2c3d4u32.to_le_bytes());
        b.extend([2, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        b.extend(65535u32.to_le_bytes());
        b.extend(1u32.to_le_bytes());
        for (i, t) in times.iter().enumerate() {
            let f = frame(if i == 0 { 0x02 } else { 0x10 });
            for v in [*t, 0, f.len() as u32, 1000] { b.extend(v.to_le_bytes()); }
            b.extend(f);
        }
        b
    }

    #[test]
    fn flows_flags_and_the_idle_timeout() {
        let c = read(&file(&[100, 101, 500]), 60, true).unwrap();
        assert_eq!(c.flows.len(), 2);
        let f = &c.flows[0];
        assert_eq!((f.src.to_string(), f.dst.to_string(), f.src_port, f.dst_port, f.protocol), ("10.0.0.1".to_string(), "192.0.2.9".to_string(), Some(49152), Some(443), 6));
        assert_eq!((f.packets, f.bytes, f.tcp_flags), (2, 2000, 0x12));
        assert_eq!(read(&file(&[100, 500]), 0, true).unwrap().flows.len(), 1);
        assert_eq!(read(&file(&[100]), 0, false).unwrap().flows[0].src_port, None);
        assert!(read(b"not a capture file at all......", 0, true).is_err());
    }
}

#[cfg(test)]
mod tunnel_tests {
    use super::*;
    #[test]
    fn an_ip_in_ip_inner_pair_is_found() {
        let mut inner = vec![0x45u8, 0, 0, 20, 0, 0, 0, 0, 64, 6, 0, 0, 10, 1, 0, 1, 10, 1, 0, 2];
        let (kind, (link, bytes)) = inner_packet(4, &inner).unwrap();
        assert_eq!((kind, link), ("ipip", 101));
        let (s, d, _, _) = network_layer(link, bytes).unwrap();
        assert_eq!((s.to_string(), d.to_string()), ("10.1.0.1".to_string(), "10.1.0.2".to_string()));
        inner.clear();
        assert!(inner_packet(47, &inner).is_none());
    }
}
