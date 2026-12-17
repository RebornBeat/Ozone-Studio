//! Link readers and topology classification (2026-12-17). A topology type is a statement about LINKS, so it is computed only from neighbour tables (LLDP, CDP), never from flows or from traceroute paths
//! (a traceroute is one vantage point's routes: it is a tree by construction and says nothing about the links it did not use). Formats read:
//! * `lldp_keyvalue`: `lldpctl -f keyvalue` of ONE device (the caller names the device), through `netconf::lldp_keyvalue`.
//! * `cdp_detail`: `show cdp neighbors detail` of ONE device: `Device ID:` starts a neighbour, `Interface: <local>,  Port ID (outgoing port): <remote>` states its ports.
//! * `traceroute`: `traceroute` / `traceroute -n` text: consecutive responding hops become route adjacencies; a silent hop (`* * *`) breaks the chain, no adjacency is assumed across it.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct Link { pub a: String, pub b: String, pub a_port: Option<String>, pub b_port: Option<String>, pub physical: bool, pub line: usize }

pub fn read(text: &str, format: &str, device: Option<&str>) -> Result<(Vec<Link>, Vec<String>), String> {
    let need = || device.filter(|d| !d.trim().is_empty()).map(|d| d.to_string()).ok_or_else(|| format!("{format}: a neighbour table is one device's view; name the device it was taken on"));
    match format {
        "lldp_keyvalue" => {
            let me = need()?;
            let (ns, un) = crate::netconf::lldp_keyvalue(text);
            Ok((ns.into_iter().map(|n| Link { a: me.clone(), b: n.chassis, a_port: Some(n.interface), b_port: n.port, physical: true, line: 0 }).collect(), un.rows.into_iter().map(|(l, t, why)| format!("line {l}: {t} ({why})")).collect()))
        }
        "cdp_detail" => Ok(cdp_detail(text, &need()?)),
        "traceroute" => Ok(traceroute(text)),
        other => Err(format!("link format {other:?} is not read (lldp_keyvalue | cdp_detail | traceroute)")),
    }
}

fn cdp_detail(text: &str, me: &str) -> (Vec<Link>, Vec<String>) {
    let mut out: Vec<Link> = Vec::new();
    let mut notes = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if let Some(id) = l.strip_prefix("Device ID:") {
            let id = id.trim();
            if id.is_empty() { notes.push(format!("line {}: a Device ID with no name", i + 1)); continue; }
            out.push(Link { a: me.to_string(), b: id.to_string(), a_port: None, b_port: None, physical: true, line: i + 1 });
        } else if let Some(rest) = l.strip_prefix("Interface:") {
            let Some(cur) = out.last_mut() else { notes.push(format!("line {}: an Interface line before any Device ID", i + 1)); continue };
            let (local, remote) = match rest.split_once("Port ID (outgoing port):") { Some((a, b)) => (a, Some(b)), None => (rest, None) };
            cur.a_port = Some(local.trim().trim_end_matches(',').to_string()).filter(|s| !s.is_empty());
            cur.b_port = remote.map(|r| r.trim().to_string()).filter(|s| !s.is_empty());
        }
    }
    (out, notes)
}

fn traceroute(text: &str) -> (Vec<Link>, Vec<String>) {
    let mut out = Vec::new();
    let mut notes = Vec::new();
    let mut previous: Option<(u32, String)> = None;
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.is_empty() { continue; }
        if l.starts_with("traceroute to") { previous = None; continue; }
        let mut words = l.split_whitespace();
        let Some(hop) = words.next().and_then(|w| w.parse::<u32>().ok()) else { notes.push(format!("line {}: {l} (not a hop row)", i + 1)); continue };
        let Some(first) = words.find(|w| *w != "*") else { notes.push(format!("hop {hop}: no reply; no adjacency is assumed across it")); previous = None; continue };
        let who = first.trim_matches(|c| c == '(' || c == ')').to_string();
        if let Some((ph, prev)) = &previous {
            if ph + 1 == hop && *prev != who { out.push(Link { a: prev.clone(), b: who.clone(), a_port: None, b_port: None, physical: false, line: i + 1 }); }
        }
        previous = Some((hop, who));
    }
    (out, notes)
}

/// The topology the PHYSICAL links form, as a `TopologyType` variant name, with the reason. None = the links do not decide one (none stated, disconnected, or three devices where a path / star and a ring / full mesh coincide).
pub fn classify(links: &[Link]) -> (Option<&'static str>, String) {
    let mut adj: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for l in links.iter().filter(|l| l.physical && l.a != l.b) {
        adj.entry(l.a.as_str()).or_default().insert(l.b.as_str());
        adj.entry(l.b.as_str()).or_default().insert(l.a.as_str());
    }
    let n = adj.len();
    if n < 2 { return (None, "no physical link is stated".to_string()); }
    let m = adj.values().map(|s| s.len()).sum::<usize>() / 2;
    let mut seen = BTreeSet::new();
    let mut stack = vec![*adj.keys().next().unwrap()];
    while let Some(x) = stack.pop() { if seen.insert(x) { stack.extend(adj[x].iter().copied()); } }
    if seen.len() != n { return (None, format!("the stated links are disconnected ({} of {n} devices reachable): tables are missing", seen.len())); }
    let max = adj.values().map(|s| s.len()).max().unwrap_or(0);
    let what = format!("{n} devices, {m} distinct links, largest degree {max}");
    let t = match (n, m) {
        (2, 1) => Some("Point_to_Point"),
        (3, _) => None,
        _ if m == n * (n - 1) / 2 => Some("FullMesh"),
        _ if m == n - 1 && max == n - 1 => Some("Star"),
        _ if m == n - 1 => Some("Tree"),
        _ if m == n && adj.values().all(|s| s.len() == 2) => Some("Ring"),
        _ => Some("PartialMesh"),
    };
    (t, what)
}

/// `classify`, but only when the links are COMPLETE as evidence: every device that appears in a physical link must have contributed its own neighbour table. One device's table always looks like a star around that device,
/// whatever the real network is, so a partial set of tables decides nothing. (Device names must match across tables; an LLDP chassis id that matches no named device leaves the type undecided.)
pub fn classify_reported(links: &[Link]) -> (Option<&'static str>, String) {
    let physical: Vec<&Link> = links.iter().filter(|l| l.physical && l.a != l.b).collect();
    let reporters: BTreeSet<&str> = physical.iter().map(|l| l.a.as_str()).collect();
    let devices: BTreeSet<&str> = physical.iter().flat_map(|l| [l.a.as_str(), l.b.as_str()]).collect();
    let silent = devices.difference(&reporters).count();
    if silent > 0 { return (None, format!("{} of {} devices contributed a neighbour table: links between the other {silent} cannot be seen, so no topology type is decided", reporters.len(), devices.len())); }
    classify(links)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ls(e: &[(&str, &str)]) -> Vec<Link> { e.iter().map(|(a, b)| Link { a: a.to_string(), b: b.to_string(), a_port: None, b_port: None, physical: true, line: 0 }).collect() }
    #[test] fn the_textbook_shapes() {
        assert_eq!(classify(&ls(&[("a", "b")])).0, Some("Point_to_Point"));
        assert_eq!(classify(&ls(&[("h", "a"), ("h", "b"), ("h", "c")])).0, Some("Star"));
        assert_eq!(classify(&ls(&[("a", "b"), ("b", "c"), ("c", "d"), ("d", "a")])).0, Some("Ring"));
        assert_eq!(classify(&ls(&[("a", "b"), ("a", "c"), ("a", "d"), ("b", "c"), ("b", "d"), ("c", "d")])).0, Some("FullMesh"));
        assert_eq!(classify(&ls(&[("a", "b"), ("b", "c"), ("c", "d")])).0, Some("Tree"));
        assert_eq!(classify(&ls(&[("a", "b"), ("b", "c"), ("c", "d"), ("d", "a"), ("a", "c")])).0, Some("PartialMesh"));
    }
    #[test] fn what_the_links_do_not_decide_is_not_decided() {
        assert_eq!(classify(&ls(&[("a", "b"), ("c", "d")])).0, None);
        assert_eq!(classify(&ls(&[("a", "b"), ("b", "c")])).0, None);
        assert_eq!(classify(&[]).0, None);
    }
    #[test] fn one_devices_table_is_not_a_star() {
        assert_eq!(classify_reported(&ls(&[("h", "a"), ("h", "b"), ("h", "c")])).0, None);
        assert_eq!(classify_reported(&ls(&[("h", "a"), ("h", "b"), ("h", "c"), ("a", "h"), ("b", "h"), ("c", "h")])).0, Some("Star"));
    }
    #[test] fn cdp_neighbours_with_their_ports() {
        let (l, _) = read("Device ID: sw2\nInterface: Gi0/1,  Port ID (outgoing port): Gi0/24\nDevice ID: sw3\nInterface: Gi0/2,  Port ID (outgoing port): Gi0/23\n", "cdp_detail", Some("sw1")).unwrap();
        assert_eq!(l.len(), 2); assert_eq!(l[0].a_port.as_deref(), Some("Gi0/1")); assert_eq!(l[1].b_port.as_deref(), Some("Gi0/23"));
    }
    #[test] fn a_silent_hop_breaks_the_chain() {
        let (l, n) = read("traceroute to 9.9.9.9\n 1  10.0.0.1  1 ms\n 2  10.0.1.1  2 ms\n 3  * * *\n 4  10.0.3.1  4 ms\n", "traceroute", None).unwrap();
        assert_eq!(l.len(), 1); assert!(!l[0].physical); assert!(n.iter().any(|x| x.contains("hop 3")));
    }
}
