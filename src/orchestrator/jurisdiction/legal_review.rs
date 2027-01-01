//! LEGAL KNOWLEDGE REVIEW (operator 2026-11-15: "each instance reviews in meta loop regularly its laws and U.N. laws … a guide on creating or
//! capturing new laws … in meta loops").
//!
//! What it is: a DETERMINISTIC pass of the methodology meta loop (no model call) over the instance's OWN legal knowledge — `global.json` (U.N.-level,
//! shared), `national/<code>.json`, `local/<code>.json` (incl. `eu`) — rules AND declared requirements. It builds a durable QUEUE of the sources
//! that need a (re-)check and why:
//!   * `never_re_checked`            no check was ever recorded (no `reviewed` date on the content, no row in `legal_review_log.jsonl`)
//!   * `overdue`                     the last recorded check is older than the review interval (`OZONE_LEGAL_REVIEW_DAYS`, default 90) — for EVERY source
//!                                   (2026-12-31: a source with its own dates is re-checked by age too)
//!   * `review_date_reached` / `now_in_force` / `end_date_reached`   the law's OWN dates (optional `review_by`, `effective_from`, `effective_until`
//!                                   or `repealed_on` on a rule or requirement, ISO `YYYY-MM-DD`) have passed since the last check. A law stays active until
//!                                   its own end date; nothing is trimmed by age. The interval applies to every source, dated or not (2026-12-31).
//!   * `official_source_unconfirmed` a rule of that source has `official_source` not true
//!   * `no_retrieved_snippet`        a rule of that source carries no `retrieved_snippet`
//! Each queue item carries `how`: the exact walk prompt that captures the source as TEXT (browser tool for a page/PDF, document tool for a file) so
//! it is graphed in the text modality. The check itself is a normal Ozone walk, gated and graphed like any other; a result is RECORDED with
//! `record_review` (append-only log: scope, source, result, by, note).
//!
//! What it never does: change a law. A changed source becomes a proposal in `assets/jurisdiction/elevation-queue/` for the operator (national
//! content is Log-only unless the operator elevates it, docs/JURISDICTION_SETUP.md). Nothing is dropped: the queue is rewritten whole each pass
//! from the content and the log, so it is always consistent with both. Kill switch: `OZONE_LEGAL_REVIEW=off`.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const QUEUE_FILE: &str = "legal_review_queue.json";
pub const LOG_FILE: &str = "legal_review_log.jsonl";
const DEFAULT_INTERVAL_DAYS: u64 = 90;
const RESULTS: &[&str] = &["unchanged", "changed", "source_unreachable", "source_replaced", "proposal_opened"];

pub fn enabled() -> bool {
    !matches!(std::env::var("OZONE_LEGAL_REVIEW").ok().as_deref().map(str::trim), Some("off") | Some("0") | Some("false"))
}

pub fn interval_days() -> u64 {
    std::env::var("OZONE_LEGAL_REVIEW_DAYS").ok().and_then(|v| v.trim().parse::<u64>().ok()).filter(|d| *d > 0).unwrap_or(DEFAULT_INTERVAL_DAYS)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Days since 1970-01-01 of an ISO `YYYY-MM-DD` (leading date of any longer ISO string); `None` when it is not a date.
fn iso_days(s: &str) -> Option<i64> {
    let d = s.trim().get(0..10)?;
    let (y, rest) = d.split_once('-')?;
    let (m, day) = rest.split_once('-')?;
    let (y, m, day): (i64, i64, i64) = (y.parse().ok()?, m.parse().ok()?, day.parse().ok()?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) {
        return None;
    }
    // civil-from-days inverse (Howard Hinnant)
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

fn url_of(source: &str) -> Option<String> {
    let i = source.find("http://").or_else(|| source.find("https://"))?;
    let rest = &source[i..];
    // A published URL may itself contain spaces (government PDFs often do: ".../Otras Leyes de Interés/53-07.pdf"), so the URL ends at a
    // separator the source text uses, not at the first space.
    let mut end = rest.len();
    for sep in [")", "\"", "<", ";", " (", " — ", " - ", " and http", " https://", " http://", " or http"] {
        if let Some(j) = rest.find(sep) {
            end = end.min(j);
        }
    }
    let u = rest[..end].trim().trim_end_matches(&['.', ',', ';'][..]);
    if u.is_empty() { None } else { Some(u.to_string()) }
}

/// The host a source cites, lower case.
pub(crate) fn host_of(source: &str) -> Option<String> {
    let u = url_of(source)?;
    let host = u.split_once("://")?.1.split(['/', '?', '#']).next()?.rsplit('@').next()?.split(':').next()?.to_lowercase();
    super::sources::valid_host(&host).then_some(host)
}

/// How a source is named in the queue and in the review log: its URL as cited, else the start of the citation.
pub(crate) fn source_key(source: &str) -> String {
    url_of(source).unwrap_or_else(|| source.chars().take(120).collect())
}

/// The URL as a browser opens it (spaces percent-encoded). The queue's `key` keeps the URL exactly as cited.
fn openable(url: &str) -> String {
    url.replace(' ', "%20")
}

/// `<label>` -> the content file to read (data-dir copy first, then the shipped copy), like `requirements::files_for`.
fn content_files(dirs: &[PathBuf]) -> BTreeMap<String, PathBuf> {
    let mut out: BTreeMap<String, PathBuf> = BTreeMap::new();
    for d in dirs {
        let g = d.join("global.json");
        if g.is_file() {
            out.entry("global".to_string()).or_insert(g);
        }
        for sub in ["national", "local"] {
            let Ok(rd) = std::fs::read_dir(d.join(sub)) else { continue };
            let mut files: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().map_or(false, |x| x == "json")).collect();
            files.sort();
            for p in files {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    out.entry(stem.to_lowercase()).or_insert(p);
                }
            }
        }
    }
    out
}

/// Latest REVIEW (ms) per `scope|key` and the number of recorded attempts. A source counts as reviewed only when the record names the text
/// graph the check captured (`graph_container_id`: operator 2026-11-16 "sites are marked reviewed only until it is graphed"); a record without one
/// (an unreachable page, a capture that was not graphed) is an attempt and does not clear the source.
fn last_checks(data_dir: &str) -> (BTreeMap<String, u64>, BTreeMap<String, u64>) {
    let mut reviewed: BTreeMap<String, u64> = BTreeMap::new();
    let mut attempts: BTreeMap<String, u64> = BTreeMap::new();
    let Ok(t) = std::fs::read_to_string(Path::new(data_dir).join(LOG_FILE)) else { return (reviewed, attempts) };
    for l in t.lines() {
        let Ok(v) = serde_json::from_str::<Value>(l) else { continue };
        let (Some(s), Some(k), Some(at)) = (v["scope"].as_str(), v["key"].as_str(), v["at_ms"].as_u64()) else { continue };
        let key = format!("{s}|{k}");
        *attempts.entry(key.clone()).or_insert(0) += 1;
        if v["graph_container_id"].as_u64().is_some() {
            let e = reviewed.entry(key).or_insert(0);
            *e = (*e).max(at);
        }
    }
    (reviewed, attempts)
}

struct Acc {
    scope: String,
    kind: &'static str,
    key: String,
    source: String,
    topics: Vec<String>,
    official_unconfirmed: bool,
    no_snippet: bool,
    reviewed_days: Option<i64>,
    review_by: Option<i64>,
    eff_from: Option<i64>,
    eff_until: Option<i64>,
}

/// The queue as of `now_ms`: every source whose knowledge needs a (re-)check, with the reasons.
pub fn build_queue(content_dirs: &[PathBuf], data_dir: &str, now_ms: u64, interval_days: u64) -> Value {
    let files = content_files(content_dirs);
    let (checks, attempts) = last_checks(data_dir);
    let today = (now_ms / 86_400_000) as i64;
    let mut accs: BTreeMap<String, Acc> = BTreeMap::new();
    let mut total_sources = 0usize;
    for (label, path) in &files {
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
        for r in v["rules"].as_array().into_iter().flatten() {
            let Some(source) = r["source"].as_str().filter(|s| !s.trim().is_empty()) else { continue };
            let sid = source_key(source);
            let key = format!("{label}|{sid}");
            let a = accs.entry(key).or_insert_with(|| {
                total_sources += 1;
                Acc { scope: label.clone(), kind: "rule_source", key: sid.clone(), source: source.to_string(), topics: Vec::new(), official_unconfirmed: false, no_snippet: false, reviewed_days: None, review_by: None, eff_from: None, eff_until: None }
            });
            if let Some(t) = r["condition"].as_str() {
                if !a.topics.iter().any(|x| x == t) {
                    a.topics.push(t.to_string());
                }
            }
            if r["official_source"].as_bool() != Some(true) {
                a.official_unconfirmed = true;
            }
            if r["retrieved_snippet"].as_str().map_or(true, |s| s.trim().is_empty()) {
                a.no_snippet = true;
            }
            if let Some(d) = r["reviewed"].as_str().and_then(iso_days) {
                a.reviewed_days = Some(a.reviewed_days.map_or(d, |x| x.max(d)));
            }
            // the law's own dates: the EARLIEST date of each kind across the source's rules is the one that falls due first
            let earliest = |cur: Option<i64>, v: Option<i64>| match (cur, v) { (Some(x), Some(y)) => Some(x.min(y)), (x, y) => x.or(y) };
            a.review_by = earliest(a.review_by, r["review_by"].as_str().and_then(iso_days));
            a.eff_from = earliest(a.eff_from, r["effective_from"].as_str().and_then(iso_days));
            a.eff_until = earliest(a.eff_until, r["effective_until"].as_str().or_else(|| r["repealed_on"].as_str()).and_then(iso_days));
        }
        for r in v["requirements"].as_array().into_iter().flatten() {
            let Some(rk) = r["key"].as_str() else { continue };
            total_sources += 1;
            accs.insert(
                format!("{label}|requirement:{rk}"),
                Acc {
                    scope: label.clone(),
                    kind: "requirement",
                    key: format!("requirement:{rk}"),
                    source: r["source"].as_str().unwrap_or("").to_string(),
                    topics: vec![r["title"].as_str().unwrap_or(rk).to_string()],
                    official_unconfirmed: false,
                    no_snippet: false,
                    reviewed_days: r["reviewed"].as_str().and_then(iso_days),
                    review_by: r["review_by"].as_str().and_then(iso_days),
                    eff_from: r["effective_from"].as_str().and_then(iso_days),
                    eff_until: r["effective_until"].as_str().or_else(|| r["repealed_on"].as_str()).and_then(iso_days),
                },
            );
        }
    }
    let mut items = Vec::new();
    for (k, a) in &accs {
        let mut reasons: Vec<&str> = Vec::new();
        let logged_days = checks.get(k).map(|ms| (*ms / 86_400_000) as i64);
        let last = match (a.reviewed_days, logged_days) {
            (Some(x), Some(y)) => Some(x.max(y)),
            (x, y) => x.or(y),
        };
        match last {
            None => reasons.push("never_re_checked"),
            // 2026-12-31 (jurisdiction review finding 20, operator: "it should look for updates ... on each"): EVERY source is re-checked by age. A source with its own
            // dates used to be scheduled by those dates alone, so a law with only `effective_from` was checked once and never looked at again, though the text of a
            // law changes by amendment on no date the file knows. The law's own dates below still add their reasons; nothing is trimmed by age.
            Some(d) if today - d > interval_days as i64 => reasons.push("overdue"),
            _ => {}
        }
        // a date counts once it has passed and no check has been recorded since that date
        let passed = |due: Option<i64>| due.map_or(false, |x| x <= today && last.map_or(true, |l| l < x));
        if passed(a.review_by) {
            reasons.push("review_date_reached");
        }
        if passed(a.eff_from) {
            reasons.push("now_in_force");
        }
        if passed(a.eff_until) {
            reasons.push("end_date_reached");
        }
        if a.official_unconfirmed {
            reasons.push("official_source_unconfirmed");
        }
        if a.no_snippet {
            reasons.push("no_retrieved_snippet");
        }
        if reasons.is_empty() {
            continue;
        }
        let how = match url_of(&a.source) {
            // a browser shows a PDF without its text: it is downloaded and read as a document
            Some(u) if u.to_lowercase().contains(".pdf") => format!(
                "Use the browser tool's browser_download to download {} and the document tool's document_extract to read it. Quote verbatim, with article numbers, the text that supports: {}. Capture the quoted text as text so it can be graphed as legal text for the {} jurisdiction. Say plainly if the document cannot be read.",
                openable(&u),
                a.topics.join("; "),
                a.scope.to_uppercase()
            ),
            Some(u) => format!(
                "Use the browser tool to open {} and quote verbatim, with article numbers, the text that supports: {}. Capture the quoted text as text so it can be graphed as legal text for the {} jurisdiction. A snapshot shows the start of a long page: read on with browser_snapshot's text_offset until the articles are found. Say plainly if the page cannot be read.",
                openable(&u),
                a.topics.join("; "),
                a.scope.to_uppercase()
            ),
            None => format!(
                "Find the official published text of: {}. Quote verbatim, with article numbers, the text that supports: {}. Capture it as text so it can be graphed as legal text for the {} jurisdiction. Name the source you used.",
                a.source,
                a.topics.join("; "),
                a.scope.to_uppercase()
            ),
        };
        items.push(json!({
            "scope": a.scope, "kind": a.kind, "key": a.key, "source": a.source, "topics": a.topics, "reasons": reasons,
            "last_checked_day": last.map(|d| d.to_string()), "attempts_recorded": attempts.get(k).copied().unwrap_or(0), "how": how,
        }));
    }
    json!({
        "generated_at_ms": now_ms, "interval_days": interval_days, "scopes": files.keys().collect::<Vec<_>>(),
        "total_sources": total_sources, "queued": items.len(), "items": items,
        "note": "evidence for review only — no law is changed by this queue; a changed source becomes a proposal for the operator (elevation queue)",
    })
}

fn default_dirs() -> Vec<PathBuf> {
    vec![PathBuf::from(super::policy::data_dir()).join("jurisdiction"), crate::bootstrap::BootstrapManager::resolve_assets_dir().join("jurisdiction")]
}

/// The scopes this instance holds a rule file for.
pub(crate) fn scopes_with_content() -> std::collections::HashSet<String> {
    content_files(&default_dirs()).into_keys().collect()
}

/// The queue now (used by the route; nothing is written).
pub fn queue_now() -> Value {
    build_queue(&default_dirs(), &super::policy::data_dir(), now_ms(), interval_days())
}

/// One meta-loop pass: rebuild the queue and persist it (durable replace). `None` when the kill switch is off.
pub fn run_once() -> Option<(usize, usize)> {
    if !enabled() {
        return None;
    }
    let q = queue_now();
    let (queued, total) = (q["queued"].as_u64().unwrap_or(0) as usize, q["total_sources"].as_u64().unwrap_or(0) as usize);
    crate::durable_write::replace(Path::new(&super::policy::data_dir()).join(QUEUE_FILE), serde_json::to_string_pretty(&q).unwrap_or_default().into_bytes());
    Some((queued, total))
}

/// How a source was captured as text. A check is graphed whichever of these it used; `both` = the page and its PDF.
const CAPTURED_AS: &[&str] = &["page", "pdf", "document", "both", "other_text"];

/// Record a check of a source. A result that says the source was READ (`unchanged`, `changed`, `source_replaced`, `proposal_opened`) is recorded
/// as a REVIEW only with the text graph it captured (`graph_container_id`) and how it was captured (`captured_as`); without them the call is
/// refused, because a source is reviewed only once its text is graphed. `source_unreachable` records an attempt and needs neither.
/// `support_urls` are the extra official URLs found that support the source (http/https only). Append-only; returns the row written.
pub fn record_review(
    data_dir: &str,
    scope: &str,
    key: &str,
    result: &str,
    by: &str,
    note: &str,
    graph_container_id: Option<u64>,
    captured_as: Option<&str>,
    support_urls: &[String],
) -> Result<Value, String> {
    record_review_with(data_dir, scope, key, result, by, note, graph_container_id, captured_as, support_urls, &Value::Null)
}

/// `record_review` plus the fields a check made by the meta adds (`law_check`: its task, its walk, the file holding the captured text). The review's own fields win.
#[allow(clippy::too_many_arguments)]
pub(crate) fn record_review_with(
    data_dir: &str,
    scope: &str,
    key: &str,
    result: &str,
    by: &str,
    note: &str,
    graph_container_id: Option<u64>,
    captured_as: Option<&str>,
    support_urls: &[String],
    extra: &Value,
) -> Result<Value, String> {
    if scope.trim().is_empty() || key.trim().is_empty() {
        return Err("a review record needs `scope` and `key` (as listed in the queue)".into());
    }
    if !RESULTS.contains(&result) {
        return Err(format!("result must be one of {}", RESULTS.join(", ")));
    }
    if result != "source_unreachable" {
        if graph_container_id.is_none() {
            return Err("a source is reviewed only once its text is graphed: pass `graph_container_id` (the text graph the check captured); use result `source_unreachable` to record an attempt".into());
        }
        match captured_as {
            Some(c) if CAPTURED_AS.contains(&c) => {}
            _ => return Err(format!("`captured_as` must be one of {} (how the text was captured)", CAPTURED_AS.join(", "))),
        }
    }
    if let Some(bad) = support_urls.iter().find(|u| !(u.starts_with("https://") || u.starts_with("http://")) || u.len() > 2000) {
        return Err(format!("support_urls must be http(s) URLs (got {:.80})", bad));
    }
    let mut row = json!({ "at_ms": now_ms(), "scope": scope.trim().to_lowercase(), "key": key.trim(), "result": result, "by": by, "note": note.chars().take(2000).collect::<String>() });
    if let Some(g) = graph_container_id {
        // the text graph the check captured: the meta loop links the scope's rule set to it (method_graph::wire_legal_text_links_once)
        row["graph_container_id"] = json!(g);
    }
    if let Some(c) = captured_as {
        row["captured_as"] = json!(c);
    }
    if !support_urls.is_empty() {
        row["support_urls"] = json!(support_urls);
    }
    for (k, v) in extra.as_object().into_iter().flatten().filter(|(_, v)| !v.is_null()) {
        if row.get(k).is_none() {
            row[k.as_str()] = v.clone();
        }
    }
    crate::durable_write::append(Path::new(data_dir).join(LOG_FILE), row.to_string());
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("legal_review_{name}_{}_{}", std::process::id(), now_ms()));
        std::fs::create_dir_all(p.join("national")).unwrap();
        p
    }

    #[test]
    fn dates_parse_and_urls_are_found() {
        assert_eq!(iso_days("1970-01-02"), Some(1));
        assert_eq!(iso_days("2026-11-15 (texts drafted)").map(|d| d > 20000), Some(true));
        assert_eq!(iso_days("not a date"), None);
        assert_eq!(url_of("Ley 172-13 — https://example.gob.do/a/b.pdf)."), Some("https://example.gob.do/a/b.pdf".to_string()));
        assert_eq!(url_of("UDHR Article 12"), None);
        // a published URL with spaces is kept whole; a second URL after "and" is not swallowed; a parenthesised note ends it
        assert_eq!(url_of("Ley 53-07 — https://dgii.gov.do/x/Otras Leyes de Interés/53-07.pdf"), Some("https://dgii.gov.do/x/Otras Leyes de Interés/53-07.pdf".to_string()));
        assert_eq!(url_of("A https://a.org/1.pdf and https://b.org/2.pdf"), Some("https://a.org/1.pdf".to_string()));
        assert_eq!(url_of("ICCPR Art 17 — https://ohchr.org/x (OHCHR material: https://y.org/z.pdf)"), Some("https://ohchr.org/x".to_string()));
        assert_eq!(openable("https://a/b c.pdf"), "https://a/b%20c.pdf");
    }

    #[test]
    fn queue_lists_unchecked_sources_and_a_recorded_check_clears_them_until_overdue() {
        let dir = tmp("q");
        std::fs::write(
            dir.join("global.json"),
            r#"{"rules":[{"scope":"Global","condition":"personal data","action":"Warn","source":"UDHR Article 12 (right to privacy)"}],
                "requirements":[{"key":"k1","title":"T","text":"x","source":"GDPR Art. 1","reviewed":"2026-11-15"}]}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("national/do.json"),
            r#"{"rules":[{"scope":{"National":"DO"},"condition":"personal data","action":"Log","source":"Ley 172-13 — https://example.gob.do/l.pdf","official_source":true,"retrieved_snippet":"s"}]}"#,
        )
        .unwrap();
        let data = tmp("d");
        let dirs = vec![dir.clone()];
        let now = iso_days("2026-11-20").unwrap() as u64 * 86_400_000;
        let q = build_queue(&dirs, data.to_str().unwrap(), now, 90);
        let keys: Vec<String> = q["items"].as_array().unwrap().iter().map(|i| format!("{}|{}", i["scope"].as_str().unwrap(), i["key"].as_str().unwrap())).collect();
        // the UDHR rule has no review, no official flag, no snippet; the DO rule is official + snippet but never re-checked; the requirement was reviewed 5 days ago
        assert!(keys.iter().any(|k| k.starts_with("global|UDHR")), "{keys:?}");
        assert!(keys.iter().any(|k| k == "do|https://example.gob.do/l.pdf"), "{keys:?}");
        assert!(!keys.iter().any(|k| k.contains("requirement:k1")), "a requirement reviewed 5 days ago is not due: {keys:?}");
        let do_item = q["items"].as_array().unwrap().iter().find(|i| i["scope"] == "do").unwrap();
        assert_eq!(do_item["reasons"], json!(["never_re_checked"]));
        assert!(do_item["how"].as_str().unwrap().contains("Use the browser tool to open https://example.gob.do/l.pdf"));
        // far in the future the requirement is overdue
        let later = build_queue(&dirs, data.to_str().unwrap(), now + 200 * 86_400_000, 90);
        assert!(later["items"].as_array().unwrap().iter().any(|i| i["key"] == "requirement:k1" && i["reasons"] == json!(["overdue"])));
        // a recorded check removes the never-checked reason (the DO rule is otherwise complete)
        record_review(data.to_str().unwrap(), "do", "https://example.gob.do/l.pdf", "unchanged", "test", "", Some(7), Some("pdf"), &[]).unwrap();
        // durable_write is asynchronous: write the row directly for the deterministic test
        std::fs::write(data.join(LOG_FILE), format!("{}\n", json!({"at_ms": now, "scope":"do","key":"https://example.gob.do/l.pdf","result":"unchanged","graph_container_id":7}))).unwrap();
        let q2 = build_queue(&dirs, data.to_str().unwrap(), now, 90);
        assert!(!q2["items"].as_array().unwrap().iter().any(|i| i["scope"] == "do"), "{q2}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_law_is_reviewed_by_its_own_dates_not_by_age() {
        let dir = tmp("dates");
        // checked 2026-01-01; three laws: no dates (interval applies), one with a future review date, one whose end date has passed
        std::fs::write(
            dir.join("global.json"),
            r#"{"rules":[
              {"scope":"Global","condition":"a","action":"Log","source":"Plain law https://x.org/a.pdf","official_source":true,"retrieved_snippet":"s"},
              {"scope":"Global","condition":"b","action":"Log","source":"Dated law https://x.org/b.pdf","official_source":true,"retrieved_snippet":"s","review_by":"2027-06-01","effective_from":"2025-01-01"},
              {"scope":"Global","condition":"c","action":"Log","source":"Ended law https://x.org/c.pdf","official_source":true,"retrieved_snippet":"s","repealed_on":"2026-06-01"}]}"#,
        )
        .unwrap();
        let data = tmp("datesd");
        let day = |d: &str| iso_days(d).unwrap() as u64 * 86_400_000;
        let line = |k: &str| format!("{}\n", json!({"at_ms": day("2026-01-01"), "scope":"global","key":k,"result":"unchanged","graph_container_id":1}));
        std::fs::write(data.join(LOG_FILE), [line("https://x.org/a.pdf"), line("https://x.org/b.pdf"), line("https://x.org/c.pdf")].concat()).unwrap();
        let dirs = vec![dir.clone()];
        // 400 days after the check: the plain law is overdue by interval; since 2026-12-31 the dated law is overdue by interval TOO (every source is re-checked by age; its own
        // dates have not reached); the ended law is due by its end date (and by age)
        let q = build_queue(&dirs, data.to_str().unwrap(), day("2027-02-05"), 90);
        let reasons = |key: &str| q["items"].as_array().unwrap().iter().find(|i| i["key"] == key).map(|i| i["reasons"].clone());
        assert_eq!(reasons("https://x.org/a.pdf"), Some(json!(["overdue"])));
        assert_eq!(reasons("https://x.org/b.pdf"), Some(json!(["overdue"])), "a dated law is re-checked by age too: {q}");
        assert_eq!(reasons("https://x.org/c.pdf"), Some(json!(["overdue", "end_date_reached"])));
        // once its review date has passed, the dated law is due for both reasons; once a check is recorded after the date, it clears
        let later = build_queue(&dirs, data.to_str().unwrap(), day("2027-07-01"), 90);
        assert!(later["items"].as_array().unwrap().iter().any(|i| i["key"] == "https://x.org/b.pdf" && i["reasons"] == json!(["overdue", "review_date_reached"])));
        std::fs::write(data.join(LOG_FILE), format!("{}{}", line("https://x.org/b.pdf"), format!("{}\n", json!({"at_ms": day("2027-06-15"), "scope":"global","key":"https://x.org/b.pdf","result":"unchanged","graph_container_id":1})))).unwrap();
        let cleared = build_queue(&dirs, data.to_str().unwrap(), day("2027-07-01"), 90);
        assert!(!cleared["items"].as_array().unwrap().iter().any(|i| i["key"] == "https://x.org/b.pdf"));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_source_is_reviewed_only_when_its_text_is_graphed() {
        let d = "/nonexistent-ozone-test";
        // a read result without the graph it captured is refused
        assert!(record_review(d, "do", "k", "unchanged", "t", "", None, Some("pdf"), &[]).unwrap_err().contains("graphed"));
        // ... and so is one that does not say how the text was captured
        assert!(record_review(d, "do", "k", "unchanged", "t", "", Some(5), None, &[]).is_err());
        assert!(record_review(d, "do", "k", "unchanged", "t", "", Some(5), Some("screenshot"), &[]).is_err());
        // an unreachable source is an attempt: no graph needed
        assert!(record_review(d, "do", "k", "source_unreachable", "t", "", None, None, &[]).is_ok());
        // support URLs must be http(s)
        assert!(record_review(d, "do", "k", "unchanged", "t", "", Some(5), Some("both"), &["javascript:alert(1)".to_string()]).is_err());
    }

    #[test]
    fn an_attempt_without_a_graph_does_not_clear_a_source() {
        let dir = tmp("att");
        std::fs::write(dir.join("national/do.json"), r#"{"rules":[{"scope":{"National":"DO"},"condition":"x","action":"Log","source":"Law https://e.gob.do/l.pdf","official_source":true,"retrieved_snippet":"s"}]}"#).unwrap();
        let data = tmp("attd");
        let day = |d: &str| iso_days(d).unwrap() as u64 * 86_400_000;
        std::fs::write(data.join(LOG_FILE), format!("{}\n", json!({"at_ms": day("2026-11-10"), "scope":"do","key":"https://e.gob.do/l.pdf","result":"source_unreachable"}))).unwrap();
        let q = build_queue(&[dir.clone()], data.to_str().unwrap(), day("2026-11-12"), 90);
        let it = &q["items"].as_array().unwrap()[0];
        assert_eq!(it["reasons"], json!(["never_re_checked"]), "an unreachable attempt leaves the source unreviewed");
        assert_eq!(it["attempts_recorded"], 1);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_record_needs_scope_key_and_a_known_result() {
        assert!(record_review("/nonexistent-ozone-test", "", "k", "unchanged", "t", "", None, None, &[]).is_err());
        assert!(record_review("/nonexistent-ozone-test", "do", "k", "made up", "t", "", None, None, &[]).is_err());
    }
}
