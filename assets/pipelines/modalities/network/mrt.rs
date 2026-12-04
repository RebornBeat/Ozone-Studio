//! NATIVE MRT READER (RFC 6396; written 2026-12-03; EDITED, not compiled, not tested): routing-table dumps — `TABLE_DUMP_V2` (peer index + IPv4 / IPv6 unicast RIB) and the older
//! `TABLE_DUMP`. Per (peer, prefix): the AS path (AS_PATH attribute) and next hop (NEXT_HOP, or the next hop of MP_REACH_NLRI). Message records (`BGP4MP`), add-path and other
//! record types are COUNTED and listed, not decoded. Rows have the same shape as the `bgpdump -m` reader.
use crate::netconf::{Advert, Unread};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

fn u16_at(b: &[u8], i: usize) -> Option<u16> { Some(u16::from_be_bytes(b.get(i..i + 2)?.try_into().ok()?)) }
fn u32_at(b: &[u8], i: usize) -> Option<u32> { Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?)) }
fn ip4(b: &[u8]) -> Option<IpAddr> { let a: [u8; 4] = b.try_into().ok()?; Some(Ipv4Addr::from(a).into()) }
fn ip6(b: &[u8]) -> Option<IpAddr> { let a: [u8; 16] = b.try_into().ok()?; Some(Ipv6Addr::from(a).into()) }
fn address(b: &[u8]) -> Option<IpAddr> { match b.len() { 4 => ip4(b), 16 => ip6(b), _ => None } }

/// (AS path as text, next hop) from a BGP path-attribute block. `as_size` = bytes per AS number; `v2` = the TABLE_DUMP_V2 form of MP_REACH (next hop only).
fn attributes(a: &[u8], as_size: usize, v2: bool) -> (String, Option<String>) {
    let (mut path, mut next_hop) = (String::new(), None);
    let mut at = 0;
    while at + 3 <= a.len() {
        let (flags, kind) = (a[at], a[at + 1]);
        let (len, head) = if flags & 0x10 != 0 { match u16_at(a, at + 2) { Some(l) => (l as usize, 4), None => break } } else { (a[at + 2] as usize, 3) };
        let Some(value) = a.get(at + head..at + head + len) else { break };
        match kind {
            2 => {
                let mut i = 0;
                let mut parts: Vec<String> = Vec::new();
                while i + 2 <= value.len() {
                    let (segment, count) = (value[i], value[i + 1] as usize);
                    i += 2;
                    let mut ases = Vec::new();
                    for _ in 0..count {
                        let n = if as_size == 4 { u32_at(value, i) } else { u16_at(value, i).map(u32::from) };
                        let Some(n) = n else { break };
                        ases.push(n.to_string());
                        i += as_size;
                    }
                    // a set is written in braces, as bgpdump does
                    if segment == 1 { parts.push(format!("{{{}}}", ases.join(","))); } else { parts.extend(ases); }
                }
                path = parts.join(" ");
            }
            3 => next_hop = ip4(value).map(|i| i.to_string()),
            14 => {
                let hop = if v2 { value.first().and_then(|&l| value.get(1..1 + l as usize)) } else { value.get(3).and_then(|&l| value.get(4..4 + l as usize)) };
                if let Some(h) = hop.and_then(|h| address(&h[..h.len().min(16)])) { next_hop = Some(h.to_string()); }
            }
            _ => {}
        }
        at += head + len;
    }
    (path, next_hop)
}

fn prefix_text(bytes: &[u8], bits: u8, v6: bool) -> Option<String> {
    let size = if v6 { 16 } else { 4 };
    if bytes.len() > size { return None; }
    let mut full = vec![0u8; size];
    full[..bytes.len()].copy_from_slice(bytes);
    address(&full).map(|a| format!("{a}/{bits}"))
}

pub fn read(data: &[u8]) -> Result<(Vec<Advert>, Unread), String> {
    let mut out = Vec::new();
    let mut unread = Unread::default();
    let mut peers: Vec<(String, u32)> = Vec::new();
    let mut skipped: std::collections::BTreeMap<(u16, u16), usize> = Default::default();
    let mut at = 0;
    let mut record = 0usize;
    while at + 12 <= data.len() {
        let (Some(kind), Some(subtype), Some(length)) = (u16_at(data, at + 4), u16_at(data, at + 6), u32_at(data, at + 8)) else { break };
        record += 1;
        let Some(body) = data.get(at + 12..at + 12 + length as usize) else { unread.rows.push((record, String::new(), "the last record is truncated".to_string())); break };
        at += 12 + length as usize;
        let parsed: Option<()> = (|| {
            match (kind, subtype) {
                (13, 1) => {
                    let name_len = u16_at(body, 4)? as usize;
                    let count = u16_at(body, 6 + name_len)?;
                    let mut i = 8 + name_len;
                    peers.clear();
                    for _ in 0..count {
                        let flags = *body.get(i)?;
                        i += 5;
                        let ip_len = if flags & 1 != 0 { 16 } else { 4 };
                        let ip = address(body.get(i..i + ip_len)?)?;
                        i += ip_len;
                        let asn = if flags & 2 != 0 { let a = u32_at(body, i)?; i += 4; a } else { let a = u16_at(body, i)? as u32; i += 2; a };
                        peers.push((ip.to_string(), asn));
                    }
                }
                (13, 2) | (13, 4) => {
                    let bits = *body.get(4)?;
                    let n = (bits as usize + 7) / 8;
                    let prefix = prefix_text(body.get(5..5 + n)?, bits, subtype == 4)?;
                    let count = u16_at(body, 5 + n)?;
                    let mut i = 7 + n;
                    for _ in 0..count {
                        let peer = u16_at(body, i)? as usize;
                        let len = u16_at(body, i + 6)? as usize;
                        let (as_path, next_hop) = attributes(body.get(i + 8..i + 8 + len)?, 4, true);
                        i += 8 + len;
                        match peers.get(peer) {
                            Some((ip, asn)) => out.push(Advert { peer: ip.clone(), peer_as: asn.to_string(), prefix: prefix.clone(), as_path, next_hop, withdrawn_later: false, line: record }),
                            None => unread.rows.push((record, prefix.clone(), format!("peer index {peer} is not in the peer table"))),
                        }
                    }
                }
                (12, 1) | (12, 2) => {
                    let v6 = subtype == 2;
                    let size = if v6 { 16 } else { 4 };
                    let prefix_bytes = body.get(4..4 + size)?;
                    let bits = *body.get(4 + size)?;
                    let prefix = prefix_text(prefix_bytes, bits, v6)?;
                    let i = 4 + size + 2 + 4; // length, status, originated time
                    let peer_ip = address(body.get(i..i + size)?)?;
                    let peer_as = u16_at(body, i + size)?;
                    let len = u16_at(body, i + size + 2)? as usize;
                    let (as_path, next_hop) = attributes(body.get(i + size + 4..i + size + 4 + len)?, 2, false);
                    out.push(Advert { peer: peer_ip.to_string(), peer_as: peer_as.to_string(), prefix, as_path, next_hop, withdrawn_later: false, line: record });
                }
                other => *skipped.entry(other).or_insert(0) += 1,
            }
            Some(())
        })();
        if parsed.is_none() { unread.rows.push((record, format!("type {kind}/{subtype}"), "the record is shorter than its fields".to_string())); }
    }
    for ((kind, subtype), count) in skipped { unread.rows.push((0, format!("type {kind}/{subtype}"), format!("{count} records of a type this reader does not decode"))); }
    if out.is_empty() { return Err(format!("no routing-table entry was read from {record} records")); }
    Ok((out, unread))
}

#[cfg(test)]
mod tests {
    fn record(kind: u16, subtype: u16, body: &[u8]) -> Vec<u8> {
        let mut r = vec![0u8; 4];
        r.extend(kind.to_be_bytes());
        r.extend(subtype.to_be_bytes());
        r.extend((body.len() as u32).to_be_bytes());
        r.extend(body);
        r
    }

    #[test]
    fn a_peer_table_and_one_ipv4_rib_entry() {
        // collector id, empty view name, one IPv4 peer with a 2-byte AS 65001
        let mut peers = vec![1, 2, 3, 4, 0, 0, 0, 1];
        peers.extend([0u8, 9, 9, 9, 9, 192, 0, 2, 1]);
        peers.extend(65001u16.to_be_bytes());
        // sequence, /24 prefix 203.0.113, one entry: peer 0, AS_PATH (65001 65002, 4-byte) and NEXT_HOP
        let mut attrs = vec![0x40, 2, 10, 2, 2];
        attrs.extend(65001u32.to_be_bytes());
        attrs.extend(65002u32.to_be_bytes());
        attrs.extend([0x40, 3, 4, 192, 0, 2, 1]);
        let mut rib = vec![0, 0, 0, 1, 24, 203, 0, 113, 0, 1, 0, 0, 0, 0, 0, 0];
        rib.extend((attrs.len() as u16).to_be_bytes());
        rib.extend(attrs);
        let mut data = record(13, 1, &peers);
        data.extend(record(13, 2, &rib));
        data.extend(record(16, 4, &[0; 4]));
        let (a, u) = super::read(&data).unwrap();
        assert_eq!((a[0].peer.as_str(), a[0].peer_as.as_str(), a[0].prefix.as_str()), ("192.0.2.1", "65001", "203.0.113.0/24"));
        assert_eq!((a[0].as_path.as_str(), a[0].next_hop.as_deref()), ("65001 65002", Some("192.0.2.1")));
        assert_eq!(u.rows.len(), 1, "the message record is listed, not decoded");
        assert!(super::read(&[0u8; 5]).is_err());
    }
}
