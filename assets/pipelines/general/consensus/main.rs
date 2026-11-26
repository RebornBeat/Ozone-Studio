//! ConsensusPipeline - Pipeline #27
//! Network consensus for sharing methodologies/blueprints.
//! Per spec §20: Voting-based consensus for distributed knowledge.

use serde::{Deserialize, Serialize};

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action")]
pub enum ConsensusInput {
    ProposeMethodology { methodology_id: u64 },
    ProposeBlueprint { blueprint_id: u64 },
    Vote { proposal_id: u64, vote: bool, reason: Option<String> },
    GetProposals { status: Option<String>, limit: Option<u32> },
    GetProposalDetails { proposal_id: u64 },
    WithdrawProposal { proposal_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Proposal { pub proposal_id: u64, pub proposal_type: String, pub item_id: u64, pub proposer: String, pub votes_for: u32, pub votes_against: u32, pub status: String, pub created_at: u64,
    /// 2026-11-26: every vote as cast (time, yes/no, reason) — the counts are derived from these, nothing else
    #[serde(default)] pub votes: Vec<serde_json::Value> }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsensusOutput {
    pub success: bool,
    pub proposal_id: Option<u64>,
    pub proposals: Option<Vec<Proposal>>,
    pub proposal: Option<Proposal>,
    pub error: Option<String>,
}

fn gen_id() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64 }
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() }

/// AUDITED 2026-11-26 (EDITED, uncompiled/untested). The previous bodies returned a canned proposal (proposer "user1", 5 for / 1 against, created 1700000000),
/// minted proposal ids that were never stored, and accepted votes / withdrawals without recording them. Now a REAL local proposal store
/// (`$OZONE_DATA_PATH/consensus/proposals.json`, atomic writes). Doctrine (P2P notify-and-gate): a proposal is NEVER accepted or applied automatically — its
/// status stays `open` until it is withdrawn; votes are recorded evidence for the operator / the gate, not a threshold that acts. The proposer is the local
/// user id when the host passes one (OZONE_USER_ID), else "local" (stated, not a person's name).
fn path() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var("OZONE_DATA_PATH").unwrap_or_else(|_| "./data".to_string())).join("consensus").join("proposals.json") }
fn load() -> Result<Vec<Proposal>, String> { match std::fs::read_to_string(path()) { Ok(t) => serde_json::from_str(&t).map_err(|e| format!("proposal store unreadable: {e}")), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]), Err(e) => Err(e.to_string()) } }
fn save(v: &[Proposal]) -> Result<(), String> { let p = path(); std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?; let t = p.with_extension("json.tmp"); std::fs::write(&t, serde_json::to_string_pretty(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?; std::fs::rename(&t, &p).map_err(|e| e.to_string()) }
fn ok(id: Option<u64>, list: Option<Vec<Proposal>>, one: Option<Proposal>) -> ConsensusOutput { ConsensusOutput { success: true, proposal_id: id, proposals: list, proposal: one, error: None } }
fn err(e: String) -> ConsensusOutput { ConsensusOutput { success: false, proposal_id: None, proposals: None, proposal: None, error: Some(e) } }

fn propose(ps: &mut Vec<Proposal>, kind: &str, item: u64) -> Result<ConsensusOutput, String> {
    if let Some(p) = ps.iter().find(|p| p.proposal_type == kind && p.item_id == item && p.status == "open") { return Ok(err(format!("an open proposal for this {kind} already exists: {}", p.proposal_id))); }
    let p = Proposal { proposal_id: gen_id(), proposal_type: kind.into(), item_id: item, proposer: std::env::var("OZONE_USER_ID").unwrap_or_else(|_| "local".into()), votes_for: 0, votes_against: 0, status: "open".into(), created_at: now(), votes: vec![] };
    let id = p.proposal_id; ps.push(p); save(ps)?; Ok(ok(Some(id), None, None))
}

pub async fn execute(input: ConsensusInput) -> Result<ConsensusOutput, String> {
    let mut ps = load()?;
    match input {
        ConsensusInput::ProposeMethodology { methodology_id: item } => propose(&mut ps, "methodology", item),
        ConsensusInput::ProposeBlueprint { blueprint_id: item } => propose(&mut ps, "blueprint", item),
        ConsensusInput::Vote { proposal_id, vote, reason } => {
            let Some(p) = ps.iter_mut().find(|p| p.proposal_id == proposal_id) else { return Ok(err(format!("proposal {proposal_id} not found"))) };
            if p.status != "open" { return Ok(err(format!("proposal {proposal_id} is {} — votes are recorded only on open proposals", p.status))); }
            p.votes.push(serde_json::json!({"at": now(), "vote": vote, "reason": reason, "voter": std::env::var("OZONE_USER_ID").unwrap_or_else(|_| "local".into())}));
            if vote { p.votes_for += 1 } else { p.votes_against += 1 }
            save(&ps)?; Ok(ok(Some(proposal_id), None, None))
        }
        ConsensusInput::GetProposals { status, limit } => {
            let mut v: Vec<Proposal> = ps.into_iter().filter(|p| status.as_deref().map_or(true, |s| p.status == s)).collect();
            v.sort_by(|a, b| b.created_at.cmp(&a.created_at)); if let Some(l) = limit { v.truncate(l as usize); }   // caller-requested page size, stated by the caller
            Ok(ok(None, Some(v), None))
        }
        ConsensusInput::GetProposalDetails { proposal_id } => match ps.into_iter().find(|p| p.proposal_id == proposal_id) { Some(p) => Ok(ok(Some(proposal_id), None, Some(p))), None => Ok(err(format!("proposal {proposal_id} not found"))) },
        ConsensusInput::WithdrawProposal { proposal_id } => {
            let Some(p) = ps.iter_mut().find(|p| p.proposal_id == proposal_id) else { return Ok(err(format!("proposal {proposal_id} not found"))) };
            p.status = "withdrawn".into(); save(&ps)?; Ok(ok(Some(proposal_id), None, None))
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    for i in 1..args.len() { if args[i] == "--input" && i + 1 < args.len() { input_json = ozone_input_arg(&args[i + 1]); } }
    let input: ConsensusInput = serde_json::from_str(&input_json).unwrap_or_else(|e| { eprintln!("Parse error: {}", e); std::process::exit(1); });
    let rt = tokio::runtime::Runtime::new().unwrap();
    match rt.block_on(execute(input)) {
        Ok(o) => println!("{}", serde_json::to_string(&o).unwrap()),
        Err(e) => { println!("{}", serde_json::json!({"success": false, "error": e})); std::process::exit(1); }
    }
}

/// `--input @<path>`: the host stages oversize inputs (> 100 KB) in a file because a
/// single argv string is capped at 128 KiB (E2BIG). Plain values pass through unchanged.
#[allow(dead_code)]
fn ozone_input_arg(raw: &str) -> String {
    match raw.strip_prefix('@') {
        Some(path) if std::path::Path::new(path).is_file() => std::fs::read_to_string(path).unwrap_or_else(|e| {
            eprintln!("Failed to read staged input {}: {}", path, e);
            std::process::exit(1);
        }),
        _ => raw.to_string(),
    }
}
