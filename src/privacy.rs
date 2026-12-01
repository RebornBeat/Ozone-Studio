//! PRIVACY INDICATOR SOURCE (E8 / T8 / S13, operator 2026-12-01: "local only is the privacy indicator … one [indicator] for p2p and another
//! for privacy"). Records WHERE every model call actually went, by the jurisdiction classifier's region (`policy::classify_destination`,
//! the same classification the outbound gate uses), and serves a summary for the status bar's PRIVACY chip:
//!   - "local only" ONLY while every model call in the recent window stayed on this device (region `local`);
//!   - otherwise the off-device destinations, each with its label, count and last time.
//! Honest states: no model call yet ≠ local (the summary says "no model calls yet"); an unknown destination is NOT local.
//! Nothing here stores prompt content: region + model label + call kind + time only. In memory (a live indicator, not a ledger).

use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

/// The region the classifier gives to work that stays on this device.
pub const REGION_LOCAL: &str = "local";

struct Entry {
    at_ms: u64,
    region: String,
    label: String,
    kind: &'static str,
}

struct Record {
    recent: VecDeque<Entry>,
    totals: BTreeMap<(String, String), (u64, u64)>, // (region, label) → (count since boot, last ms)
}

static RECORD: Mutex<Option<Record>> = Mutex::new(None);

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// The indicator's recency window (a DISPLAY window: what "recent" means on the chip; nothing is dropped from the totals).
fn window_ms() -> u64 {
    std::env::var("OZONE_PRIVACY_WINDOW_SECS").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(900) * 1000
}

/// Record one model call's destination. `kind` = "model" (pipeline 9) or "agent" (MCP-as-model).
pub fn record_model_destination(region: &str, label: &str, kind: &'static str) {
    let at = now_ms();
    let mut g = RECORD.lock().unwrap_or_else(|e| e.into_inner());
    let r = g.get_or_insert_with(|| Record { recent: VecDeque::new(), totals: BTreeMap::new() });
    r.recent.push_back(Entry { at_ms: at, region: region.to_string(), label: label.to_string(), kind });
    let horizon = at.saturating_sub(window_ms());
    while r.recent.front().map(|e| e.at_ms < horizon).unwrap_or(false) {
        r.recent.pop_front();
    }
    let t = r.totals.entry((region.to_string(), label.to_string())).or_insert((0, 0));
    t.0 += 1;
    t.1 = at;
}

/// The summary the PRIVACY chip renders.
pub fn summary() -> Value {
    let now = now_ms();
    let horizon = now.saturating_sub(window_ms());
    let g = RECORD.lock().unwrap_or_else(|e| e.into_inner());
    let Some(r) = g.as_ref() else {
        return json!({"state": "no_calls_yet", "local_only": Value::Null, "window_secs": window_ms() / 1000, "off_device": [], "local": []});
    };
    let mut off: BTreeMap<(String, String, &'static str), (u64, u64)> = BTreeMap::new();
    let mut local: BTreeMap<(String, &'static str), (u64, u64)> = BTreeMap::new();
    for e in r.recent.iter().filter(|e| e.at_ms >= horizon) {
        if e.region == REGION_LOCAL {
            let v = local.entry((e.label.clone(), e.kind)).or_insert((0, 0));
            v.0 += 1;
            v.1 = v.1.max(e.at_ms);
        } else {
            let v = off.entry((e.region.clone(), e.label.clone(), e.kind)).or_insert((0, 0));
            v.0 += 1;
            v.1 = v.1.max(e.at_ms);
        }
    }
    let recent_n: u64 = off.values().map(|v| v.0).sum::<u64>() + local.values().map(|v| v.0).sum::<u64>();
    let state = if recent_n == 0 { "no_recent_calls" } else if off.is_empty() { "local_only" } else { "off_device" };
    json!({
        "state": state,
        "local_only": if recent_n == 0 { Value::Null } else { json!(off.is_empty()) },
        "window_secs": window_ms() / 1000,
        "off_device": off.iter().map(|((region, label, kind), (n, last))| json!({"region": region, "label": label, "kind": kind, "count": n, "last_ms": last})).collect::<Vec<_>>(),
        "local": local.iter().map(|((label, kind), (n, last))| json!({"label": label, "kind": kind, "count": n, "last_ms": last})).collect::<Vec<_>>(),
        "since_boot": r.totals.iter().map(|((region, label), (n, last))| json!({"region": region, "label": label, "count": n, "last_ms": last})).collect::<Vec<_>>(),
    })
}

/// S12 gap (a): is a keep-warm server URL on THIS device? Only a loopback host is local.
pub fn url_is_loopback(url: &str) -> bool {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let hostport = rest.split('/').next().unwrap_or("");
    let host = if let Some(h) = hostport.strip_prefix('[') { h.split(']').next().unwrap_or("") } else { hostport.split(':').next().unwrap_or("") };
    matches!(host.to_ascii_lowercase().as_str(), "localhost" | "127.0.0.1" | "::1") || host.starts_with("127.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_only_only_while_every_recent_call_stayed_local() {
        // NOTE: process-global record; this test only appends and reads its own labels.
        record_model_destination(REGION_LOCAL, "test-local-bitnet", "model");
        let s = summary();
        assert!(s["local"].as_array().unwrap().iter().any(|e| e["label"] == "test-local-bitnet"));
        record_model_destination("third_country_unverified", "test-remote-api", "model");
        let s = summary();
        assert_eq!(s["state"], "off_device");
        assert_eq!(s["local_only"], json!(false));
        assert!(s["off_device"].as_array().unwrap().iter().any(|e| e["label"] == "test-remote-api"));
    }

    #[test]
    fn only_a_loopback_keep_warm_url_is_local() {
        assert!(url_is_loopback("http://127.0.0.1:18089"));
        assert!(url_is_loopback("http://localhost:8080/v1"));
        assert!(url_is_loopback("http://[::1]:8080"));
        assert!(!url_is_loopback("http://10.0.0.5:8080"));
        assert!(!url_is_loopback("https://gpu.example.org"));
    }
}
