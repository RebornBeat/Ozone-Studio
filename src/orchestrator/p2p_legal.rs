//! LEGAL CONNECTION CHECK for a P2P peer (operator 2026-11-16: "once it identifies the need for a shared P2P or EU P2P connection it should ask to
//! identify with what legality it already has there … identify the agreements to be met to connect … then sync U.N./global laws with both first").
//!
//! A peer's jurisdiction is not discovered (peers carry no region today): the operator names it when approving the peer (`POST /network/approve-peer
//! {peer_id, region}`). The check then reports, deterministically and without a model call:
//!   * which jurisdictions apply to that connection (global always, the region and what it extends);
//!   * what legal content THIS instance already holds for each (the content file and its rule count), and what it lacks;
//!   * the requirements that would apply once the region is in play, and which of them are not accepted yet;
//!   * the sync plan: U.N./global rule sets first, then the region's, as `jurisdiction_rule_set` marketplace items (manifests; the receiving side
//!     stages them and its own operator decides: nothing is auto-applied).
//! The approval route uses it: unaccepted requirements HOLD the approval (an awaiting item names them); the region joins the policy's
//! `nexus_jurisdictions` so the operator can accept those requirements; once all are accepted the same call approves the peer.

use super::jurisdiction::policy::{self, JurisdictionPolicy};
use super::jurisdiction::requirements;
use serde_json::{json, Value};

/// Same label rule the content loader uses: a short ASCII label (`eu`, `us-ca`, `do`).
fn valid_region(r: &str) -> bool {
    !r.is_empty() && r.len() <= 64 && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The legal connection report for a peer in `region`, from this instance's own content and policy.
pub fn connection_check(policy: &JurisdictionPolicy, region: &str) -> Result<Value, String> {
    let region = region.trim().to_lowercase();
    if !valid_region(&region) {
        return Err("`region` must be a short jurisdiction label such as eu, us, de or us-ca".into());
    }
    let jurisdictions = requirements::applicable_jurisdictions(instance_region_or_none().as_deref(), &[region.clone()]);
    let mut held: Vec<Value> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    for j in &jurisdictions {
        match requirements::content_summary(j) {
            Some((rules, reqs)) => held.push(json!({ "jurisdiction": j, "rules": rules, "requirements_declared": reqs })),
            None => missing.push(j.clone()),
        }
    }
    let agreements = policy::load_agreements();
    let eff = requirements::effective_requirements(policy, instance_region_or_none().as_deref(), &[region.clone()]);
    let mut reqs: Vec<Value> = Vec::new();
    let mut unaccepted: Vec<String> = Vec::new();
    for r in eff.iter().filter(|r| r.enforcement != "warn") {
        let accepted = requirements::is_accepted(r, &agreements);
        if !accepted {
            unaccepted.push(r.key.clone());
        }
        reqs.push(json!({ "key": r.key, "title": r.title, "jurisdiction": r.jurisdiction, "enforcement": r.enforcement, "applies": r.applies, "accepted": accepted }));
    }
    // global first, then the rest, for both sides
    let mut order: Vec<&String> = jurisdictions.iter().filter(|j| j.as_str() == "global").collect();
    order.extend(jurisdictions.iter().filter(|j| j.as_str() != "global"));
    let sync_plan: Vec<Value> = order
        .iter()
        .enumerate()
        .map(|(i, j)| json!({ "step": i + 1, "jurisdiction": j, "item_type": "jurisdiction_rule_set", "we_hold_it": !missing.contains(j), "note": if j.as_str() == "global" { "U.N.-level rules are shared with the peer first, and theirs received first" } else { "then this jurisdiction's rules, both ways" } }))
        .collect();
    Ok(json!({
        "region": region,
        "applicable_jurisdictions": jurisdictions,
        "legal_content_we_hold": held,
        "legal_content_we_lack": missing,
        "requirements": reqs,
        "unaccepted_requirements": unaccepted,
        "ready_to_connect": unaccepted.is_empty() && missing.is_empty(),
        "sync_plan": sync_plan,
        "note": "engineering input, not legal advice; peers are never auto-applied: the receiving side stages what it receives and its operator decides",
    }))
}

fn instance_region_or_none() -> Option<String> {
    requirements::instance_region()
}

/// Make the peer's region part of this instance's policy (`nexus_jurisdictions`) so its requirements apply and can be accepted. Versioned save;
/// returns whether the policy changed.
pub fn add_region_to_nexus(region: &str, by: &str) -> Result<bool, String> {
    let region = region.trim().to_lowercase();
    if !valid_region(&region) {
        return Err("invalid region label".into());
    }
    let mut p = policy::load_policy();
    if p.nexus_jurisdictions.iter().any(|r| r == &region) {
        return Ok(false);
    }
    p.nexus_jurisdictions.push(region);
    policy::save_policy(p, by, "p2p connection").map(|_| true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_eu_peer_brings_the_eu_requirements_and_a_global_first_sync_plan() {
        let p = policy::shipped_defaults();
        let r = connection_check(&p, "eu").expect("check");
        let juris: Vec<String> = r["applicable_jurisdictions"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
        assert!(juris.contains(&"global".to_string()) && juris.contains(&"eu".to_string()));
        let keys: Vec<&str> = r["requirements"].as_array().unwrap().iter().map(|x| x["key"].as_str().unwrap()).collect();
        assert!(keys.contains(&"peer-exposure") && keys.contains(&"transfer-awareness"), "{keys:?}");
        assert_eq!(r["sync_plan"][0]["jurisdiction"], "global", "U.N./global is synced first");
        assert!(!r["unaccepted_requirements"].as_array().unwrap().is_empty() || r["ready_to_connect"] == true);
    }

    #[test]
    fn a_bad_region_label_is_refused() {
        let p = policy::shipped_defaults();
        assert!(connection_check(&p, "../etc").is_err());
        assert!(connection_check(&p, "").is_err());
    }
}
