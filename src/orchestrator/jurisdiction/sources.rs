//! OFFICIAL-SOURCE REGISTRY PER SCOPE (2026-12-31; jurisdiction review M14 / docs/JURISDICTION_REVIEW_2026-12-30.md section 4 and 4b).
//!
//! The operator's rulings: the meta (meta + consciousness) keeps, for every scope, a list of the OFFICIAL sites its law can be read from, ALWAYS with backups in case
//! one fails, tracks them, and reviews every failure; only official sources may change a rule, and no human approves each step. Until now the only "list" was
//! `SOURCE_REGISTRY.json`, generated from what the rules cite, read by no code; the browser tool is locked to one env allowlist for every walk.
//!
//! Files: `<data_dir>/jurisdiction/sources/<scope>.json` (written by the meta; wins) and `<assets>/jurisdiction/sources/<scope>.json` (shipped seed):
//!   { "scope": "do", "sources": [ { "host": "www.senado.gob.do", "tier": "primary", "covers": [], "languages": ["es"], "backup_of": null, "verified": "2026-12-31" }, ... ] }
//! Tiers: `primary` (gazette, legislature), `official` (regulator, ministry), `court`, `international` (UN, Council of Europe, EUR-Lex) are AUTHORITATIVE: a
//! captured text from them may change a rule. `secondary` (a firm's note, a news site) may only NOMINATE a change, never make one.
//! `backup_of` names the host an entry stands in for: a backup is used only when the host it backs has failed.
//!
//! What this module is: read + validate + choose + record failures. Nothing here fetches, edits a rule or contacts anything. An entry that fails validation is
//! REPORTED (never silently dropped); a scope with no file simply has no sources (the answer is "none", not an invented list). Failures go to
//! `legal_source_failures.jsonl` and raise a `LegalSourceFailure` finding so the meta hears them (health review 15b).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SourceEntry {
    /// Exact host, lower case, no scheme, no path, no wildcard.
    pub host: String,
    /// primary | official | court | international | secondary
    pub tier: String,
    /// Topics this host is authoritative for; empty = every topic of the scope.
    #[serde(default)]
    pub covers: Vec<String>,
    #[serde(default)]
    pub languages: Vec<String>,
    /// The host this entry is the backup of (a backup is used only when that host failed).
    #[serde(default)]
    pub backup_of: Option<String>,
    /// ISO date the entry was last checked by the meta.
    #[serde(default)]
    pub verified: String,
}

pub const TIERS: [&str; 5] = ["primary", "official", "court", "international", "secondary"];

/// May a text captured from this tier CHANGE a rule? `secondary` may only nominate.
pub fn is_authoritative(tier: &str) -> bool {
    matches!(tier, "primary" | "official" | "court" | "international")
}

/// A bare host name: lower-case letters, digits, `-` and `.`; at least one dot; no scheme, path, port or wildcard.
pub fn valid_host(h: &str) -> bool {
    !h.is_empty()
        && h == h.to_lowercase()
        && h.contains('.')
        && !h.starts_with('.')
        && !h.ends_with('.')
        && !h.contains("..")
        && h.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
}

fn valid_scope(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The directories that may hold `sources/<scope>.json`: the data dir copy first (the meta writes there), the shipped one second.
fn content_dirs() -> Vec<PathBuf> {
    vec![
        PathBuf::from(super::policy::data_dir()).join("jurisdiction"),
        crate::bootstrap::BootstrapManager::resolve_assets_dir().join("jurisdiction"),
    ]
}

/// Parse one file's text. Returns the valid entries and one line per REJECTED entry (why), so nothing is dropped without a record.
pub fn parse_sources(text: &str) -> (Vec<SourceEntry>, Vec<String>) {
    let mut ok: Vec<SourceEntry> = Vec::new();
    let mut rejected: Vec<String> = Vec::new();
    let v: serde_json::Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return (ok, vec![format!("the file is not valid JSON: {e}")]),
    };
    let Some(list) = v.get("sources").and_then(|s| s.as_array()) else {
        return (ok, vec!["no `sources` list".to_string()]);
    };
    for (i, raw) in list.iter().enumerate() {
        match serde_json::from_value::<SourceEntry>(raw.clone()) {
            Err(e) => rejected.push(format!("entry {i}: unreadable ({e})")),
            Ok(mut e) => {
                e.host = e.host.trim().to_string();
                e.tier = e.tier.trim().to_lowercase();
                if !valid_host(&e.host) {
                    rejected.push(format!("entry {i}: host \"{}\" is not a bare lower-case host name", e.host));
                } else if !TIERS.contains(&e.tier.as_str()) {
                    rejected.push(format!("entry {i} ({}): unknown tier \"{}\"", e.host, e.tier));
                } else if e.backup_of.as_deref().map_or(false, |b| !valid_host(b) || b == e.host) {
                    rejected.push(format!("entry {i} ({}): `backup_of` must be another valid host", e.host));
                } else if ok.iter().any(|x| x.host == e.host) {
                    rejected.push(format!("entry {i} ({}): a host is listed once", e.host));
                } else {
                    ok.push(e);
                }
            }
        }
    }
    (ok, rejected)
}

/// The sources of one scope from `dirs` (earlier directory wins per host): (entries, rejected lines). A scope with no file has no sources.
pub fn read_sources_in(dirs: &[PathBuf], scope: &str) -> (Vec<SourceEntry>, Vec<String>) {
    let scope = scope.to_lowercase();
    if !valid_scope(&scope) {
        return (Vec::new(), vec![format!("scope \"{scope}\" is not a valid label")]);
    }
    let mut entries: Vec<SourceEntry> = Vec::new();
    let mut rejected: Vec<String> = Vec::new();
    for d in dirs {
        let p = d.join("sources").join(format!("{scope}.json"));
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        let (ok, bad) = parse_sources(&text);
        rejected.extend(bad.into_iter().map(|b| format!("{}: {b}", p.display())));
        for e in ok {
            if !entries.iter().any(|x| x.host == e.host) {
                entries.push(e);
            }
        }
    }
    (entries, rejected)
}

/// The sources of one scope in the standard places: its file, then every other host its OWN rules cite as official (tier `official`, `verified` empty: cited, not
/// confirmed). So every scope that has rules has sources, and none is invented (2026-12-31).
pub fn read_sources(scope: &str) -> (Vec<SourceEntry>, Vec<String>) {
    let dirs = content_dirs();
    let (mut entries, rejected) = read_sources_in(&dirs, scope);
    add_cited_hosts(&mut entries, &dirs, scope);
    (entries, rejected)
}

fn add_cited_hosts(entries: &mut Vec<SourceEntry>, dirs: &[PathBuf], scope: &str) {
    let scope = scope.to_lowercase();
    if !valid_scope(&scope) {
        return;
    }
    let files = if scope == "global" { vec!["global.json".to_string()] } else { vec![format!("national/{scope}.json"), format!("local/{scope}.json")] };
    let Some(rules) = dirs.iter().flat_map(|d| files.iter().map(move |f| d.join(f))).find_map(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { return };
    let primary = entries.iter().find(|e| is_authoritative(&e.tier) && e.backup_of.is_none()).map(|e| e.host.clone());
    for r in rules["rules"].as_array().into_iter().flatten().filter(|r| r["official_source"].as_bool() == Some(true)) {
        let Some(host) = r["source"].as_str().and_then(super::legal_review::host_of) else { continue };
        let topic = r["condition"].as_str().unwrap_or("").to_string();
        match entries.iter_mut().find(|e| e.host == host) {
            // a host this function added covers the topics it is cited for; one from the file keeps what the file says
            Some(e) if e.verified.is_empty() && !e.covers.is_empty() && !e.covers.contains(&topic) => e.covers.push(topic),
            Some(_) => {}
            None => entries.push(SourceEntry { host, tier: "official".into(), covers: vec![topic], languages: vec![], backup_of: primary.clone(), verified: String::new() }),
        }
    }
}

/// Tell the browser tool which official sites it may READ for the law checks: the authoritative hosts of these scopes, in `jurisdiction/law_hosts.json` (written only when it
/// changed). The tool lets them be opened and read, never clicked or typed into.
pub fn publish_law_hosts(data_dir: &str, scopes: &[String]) {
    let mut hosts: Vec<String> = scopes.iter().flat_map(|s| read_sources(s).0).filter(|e| is_authoritative(&e.tier)).map(|e| e.host).collect();
    hosts.sort();
    hosts.dedup();
    let body = serde_json::json!({ "scopes": scopes, "hosts": hosts }).to_string();
    let path = Path::new(data_dir).join("jurisdiction/law_hosts.json");
    if std::fs::read_to_string(&path).ok().as_deref() != Some(body.as_str()) {
        crate::durable_write::replace(path, body.into_bytes());
    }
}

/// Every AUTHORITATIVE host (primaries and their backups) of the given scopes, once each: what a capture walk of those scopes may open. Feed this to the
/// browser as a PER-WALK allowlist instead of the one env list.
pub fn allowed_hosts_in(dirs: &[PathBuf], scopes: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in scopes {
        for e in read_sources_in(dirs, s).0 {
            if is_authoritative(&e.tier) && !out.contains(&e.host) {
                out.push(e.host);
            }
        }
    }
    out
}
pub fn allowed_hosts(scopes: &[String]) -> Vec<String> {
    allowed_hosts_in(&content_dirs(), scopes)
}

/// The authoritative source to try next for a topic: a NON-backup first; a backup only when the host it backs is in `failed`. An entry whose own host is in
/// `failed` is skipped. `topic` of None matches any entry; an entry with an empty `covers` covers every topic. None = every authoritative source failed or none exists.
pub fn pick_source<'a>(entries: &'a [SourceEntry], topic: Option<&str>, failed: &[String]) -> Option<&'a SourceEntry> {
    let covers = |e: &SourceEntry| match topic {
        None => true,
        Some(t) => e.covers.is_empty() || e.covers.iter().any(|c| c.eq_ignore_ascii_case(t)),
    };
    let usable = |e: &&SourceEntry| is_authoritative(&e.tier) && !failed.contains(&e.host) && covers(e);
    entries
        .iter()
        .filter(usable)
        .find(|e| e.backup_of.is_none())
        .or_else(|| entries.iter().filter(usable).find(|e| e.backup_of.as_ref().map_or(false, |b| failed.contains(b))))
}

/// Does every authoritative primary of this scope have at least one backup? The registry is not "complete" until it does (operator: ALWAYS backups).
/// Returns the hosts with no backup (empty = complete). A scope with no authoritative source at all returns an empty list (nothing to back up, and `read_sources`
/// already says there is nothing).
pub fn primaries_without_backup(entries: &[SourceEntry]) -> Vec<String> {
    entries
        .iter()
        .filter(|e| is_authoritative(&e.tier) && e.backup_of.is_none())
        .filter(|p| !entries.iter().any(|b| b.backup_of.as_deref() == Some(p.host.as_str()) && is_authoritative(&b.tier)))
        .map(|p| p.host.clone())
        .collect()
}

pub const FAILURE_LOG: &str = "legal_source_failures.jsonl";

/// Record that a source could not be used (unreachable, text unreadable, host refused): an append-only row, and a `LegalSourceFailure` finding so the meta loops
/// and the assistant hear it. `reason` is a short machine reason (never page text). The caller then tries `pick_source` again with the host added to `failed`.
pub fn record_failure(data_dir: &str, scope: &str, host: &str, reason: &str) {
    let row = serde_json::json!({
        "at_ms": chrono::Utc::now().timestamp_millis(),
        "scope": scope.to_lowercase(),
        "host": host,
        "reason": reason.chars().take(200).collect::<String>(),
    });
    crate::durable_write::append_json(Path::new(data_dir).join(FAILURE_LOG), &row);
    crate::orchestrator::ripple_class::emit_finding("LegalSourceFailure");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(host: &str, tier: &str, backup_of: Option<&str>) -> SourceEntry {
        SourceEntry { host: host.into(), tier: tier.into(), covers: vec![], languages: vec![], backup_of: backup_of.map(String::from), verified: String::new() }
    }

    #[test]
    fn a_bad_entry_is_reported_never_silently_dropped() {
        let (ok, bad) = parse_sources(r#"{"sources":[
            {"host":"www.boe.es","tier":"primary"},
            {"host":"HTTP://x.org/a","tier":"primary"},
            {"host":"a.example.org","tier":"gazette"},
            {"host":"www.boe.es","tier":"official"},
            {"host":"b.example.org","tier":"official","backup_of":"b.example.org"}]}"#);
        assert_eq!(ok.len(), 1);
        assert_eq!(bad.len(), 4, "{bad:?}");
        assert!(parse_sources("not json").1[0].contains("not valid JSON"));
    }

    // the shipped lists for a Dominican instance: every entry is valid, every primary has a backup, and the hosts the rules cite as official are all there
    #[test]
    fn a_dominican_instance_has_official_sources_with_backups() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/jurisdiction");
        for scope in ["do", "global"] {
            let (mut list, bad) = read_sources_in(&[dir.clone()], scope);
            assert!(bad.is_empty(), "{bad:?}");
            assert!(primaries_without_backup(&list).is_empty(), "{scope}");
            add_cited_hosts(&mut list, &[dir.clone()], scope);
            assert!(list.iter().any(|e| e.host == if scope == "do" { "www.dgjp.gob.do" } else { "www.icc-cpi.int" }), "a cited official host is added");
            assert_eq!(list.iter().map(|e| &e.host).collect::<std::collections::HashSet<_>>().len(), list.len(), "each host once");
        }
        let (list, _) = read_sources_in(&[dir], "do");
        assert_eq!(pick_source(&list, None, &[]).unwrap().host, "www.consultoria.gov.do");
        assert_eq!(pick_source(&list, None, &["www.consultoria.gov.do".to_string()]).unwrap().host, "www.camaradediputados.gob.do");
    }

    #[test]
    fn a_primary_comes_first_and_a_backup_only_when_its_primary_failed() {
        let list = vec![e("a.gov.example", "primary", None), e("b.gov.example", "official", Some("a.gov.example")), e("blog.example.com", "secondary", None)];
        assert_eq!(pick_source(&list, None, &[]).unwrap().host, "a.gov.example");
        assert_eq!(pick_source(&list, None, &["a.gov.example".to_string()]).unwrap().host, "b.gov.example", "the backup stands in for the failed primary");
        assert!(pick_source(&list, None, &["a.gov.example".to_string(), "b.gov.example".to_string()]).is_none(), "a secondary source is never picked to change a rule");
    }

    #[test]
    fn the_registry_is_complete_only_when_every_primary_has_a_backup() {
        let list = vec![e("a.gov.example", "primary", None), e("c.gov.example", "primary", None), e("b.gov.example", "official", Some("a.gov.example"))];
        assert_eq!(primaries_without_backup(&list), vec!["c.gov.example".to_string()]);
    }

    #[test]
    fn the_allowlist_is_authoritative_hosts_only_and_a_missing_scope_has_none() {
        let dir = std::env::temp_dir().join(format!("oz-src-{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join("sources"));
        std::fs::write(dir.join("sources/do.json"), r#"{"sources":[{"host":"a.gov.example","tier":"primary"},{"host":"news.example.com","tier":"secondary"},{"host":"b.gov.example","tier":"court","backup_of":"a.gov.example"}]}"#).unwrap();
        let hosts = allowed_hosts_in(&[dir.clone()], &["do".to_string(), "zz".to_string()]);
        assert_eq!(hosts, vec!["a.gov.example".to_string(), "b.gov.example".to_string()]);
        assert!(read_sources_in(&[dir.clone()], "zz").0.is_empty(), "no file = no sources, never an invented list");
        assert!(read_sources_in(&[dir.clone()], "../x").1[0].contains("not a valid label"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
