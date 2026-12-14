//! NATIVE MRT READER (RFC 6396; written 2026-12-03; compiled and tested; checked on public sample files 2026-12-14): routing-table dumps — `TABLE_DUMP_V2` (peer index + IPv4 / IPv6 unicast RIB) and the older
//! `TABLE_DUMP`, the add-path RIB forms, BGP update messages (`BGP4MP` / `BGP4MP_ET`, add-path included) and the older `BGP4MP_ENTRY`. Per (peer, prefix): the AS path
//! (AS_PATH attribute) and next hop (NEXT_HOP, or the next hop of MP_REACH_NLRI); a later withdrawal marks the earlier rows. Other record types and BGP state changes are
//! COUNTED and listed, not decoded. Rows have the same shape as the `bgpdump -m` reader.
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

/// The BGP4MP common header: (peer address, peer AS, offset after the local address).
fn message_header(body: &[u8], as_size: usize) -> Option<(String, String, usize)> {
    let asn = if as_size == 4 { u32_at(body, 0)? } else { u16_at(body, 0)? as u32 };
    let afi = u16_at(body, 2 * as_size + 2)?;
    let size = match afi { 1 => 4, 2 => 16, _ => return None };
    let start = 2 * as_size + 4;
    let peer = address(body.get(start..start + size)?)?;
    Some((peer.to_string(), asn.to_string(), start + 2 * size))
}

/// Prefixes packed as (length in bits, the bytes it needs), each preceded by a path id under add-path.
fn nlri(b: &[u8], v6: bool, add_path: bool) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if add_path { i += 4; }
        let bits = *b.get(i)?;
        let n = (bits as usize + 7) / 8;
        out.push(prefix_text(b.get(i + 1..i + 1 + n)?, bits, v6)?);
        i += 1 + n;
    }
    Some(out)
}

/// Labelled (SAFI 4) and VPN (SAFI 128) entries: the stated length covers the label stack and, for VPN, the route distinguisher. A VPN
/// prefix is written with its distinguisher, so it is never merged with the same prefix of another table.
fn labelled(b: &[u8], v6: bool, vpn: bool, add_path: bool) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if add_path { i += 4; }
        let mut bits = *b.get(i)? as usize;
        i += 1;
        loop {
            let label = b.get(i..i + 3)?;
            i += 3;
            bits = bits.checked_sub(24)?;
            if label[2] & 1 == 1 || label == [0x80, 0, 0] || label == [0, 0, 0] { break; }
        }
        let mut distinguisher = String::new();
        if vpn {
            let rd = b.get(i..i + 8)?;
            distinguisher = match u16_at(rd, 0)? {
                1 => format!(" rd {}:{}", Ipv4Addr::new(rd[2], rd[3], rd[4], rd[5]), u16_at(rd, 6)?),
                2 => format!(" rd {}:{}", u32_at(rd, 2)?, u16_at(rd, 6)?),
                _ => format!(" rd {}:{}", u16_at(rd, 2)?, u32_at(rd, 4)?),
            };
            i += 8;
            bits = bits.checked_sub(64)?;
        }
        let n = (bits + 7) / 8;
        out.push(format!("{}{distinguisher}", prefix_text(b.get(i..i + n)?, bits as u8, v6)?));
        i += n;
    }
    Some(out)
}

/// Announced and withdrawn prefixes of MP_REACH_NLRI and MP_UNREACH_NLRI, and how many attributes were of an address family not read.
fn multiprotocol(a: &[u8], add_path: bool) -> Option<(Vec<String>, Vec<String>, usize)> {
    let mut other_family = 0;
    let (mut announced, mut withdrawn) = (Vec::new(), Vec::new());
    let mut at = 0;
    while at + 3 <= a.len() {
        let (flags, kind) = (a[at], a[at + 1]);
        let (len, head) = if flags & 0x10 != 0 { (u16_at(a, at + 2)? as usize, 4) } else { (a[at + 2] as usize, 3) };
        let value = a.get(at + head..at + head + len)?;
        if kind == 14 || kind == 15 {
            let (afi, safi) = (u16_at(value, 0)?, *value.get(2)?);
            if matches!(afi, 1 | 2) && matches!(safi, 1 | 2 | 4 | 128) {
                let v6 = afi == 2;
                let entries = if kind == 14 { value.get(5 + *value.get(3)? as usize..)? } else { value.get(3..)? };
                let found = match safi { 4 => labelled(entries, v6, false, add_path)?, 128 => labelled(entries, v6, true, add_path)?, _ => nlri(entries, v6, add_path)? };
                if kind == 14 { announced.extend(found); } else { withdrawn.extend(found); }
            } else {
                other_family += 1;
            }
        }
        at += head + len;
    }
    Some((announced, withdrawn, other_family))
}

pub fn read(data: &[u8]) -> Result<(Vec<Advert>, Unread), String> {
    let mut out = Vec::new();
    let mut unread = Unread::default();
    let mut peers: Vec<(String, u32)> = Vec::new();
    let mut skipped: std::collections::BTreeMap<(u16, u16), usize> = Default::default();
    let mut at = 0;
    let mut record = 0usize;
    let (mut not_updates, mut withdrawals, mut other_families) = (0usize, 0usize, 0usize);
    while at + 12 <= data.len() {
        let (Some(kind), Some(subtype), Some(length)) = (u16_at(data, at + 4), u16_at(data, at + 6), u32_at(data, at + 8)) else { break };
        record += 1;
        let Some(body) = data.get(at + 12..at + 12 + length as usize) else { unread.rows.push((record, String::new(), "the last record is truncated".to_string())); break };
        at += 12 + length as usize;
        let parsed: Option<()> = (|| {
            let (not_updates, withdrawals, other_families) = (&mut not_updates, &mut withdrawals, &mut other_families);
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
                // RIB records: IPv4 / IPv6 unicast (2, 4) and multicast (3, 5), and their add-path forms (8, 10, 9, 11) with a path id per entry
                (13, 2..=5) | (13, 8..=11) => {
                    let (add_path, v6) = (subtype >= 8, matches!(subtype, 4 | 5 | 10 | 11));
                    let bits = *body.get(4)?;
                    let n = (bits as usize + 7) / 8;
                    let prefix = prefix_text(body.get(5..5 + n)?, bits, v6)?;
                    let count = u16_at(body, 5 + n)?;
                    let mut i = 7 + n;
                    for _ in 0..count {
                        let peer = u16_at(body, i)? as usize;
                        let head = if add_path { 12 } else { 8 };
                        let len = u16_at(body, i + head - 2)? as usize;
                        let (as_path, next_hop) = attributes(body.get(i + head..i + head + len)?, 4, true);
                        i += head + len;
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
                (16, 2) => {
                    let (peer_ip, peer_as, i) = message_header(body, 2)?;
                    let i = i + 2 + 2 + 4;   // view, status, originated time
                    let v6 = u16_at(body, i)? == 2;
                    let hop_len = *body.get(i + 3)? as usize;
                    let next_hop = body.get(i + 4..i + 4 + hop_len).and_then(address).map(|a| a.to_string());
                    let at = i + 4 + hop_len;
                    let bits = *body.get(at)?;
                    let n = (bits as usize + 7) / 8;
                    let prefix = prefix_text(body.get(at + 1..at + 1 + n)?, bits, v6)?;
                    let len = u16_at(body, at + 1 + n)? as usize;
                    let (as_path, hop) = attributes(body.get(at + 3 + n..at + 3 + n + len)?, 2, false);
                    out.push(Advert { peer: peer_ip, peer_as, prefix, as_path, next_hop: next_hop.or(hop), withdrawn_later: false, line: record });
                }
                (16 | 17, 1 | 4 | 6..=11) => {
                    let as4 = matches!(subtype, 4 | 7 | 9 | 11);
                    let add_path = subtype >= 8;
                    let body = if kind == 17 { body.get(4..)? } else { body };   // BGP4MP_ET: microseconds first
                    let (peer_ip, peer_as, i) = message_header(body, if as4 { 4 } else { 2 })?;
                    let message = body.get(i..)?;
                    if *message.get(18)? != 2 { *not_updates += 1; return Some(()); }
                    let gone = u16_at(message, 19)? as usize;
                    let v4_withdrawn = nlri(message.get(21..21 + gone)?, false, add_path)?;
                    let attrs_len = u16_at(message, 21 + gone)? as usize;
                    let attrs = message.get(23 + gone..23 + gone + attrs_len)?;
                    let end = u16_at(message, 16)? as usize;
                    let v4_announced = nlri(message.get(23 + gone + attrs_len..end)?, false, add_path)?;
                    let (as_path, next_hop) = attributes(attrs, if as4 { 4 } else { 2 }, false);
                    let (mp_announced, mp_withdrawn, unread_families) = multiprotocol(attrs, add_path)?;
                    *other_families += unread_families;
                    for prefix in v4_withdrawn.into_iter().chain(mp_withdrawn) {
                        for a in out.iter_mut().filter(|a| a.peer == peer_ip && a.prefix == prefix) { a.withdrawn_later = true; }
                        *withdrawals += 1;
                    }
                    for prefix in v4_announced.into_iter().chain(mp_announced) {
                        out.push(Advert { peer: peer_ip.clone(), peer_as: peer_as.clone(), prefix, as_path: as_path.clone(), next_hop: next_hop.clone(), withdrawn_later: false, line: record });
                    }
                }
                other => *skipped.entry(other).or_insert(0) += 1,
            }
            Some(())
        })();
        if parsed.is_none() { unread.rows.push((record, format!("type {kind}/{subtype}"), "the record is shorter than its fields".to_string())); }
    }
    for ((kind, subtype), count) in skipped { unread.rows.push((0, format!("type {kind}/{subtype}"), format!("{count} records of a type this reader does not decode"))); }
    if not_updates > 0 { unread.rows.push((0, "BGP4MP".to_string(), format!("{not_updates} messages that are not UPDATEs (open, keepalive, notification)"))); }
    if other_families > 0 { unread.rows.push((0, "BGP4MP".to_string(), format!("{other_families} multiprotocol attributes of an address family that is not read"))); }
    if withdrawals > 0 { unread.rows.push((0, "BGP4MP".to_string(), format!("{withdrawals} withdrawn prefixes: earlier rows of the same peer are marked"))); }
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
        assert_eq!(u.rows.len(), 1, "a state-change record is listed, not decoded");
        assert!(super::read(&[0u8; 5]).is_err());
    }
}
