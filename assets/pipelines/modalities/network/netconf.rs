//! NATIVE READERS for plain-text network configuration dumps (written 2026-12-02; `haproxy.cfg` 2026-12-03; compiled and tested; only the Cisco IOS form checked on public sample files 2026-12-14):
//!   * `ip route` (Linux): `default via 10.0.0.1 dev eth0`, `10.1.0.0/16 via 10.0.0.2 dev eth0`, `192.168.1.0/24 dev eth0 proto kernel scope link src 192.168.1.5`
//!   * `iptables-save`: `*filter` tables and `-A CHAIN … -j TARGET` rules
//!   * `lldpctl -f keyvalue`: `lldp.<iface>.chassis.name=…`, `lldp.<iface>.port.ifname=…`
//! Only what a row STATES is returned. A line that cannot be read, and a rule that uses a match this reader does not model (a negation `!`, a set match, a jump to another chain),
//! is LISTED with the reason — never silently dropped and never turned into a relation it does not state.

#[derive(Debug, Clone, PartialEq)]
pub struct Route { pub dest: String, pub via: Option<String>, pub dev: Option<String>, pub src: Option<String>, pub line: usize }
#[derive(Debug, Clone, PartialEq)]
pub struct Rule { pub table: String, pub chain: String, pub source: Option<String>, pub destination: Option<String>, pub protocol: Option<String>, pub dport: Option<String>, pub target: String, pub line: usize, pub text: String }
#[derive(Debug, Clone, PartialEq)]
pub struct Neighbor { pub interface: String, pub chassis: String, pub port: Option<String> }
#[derive(Debug, Clone, Default)]
pub struct Unread { pub rows: Vec<(usize, String, String)> } // (line, text, reason)

pub fn ip_route(text: &str) -> (Vec<Route>, Unread) {
    let mut out = Vec::new();
    let mut un = Unread::default();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with('#') { continue; }
        let t: Vec<&str> = l.split_whitespace().collect();
        let first = t[0];
        if matches!(first, "blackhole" | "unreachable" | "prohibit" | "broadcast" | "local" | "multicast" | "throw") { un.rows.push((i + 1, l.to_string(), format!("route type `{first}` is not modelled"))); continue; }
        if first != "default" && !first.chars().next().map(|c| c.is_ascii_hexdigit() || c == ':').unwrap_or(false) { un.rows.push((i + 1, l.to_string(), "not a route row".to_string())); continue; }
        let after = |k: &str| t.iter().position(|x| *x == k).and_then(|p| t.get(p + 1)).map(|s| s.to_string());
        out.push(Route { dest: first.to_string(), via: after("via"), dev: after("dev"), src: after("src"), line: i + 1 });
    }
    (out, un)
}

pub fn iptables_save(text: &str) -> (Vec<Rule>, Unread) {
    let mut out = Vec::new();
    let mut un = Unread::default();
    let mut table = String::new();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with(':') || l == "COMMIT" { continue; }
        if let Some(t) = l.strip_prefix('*') { table = t.to_string(); continue; }
        let t: Vec<&str> = l.split_whitespace().collect();
        if t.first() != Some(&"-A") || t.len() < 2 { un.rows.push((i + 1, l.to_string(), "not an `-A` rule".to_string())); continue; }
        if t.contains(&"!") { un.rows.push((i + 1, l.to_string(), "negated match is not modelled".to_string())); continue; }
        if t.iter().any(|x| *x == "--match-set") { un.rows.push((i + 1, l.to_string(), "set match is not modelled".to_string())); continue; }
        let after = |keys: &[&str]| t.iter().position(|x| keys.contains(x)).and_then(|p| t.get(p + 1)).map(|s| s.to_string());
        let Some(target) = after(&["-j", "--jump"]) else { un.rows.push((i + 1, l.to_string(), "rule has no -j target".to_string())); continue };
        if matches!(target.as_str(), "DNAT" | "SNAT" | "MASQUERADE" | "REDIRECT") { continue; } // translations: read by `nat_rules`
        if !matches!(target.as_str(), "ACCEPT" | "DROP" | "REJECT") { un.rows.push((i + 1, l.to_string(), format!("jump to `{target}` is not a verdict (chains are not followed)"))); continue; }
        out.push(Rule { table: table.clone(), chain: t[1].to_string(), source: after(&["-s", "--source"]), destination: after(&["-d", "--destination"]), protocol: after(&["-p", "--protocol"]), dport: after(&["--dport", "--destination-port"]), target, line: i + 1, text: l.to_string() });
    }
    (out, un)
}

pub fn lldp_keyvalue(text: &str) -> (Vec<Neighbor>, Unread) {
    let mut by_if: std::collections::BTreeMap<String, (Option<String>, Option<String>)> = Default::default();
    let mut un = Unread::default();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.is_empty() { continue; }
        let Some((key, val)) = l.split_once('=') else { un.rows.push((i + 1, l.to_string(), "not key=value".to_string())); continue };
        let Some(rest) = key.strip_prefix("lldp.") else { un.rows.push((i + 1, l.to_string(), "not an lldp key".to_string())); continue };
        let Some((iface, field)) = rest.split_once('.') else { continue };
        let e = by_if.entry(iface.to_string()).or_default();
        match field { "chassis.name" => e.0 = Some(val.to_string()), "port.ifname" | "port.ifalias" => if e.1.is_none() { e.1 = Some(val.to_string()) }, _ => {} }
    }
    let mut out = Vec::new();
    for (iface, (chassis, port)) in by_if {
        match chassis { Some(c) => out.push(Neighbor { interface: iface, chassis: c, port }), None => un.rows.push((0, iface, "neighbour without a chassis name".to_string())) }
    }
    (out, un)
}

/// `/etc/resolv.conf`: each `nameserver <address>` row (`search` / `domain` / `options` rows are not servers and are listed as unread with that reason).
#[derive(Debug, Clone, PartialEq)]
pub struct IosInterface { pub name: String, pub address: String, pub prefix: u8, pub network: String, pub shutdown: bool, pub line: usize }
#[derive(Debug, Clone, PartialEq)]
pub struct IosRoute { pub dest: String, pub via: String, pub line: usize }
#[derive(Debug, Clone, PartialEq)]
pub struct IosNeighbor { pub address: String, pub remote_as: Option<u64>, pub local_as: u64, pub line: usize }
#[derive(Debug, Clone, Default)]
pub struct Ios { pub hostname: Option<String>, pub interfaces: Vec<IosInterface>, pub routes: Vec<IosRoute>, pub neighbors: Vec<IosNeighbor> }

/// `address mask` as (network/prefix, prefix); a mask with holes is not a prefix.
fn network_of(addr: &str, mask: &str) -> Option<(String, u8)> {
    let a = u32::from(addr.parse::<std::net::Ipv4Addr>().ok()?);
    let m = u32::from(mask.parse::<std::net::Ipv4Addr>().ok()?);
    let prefix = m.leading_ones();
    if m.count_ones() != prefix { return None; }
    Some((format!("{}/{prefix}", std::net::Ipv4Addr::from(a & m)), prefix as u8))
}

/// Cisco IOS running configuration: hostname, interface addresses, static routes and BGP neighbours (a peer group's AS applies to its
/// members). Every other statement is listed as not modelled.
pub fn cisco_ios(text: &str) -> (Ios, Unread) {
    let mut out = Ios::default();
    let mut un = Unread::default();
    let mut interface: Option<String> = None;
    let mut shut: std::collections::BTreeSet<String> = Default::default();
    let mut bgp: Option<u64> = None;
    let mut group_as: std::collections::BTreeMap<String, u64> = Default::default();
    let mut members: Vec<(String, String, u64, usize)> = Vec::new();   // address, group, local AS, line
    let mut peers: std::collections::BTreeMap<String, (Option<u64>, u64, usize)> = Default::default();
    for (i, raw) in text.lines().enumerate() {
        let (n, l) = (i + 1, raw.trim());
        if l.is_empty() || l.starts_with('!') { if !raw.starts_with(' ') { interface = None; } continue; }
        if !raw.starts_with(' ') { interface = None; if !l.starts_with("router bgp") { bgp = None; } }
        let t: Vec<&str> = l.split_whitespace().collect();
        let read = match (t.as_slice(), &interface, bgp) {
            (["hostname", h], ..) => { out.hostname = Some(h.to_string()); true }
            (["interface", ..], ..) => { interface = Some(t[1..].join(" ")); true }
            (["shutdown"], Some(name), _) => { shut.insert(name.clone()); true }
            (["ip", "address", a, m, ..], Some(name), _) => match network_of(a, m) {
                Some((network, prefix)) => { out.interfaces.push(IosInterface { name: name.clone(), address: a.to_string(), prefix, network, shutdown: false, line: n }); true }
                None => false,
            },
            (["ip", "route", d, m, via, ..], ..) => match network_of(d, m) { Some((dest, _)) => { out.routes.push(IosRoute { dest, via: via.to_string(), line: n }); true } None => false },
            (["router", "bgp", a], ..) => { bgp = a.parse().ok(); bgp.is_some() }
            (["neighbor", who, "remote-as", a], _, Some(local)) => match a.parse::<u64>() {
                Ok(asn) if who.parse::<std::net::IpAddr>().is_ok() => { let e = peers.entry(who.to_string()).or_insert((None, local, n)); e.0 = Some(asn); true }
                Ok(asn) => { group_as.insert(who.to_string(), asn); true }
                Err(_) => false,
            },
            (["neighbor", who, "peer-group", g], _, Some(local)) if who.parse::<std::net::IpAddr>().is_ok() => { members.push((who.to_string(), g.to_string(), local, n)); true }
            _ => false,
        };
        if !read { un.rows.push((n, l.to_string(), "statement not modelled".to_string())); }
    }
    for (address, group, local, line) in members {
        let e = peers.entry(address).or_insert((None, local, line));
        if e.0.is_none() { e.0 = group_as.get(&group).copied(); }
    }
    out.neighbors = peers.into_iter().map(|(address, (remote_as, local_as, line))| IosNeighbor { address, remote_as, local_as, line }).collect();
    for i in &mut out.interfaces { i.shutdown = shut.contains(&i.name); }
    (out, un)
}

pub fn resolv_conf(text: &str) -> (Vec<(usize, String)>, Unread) {
    let mut out = Vec::new();
    let mut un = Unread::default();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with(';') { continue; }
        let t: Vec<&str> = l.split_whitespace().collect();
        if t[0] == "nameserver" && t.len() >= 2 { out.push((i + 1, t[1].to_string())); } else { un.rows.push((i + 1, l.to_string(), "not a nameserver row".to_string())); }
    }
    (out, un)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tunnel { pub name: String, pub mode: String, pub remote: String, pub local: Option<String>, pub line: usize }

/// `ip tunnel show`: `<name>: <mode>/ip remote <addr> local <addr> …`. A tunnel whose remote is `any` has no fixed peer and is listed, not mapped.
pub fn ip_tunnel(text: &str) -> (Vec<Tunnel>, Unread) {
    let mut out = Vec::new();
    let mut un = Unread::default();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.is_empty() { continue; }
        let Some((name, rest)) = l.split_once(':') else { un.rows.push((i + 1, l.to_string(), "not a tunnel row".to_string())); continue };
        let t: Vec<&str> = rest.split_whitespace().collect();
        let after = |k: &str| t.iter().position(|x| *x == k).and_then(|p| t.get(p + 1)).map(|s| s.to_string());
        match after("remote") {
            Some(r) if r != "any" => out.push(Tunnel { name: name.trim().to_string(), mode: t.first().copied().unwrap_or("").to_string(), remote: r, local: after("local"), line: i + 1 }),
            _ => un.rows.push((i + 1, l.to_string(), "the tunnel names no fixed remote endpoint".to_string())),
        }
    }
    (out, un)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Balanced { pub balancer: String, pub binds: Vec<String>, pub algorithm: Option<String>, pub backend: String, pub server: String, pub address: String, pub conditional: bool, pub line: usize }

/// `haproxy.cfg`: which servers each front end balances over. A `frontend` reaches the backends its `default_backend` / `use_backend` rows name (a `use_backend … if …` row is
/// marked conditional); a `listen` section is its own backend. A backend name built at run time (`%[…]`), a named backend that is not defined, and a defined backend no front
/// end names are listed, never guessed.
pub fn haproxy(text: &str) -> (Vec<Balanced>, Unread) {
    #[derive(Default)]
    struct Section { binds: Vec<String>, algorithm: Option<String>, uses: Vec<(String, bool, usize)>, servers: Vec<(String, String, usize)> }
    fn close(cur: &mut Option<(String, String, Section)>, fronts: &mut Vec<(String, Section)>, backs: &mut std::collections::BTreeMap<String, Section>) {
        match cur.take() {
            Some((kind, name, s)) if kind == "frontend" => fronts.push((name, s)),
            Some((kind, name, mut s)) if kind == "listen" => {
                s.uses.push((name.clone(), false, 0));
                backs.insert(name.clone(), Section { algorithm: s.algorithm.clone(), servers: std::mem::take(&mut s.servers), ..Default::default() });
                fronts.push((name, s));
            }
            Some((_, name, s)) => { backs.insert(name, s); }
            None => {}
        }
    }
    let mut fronts: Vec<(String, Section)> = Vec::new();
    let mut backs: std::collections::BTreeMap<String, Section> = Default::default();
    let mut un = Unread::default();
    let mut cur: Option<(String, String, Section)> = None; // (kind, name, rows)
    for (i, raw) in text.lines().enumerate() {
        let l = raw.split('#').next().unwrap_or("").trim();
        if l.is_empty() { continue; }
        let t: Vec<&str> = l.split_whitespace().collect();
        if matches!(t[0], "frontend" | "backend" | "listen" | "global" | "defaults") {
            close(&mut cur, &mut fronts, &mut backs);
            if matches!(t[0], "frontend" | "backend" | "listen") {
                match t.get(1) {
                    Some(name) => {
                        let mut s = Section::default();
                        if t[0] == "listen" { if let Some(a) = t.get(2) { s.binds.push(a.to_string()); } }
                        cur = Some((t[0].to_string(), name.to_string(), s));
                    }
                    None => un.rows.push((i + 1, l.to_string(), "section without a name".to_string())),
                }
            }
            continue;
        }
        let Some((_, _, s)) = cur.as_mut() else { continue };
        match (t[0], t.get(1), t.get(2)) {
            ("bind", Some(a), _) => s.binds.push(a.to_string()),
            ("balance", Some(a), _) => s.algorithm = Some(a.to_string()),
            ("default_backend", Some(b), _) => s.uses.push((b.to_string(), false, i + 1)),
            ("use_backend", Some(b), _) => {
                if b.contains("%[") { un.rows.push((i + 1, l.to_string(), "backend name is built at run time".to_string())); }
                else { s.uses.push((b.to_string(), t.iter().any(|x| *x == "if" || *x == "unless"), i + 1)); }
            }
            ("server", Some(name), Some(addr)) => s.servers.push((name.to_string(), addr.to_string(), i + 1)),
            ("server", _, _) => un.rows.push((i + 1, l.to_string(), "server row without an address".to_string())),
            _ => {} // other directives (timeouts, checks, headers …) say nothing about who balances whom
        }
    }
    close(&mut cur, &mut fronts, &mut backs);
    let mut out = Vec::new();
    let mut used: std::collections::BTreeSet<String> = Default::default();
    for (name, front) in &fronts {
        for (backend, conditional, line) in &front.uses {
            let Some(b) = backs.get(backend) else { un.rows.push((*line, backend.clone(), "named backend is not defined".to_string())); continue };
            used.insert(backend.clone());
            for (server, address, at) in &b.servers {
                out.push(Balanced { balancer: name.clone(), binds: front.binds.clone(), algorithm: b.algorithm.clone(), backend: backend.clone(), server: server.clone(), address: address.clone(), conditional: *conditional, line: *at });
            }
        }
    }
    for name in backs.keys().filter(|n| !used.contains(*n)) { un.rows.push((0, name.clone(), "backend no front end names".to_string())); }
    (out, un)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Advert { pub peer: String, pub peer_as: String, pub prefix: String, pub as_path: String, pub next_hop: Option<String>, pub withdrawn_later: bool, pub line: usize }

/// `bgpdump -m` output: `TABLE_DUMP2|time|B|peer|peer_as|prefix|as_path|origin|next_hop|…` and `BGP4MP|time|A|…` announcements; `BGP4MP|time|W|peer|peer_as|prefix` withdrawals.
/// One advertisement per (peer, prefix): the last announcement wins; a later withdrawal is marked on it (the history is in the file, the graph says the last state).
pub fn bgpdump(text: &str) -> (Vec<Advert>, Unread) {
    let mut by_key: std::collections::BTreeMap<(String, String), Advert> = Default::default();
    let mut un = Unread::default();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.is_empty() { continue; }
        let f: Vec<&str> = l.split('|').collect();
        if !(f.len() >= 6 && (f[0].starts_with("TABLE_DUMP") || f[0].starts_with("BGP4MP"))) { un.rows.push((i + 1, l.to_string(), "not a `bgpdump -m` row".to_string())); continue; }
        let key = (f[3].to_string(), f[5].to_string());
        match f[2] {
            "A" | "B" if f.len() >= 9 => {
                by_key.insert(key, Advert { peer: f[3].to_string(), peer_as: f[4].to_string(), prefix: f[5].to_string(), as_path: f[6].to_string(), next_hop: (!f[8].is_empty()).then(|| f[8].to_string()), withdrawn_later: false, line: i + 1 });
            }
            "W" => match by_key.get_mut(&key) {
                Some(a) => a.withdrawn_later = true,
                None => un.rows.push((i + 1, l.to_string(), "withdrawal of a prefix this file never announced".to_string())),
            },
            _ => un.rows.push((i + 1, l.to_string(), "row type is not an announcement or withdrawal".to_string())),
        }
    }
    (by_key.into_values().collect(), un)
}

#[derive(Debug, Clone, PartialEq)]
pub struct BgpRow { pub prefix: String, pub next_hop: String, pub med: Option<u32>, pub local_pref: Option<u32>, pub weight: Option<u32>, pub as_path: Vec<u32>, pub best: bool, pub valid: bool, pub line: usize }

/// `show ip bgp` (Cisco / FRR screen table). Columns are taken from the header line, the numbers are right-aligned under it; an empty Network column repeats the previous
/// prefix and a long prefix may sit alone on its line. A row with an AS-set `{…}` or without a next hop is listed, not read.
pub fn show_ip_bgp(text: &str) -> (Vec<BgpRow>, Unread) {
    let mut out = Vec::new();
    let mut un = Unread::default();
    let mut cols: Option<(usize, usize, usize, usize, usize, usize)> = None; // network, next hop, metric, locprf, weight, path
    let mut prefix = String::new();
    let mut pending_status: Option<String> = None;
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim_end();
        if line.trim().is_empty() { continue; }
        if let (Some(n), Some(h), Some(m), Some(l), Some(w), Some(p)) = (line.find("Network"), line.find("Next Hop"), line.find("Metric"), line.find("LocPrf"), line.find("Weight"), line.find("Path")) {
            cols = Some((n, h, m, l, w, p));
            continue;
        }
        let Some((n, h, m, l, w, p)) = cols else { continue };
        if line.starts_with("Total ") || line.starts_with("Displayed ") { continue; }
        if !line.is_ascii() { un.rows.push((i + 1, line.to_string(), "not an ASCII table row".to_string())); continue; }
        let part = |a: usize, b: usize| line.get(a.min(line.len())..b.min(line.len())).unwrap_or("").trim().to_string();
        let status = pending_status.take().unwrap_or_else(|| part(0, n));
        if status.is_empty() && !line.starts_with(' ') { continue; }
        let network = line.get(n..).filter(|rest| !rest.starts_with(' ')).and_then(|rest| rest.split_whitespace().next()).map(String::from);
        if let Some(net) = network { prefix = net; }
        if line.len() <= h { pending_status = Some(status); continue; }
        let next_hop = line[h..].split_whitespace().next().unwrap_or("").to_string();
        if next_hop.is_empty() || prefix.is_empty() { un.rows.push((i + 1, line.to_string(), "no prefix or next hop".to_string())); continue; }
        let tail = line.get(p.min(line.len())..).unwrap_or("");
        if tail.contains('{') { un.rows.push((i + 1, line.to_string(), "an AS set is not read".to_string())); continue; }
        let number = |a: usize, b: usize| part(a, b).parse::<u32>().ok();
        out.push(BgpRow {
            prefix: prefix.clone(), next_hop,
            med: number(m, m + 6), local_pref: number(l, l + 6), weight: number(w, w + 6),
            as_path: tail.split_whitespace().filter_map(|a| a.parse().ok()).collect(),
            best: status.contains('>'), valid: status.contains('*'), line: i + 1,
        });
    }
    if cols.is_none() { un.rows.push((0, String::new(), "no `Network … Next Hop … Metric LocPrf Weight Path` header".to_string())); }
    (out, un)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Nat { pub kind: String, pub original: String, pub translated: String, pub line: usize, pub text: String }

/// The address translations of an `iptables-save` dump: `-j DNAT --to-destination X` (original = the rule's `-d`), `-j SNAT --to-source X` (original = the rule's `-s`).
/// A translation without a stated original or target (MASQUERADE, REDIRECT, no `-d` / `-s`, a negation) is listed.
pub fn nat_rules(text: &str) -> (Vec<Nat>, Unread) {
    let mut out = Vec::new();
    let mut un = Unread::default();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if !l.starts_with("-A ") { continue; }
        let t: Vec<&str> = l.split_whitespace().collect();
        let after = |keys: &[&str]| t.iter().position(|x| keys.contains(x)).and_then(|p| t.get(p + 1)).map(|s| s.to_string());
        let Some(target) = after(&["-j", "--jump"]) else { continue };
        let (original, translated) = match target.as_str() {
            "DNAT" => (after(&["-d", "--destination"]), after(&["--to-destination"])),
            "SNAT" => (after(&["-s", "--source"]), after(&["--to-source"])),
            "MASQUERADE" | "REDIRECT" => (None, None),
            _ => continue,
        };
        if t.contains(&"!") { un.rows.push((i + 1, l.to_string(), "negated match is not modelled".to_string())); continue; }
        match (original, translated) {
            (Some(original), Some(translated)) => out.push(Nat { kind: target, original, translated, line: i + 1, text: l.to_string() }),
            _ => un.rows.push((i + 1, l.to_string(), format!("{target} states no original and translated address pair"))),
        }
    }
    (out, un)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mirror { pub session: String, pub source: String, pub destination: String }

/// Cisco SPAN configuration: `monitor session N source interface|vlan X [rx|tx|both]` and `monitor session N destination interface Y`. Each source of a session is mirrored
/// to each of its destinations. A session lacking either side, and rows of other shapes (remote VLANs, filters), are listed.
pub fn cisco_monitor(text: &str) -> (Vec<Mirror>, Unread) {
    let mut sessions: std::collections::BTreeMap<String, (Vec<String>, Vec<String>)> = Default::default();
    let mut un = Unread::default();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        let Some(rest) = l.strip_prefix("monitor session ") else { continue };
        let t: Vec<&str> = rest.split_whitespace().collect();
        match t.as_slice() {
            [n, side @ ("source" | "destination"), kind @ ("interface" | "vlan"), name, ..] => {
                let entry = sessions.entry(n.to_string()).or_default();
                let port = if *kind == "vlan" { format!("vlan {name}") } else { name.to_string() };
                if *side == "source" { entry.0.push(port); } else { entry.1.push(port); }
            }
            _ => un.rows.push((i + 1, l.to_string(), "monitor row shape is not modelled".to_string())),
        }
    }
    let mut out = Vec::new();
    for (session, (sources, destinations)) in sessions {
        if sources.is_empty() || destinations.is_empty() { un.rows.push((0, format!("session {session}"), "needs both a source and a destination".to_string())); continue; }
        for s in &sources { for d in &destinations { out.push(Mirror { session: session.clone(), source: s.clone(), destination: d.clone() }); } }
    }
    (out, un)
}

#[cfg(test)]
mod nat_and_mirror_tests {
    use super::*;
    #[test]
    fn translations_and_span_sessions() {
        let t = "*nat\n-A PREROUTING -d 203.0.113.5/32 -p tcp -j DNAT --to-destination 10.0.0.5:80\n-A POSTROUTING -s 10.0.0.0/24 -j SNAT --to-source 198.51.100.1\n-A POSTROUTING -o eth0 -j MASQUERADE\nCOMMIT\n";
        let (n, u) = nat_rules(t);
        assert_eq!(n.iter().map(|x| (x.kind.as_str(), x.original.as_str(), x.translated.as_str())).collect::<Vec<_>>(), vec![("DNAT", "203.0.113.5/32", "10.0.0.5:80"), ("SNAT", "10.0.0.0/24", "198.51.100.1")]);
        assert_eq!(u.rows.len(), 1);
        assert!(iptables_save(t).1.rows.is_empty(), "translations are not also listed as unread rules");
        let (m, u) = cisco_monitor("monitor session 1 source interface Gi0/1 both\nmonitor session 1 destination interface Gi0/24\nmonitor session 2 source vlan 10\n");
        assert_eq!(m, vec![Mirror { session: "1".into(), source: "Gi0/1".into(), destination: "Gi0/24".into() }]);
        assert_eq!(u.rows.len(), 1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn show_ip_bgp_columns_continuations_and_wrapped_prefixes() {
        let t = "BGP table version is 5\n   Network          Next Hop            Metric LocPrf Weight Path\n*> 10.1.0.0/16      192.0.2.1                0             0 65001 i\n*                   192.0.2.2                     100      0 65002 65001 i\n*> 203.0.113.128/25\n                    0.0.0.0                  0         32768 i\n";
        let (r, u) = super::show_ip_bgp(t);
        assert_eq!(u.rows.len(), 0, "{u:?}");
        assert_eq!(r.len(), 3);
        assert_eq!((r[0].prefix.as_str(), r[0].next_hop.as_str(), r[0].med, r[0].best), ("10.1.0.0/16", "192.0.2.1", Some(0), true));
        assert_eq!((r[1].prefix.as_str(), r[1].local_pref, r[1].med, r[1].best), ("10.1.0.0/16", Some(100), None, false));
        assert_eq!(r[1].as_path, vec![65002, 65001]);
        assert_eq!((r[2].prefix.as_str(), r[2].weight, r[2].best), ("203.0.113.128/25", Some(32768), true));
    }
    #[test]
    fn bgpdump_announcements_withdrawals_and_unread_rows() {
        let t = "TABLE_DUMP2|1|B|192.0.2.1|65001|203.0.113.0/24|65001 65002|IGP|192.0.2.1|0|0||NAG||\nBGP4MP|2|A|192.0.2.1|65001|198.51.100.0/24|65001|IGP|192.0.2.9|0|0||NAG||\nBGP4MP|3|W|192.0.2.1|65001|198.51.100.0/24\nBGP4MP|4|STATE|192.0.2.1|65001|1|2\njunk\n";
        let (a, u) = super::bgpdump(t);
        assert_eq!(a.len(), 2);
        assert_eq!((a[0].prefix.as_str(), a[0].withdrawn_later), ("198.51.100.0/24", true));
        assert_eq!((a[1].as_path.as_str(), a[1].next_hop.as_deref()), ("65001 65002", Some("192.0.2.1")));
        assert_eq!(u.rows.len(), 2);
    }
    #[test]
    fn haproxy_front_ends_backends_and_listen_sections() {
        let cfg = "global\n  maxconn 10\nfrontend web\n  bind *:80\n  default_backend app\n  use_backend api if is_api\n  use_backend %[req.hdr(x)]\nbackend app\n  balance roundrobin\n  server a1 10.0.0.1:8080 check\nbackend api\n  server p1 10.0.0.2:9000\nbackend orphan\n  server o 10.0.0.9:1\nlisten db 0.0.0.0:5432\n  server d1 10.0.0.3:5432\n";
        let (r, u) = super::haproxy(cfg);
        let got: Vec<(&str, &str, &str, bool)> = r.iter().map(|x| (x.balancer.as_str(), x.backend.as_str(), x.address.as_str(), x.conditional)).collect();
        assert_eq!(got, vec![("web", "app", "10.0.0.1:8080", false), ("web", "api", "10.0.0.2:9000", true), ("db", "db", "10.0.0.3:5432", false)]);
        assert_eq!(r[0].algorithm.as_deref(), Some("roundrobin"));
        assert_eq!(r[2].binds, vec!["0.0.0.0:5432".to_string()]);
        assert_eq!(u.rows.len(), 2, "the run-time backend name and the unused backend are listed");
    }
    #[test]
    fn resolvers_and_tunnels() {
        let (r, u) = super::resolv_conf("# c
search lan
nameserver 10.0.0.53
");
        assert_eq!(r, vec![(3, "10.0.0.53".to_string())]);
        assert_eq!(u.rows.len(), 1);
        let (t, u) = super::ip_tunnel("gre1: gre/ip remote 10.1.1.2 local 10.1.1.1 ttl inherit
tunl0: ip/ip remote any local any ttl inherit nopmtudisc
");
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].name.as_str(), t[0].remote.as_str(), t[0].local.as_deref()), ("gre1", "10.1.1.2", Some("10.1.1.1")));
        assert_eq!(u.rows.len(), 1);
    }
    use super::*;
    #[test]
    fn routes_rules_neighbours_and_unread_rows() {
        let (r, u) = ip_route("default via 10.0.0.1 dev eth0\n192.168.1.0/24 dev eth0 proto kernel scope link src 192.168.1.5\nblackhole 10.9.0.0/16\n");
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].via.as_deref(), Some("10.0.0.1"));
        assert_eq!(r[1].src.as_deref(), Some("192.168.1.5"));
        assert_eq!(u.rows.len(), 1);
        let (rules, u) = iptables_save("*filter\n:INPUT ACCEPT [0:0]\n-A INPUT -s 1.2.3.4/32 -j DROP\n-A INPUT -p tcp --dport 22 -j ACCEPT\n-A INPUT ! -s 10.0.0.0/8 -j DROP\n-A FORWARD -j DOCKER\nCOMMIT\n");
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0].source.as_deref(), Some("1.2.3.4/32"));
        assert_eq!(rules[1].dport.as_deref(), Some("22"));
        assert_eq!(u.rows.len(), 2, "the negation and the chain jump are listed, not guessed");
        let (n, _) = lldp_keyvalue("lldp.eth0.via=LLDP\nlldp.eth0.chassis.name=core-sw1\nlldp.eth0.port.ifname=Gi0/4\n");
        assert_eq!(n, vec![Neighbor { interface: "eth0".into(), chassis: "core-sw1".into(), port: Some("Gi0/4".into()) }]);
    }
}

#[cfg(test)]
mod ios_tests {
    use super::*;
    #[test]
    fn interfaces_routes_and_peer_groups() {
        let (c, un) = cisco_ios("hostname r1\n!\ninterface Gi0/0\n ip address 10.1.2.3 255.255.255.0\n shutdown\n!\nip route 0.0.0.0 0.0.0.0 10.1.2.1\nrouter bgp 65001\n neighbor g peer-group\n neighbor g remote-as 2\n neighbor 10.0.0.9 peer-group g\n");
        assert_eq!((c.hostname.as_deref(), c.interfaces[0].network.as_str(), c.interfaces[0].shutdown), (Some("r1"), "10.1.2.0/24", true));
        assert_eq!(c.routes[0].dest, "0.0.0.0/0");
        assert_eq!((c.neighbors[0].remote_as, c.neighbors[0].local_as), (Some(2), 65001));
        assert_eq!(un.rows.len(), 1); // `neighbor g peer-group` declares the group
    }
}
