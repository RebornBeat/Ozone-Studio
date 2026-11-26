//! DeviceRegisterPipeline - Pipeline #34
//! Register and manage devices for multi-device support.

use serde::{Deserialize, Serialize};

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action")]
pub enum DeviceRegInput {
    Register { device_name: String, device_type: String },
    Unregister { device_id: u64 },
    List,
    GetCurrent,
    SetPrimary { device_id: u64 },
    UpdateName { device_id: u64, name: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo { pub device_id: u64, pub name: String, pub device_type: String, pub is_primary: bool, pub last_seen: u64, pub is_current: bool,
    /// 2026-11-26: the machine this record belongs to (/etc/machine-id, else the hostname) — how "current" is decided; absent if neither is readable
    #[serde(default)] pub machine_key: Option<String> }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceRegOutput {
    pub success: bool,
    pub device_id: Option<u64>,
    pub device: Option<DeviceInfo>,
    pub devices: Option<Vec<DeviceInfo>>,
    pub error: Option<String>,
}

fn gen_id() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64 }
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() }

/// AUDITED 2026-11-26 (EDITED, uncompiled/untested). The previous bodies returned a canned "Desktop" (List, GetCurrent), minted an id that was never stored
/// (Register) and answered success to Unregister / SetPrimary / UpdateName without doing anything. Now a REAL registry: `$OZONE_DATA_PATH/devices/devices.json`
/// (atomic write). The current device is the record whose machine_key equals this machine's key; nothing is invented when there is none.
fn store_path() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var("OZONE_DATA_PATH").unwrap_or_else(|_| "./data".to_string())).join("devices").join("devices.json") }
fn machine_key() -> Option<String> {
    std::fs::read_to_string("/etc/machine-id").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
        .or_else(|| std::env::var("HOSTNAME").ok().filter(|s| !s.is_empty()))
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
}
fn load() -> Result<Vec<DeviceInfo>, String> { match std::fs::read_to_string(store_path()) { Ok(t) => serde_json::from_str(&t).map_err(|e| format!("device registry unreadable: {e}")), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]), Err(e) => Err(e.to_string()) } }
fn save(v: &[DeviceInfo]) -> Result<(), String> {
    let p = store_path(); std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    let tmp = p.with_extension("json.tmp"); std::fs::write(&tmp, serde_json::to_string_pretty(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?; std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}
fn mark_current(mut v: Vec<DeviceInfo>) -> Vec<DeviceInfo> { let k = machine_key(); for d in v.iter_mut() { d.is_current = k.is_some() && d.machine_key == k; } v }
fn out(device_id: Option<u64>, device: Option<DeviceInfo>, devices: Option<Vec<DeviceInfo>>) -> DeviceRegOutput { DeviceRegOutput { success: true, device_id, device, devices, error: None } }
fn fail(e: String) -> DeviceRegOutput { DeviceRegOutput { success: false, device_id: None, device: None, devices: None, error: Some(e) } }

pub async fn execute(input: DeviceRegInput) -> Result<DeviceRegOutput, String> {
    let mut devs = load()?;
    match input {
        DeviceRegInput::Register { device_name, device_type } => {
            let key = machine_key();
            if let Some(existing) = devs.iter_mut().find(|d| key.is_some() && d.machine_key == key) { existing.name = device_name; existing.device_type = device_type; existing.last_seen = now(); let d = existing.clone(); save(&devs)?; return Ok(out(Some(d.device_id), Some(DeviceInfo { is_current: true, ..d }), None)); }
            let first = devs.is_empty();
            let d = DeviceInfo { device_id: gen_id(), name: device_name, device_type, is_primary: first, last_seen: now(), is_current: key.is_some(), machine_key: key };
            devs.push(d.clone()); save(&devs)?;
            Ok(out(Some(d.device_id), Some(d), None))
        }
        DeviceRegInput::Unregister { device_id } => { let n = devs.len(); devs.retain(|d| d.device_id != device_id); if devs.len() == n { return Ok(fail(format!("device {device_id} is not registered"))); } save(&devs)?; Ok(out(Some(device_id), None, None)) }
        DeviceRegInput::List => Ok(out(None, None, Some(mark_current(devs)))),
        DeviceRegInput::GetCurrent => {
            let devs = mark_current(devs);
            match devs.into_iter().find(|d| d.is_current) { Some(d) => Ok(out(Some(d.device_id), Some(d), None)), None => Ok(fail(if machine_key().is_none() { "this machine has no readable machine id or hostname, so the current device cannot be identified".into() } else { "this machine is not registered (Register it first)".into() })) }
        }
        DeviceRegInput::SetPrimary { device_id } => { if !devs.iter().any(|d| d.device_id == device_id) { return Ok(fail(format!("device {device_id} is not registered"))); } for d in devs.iter_mut() { d.is_primary = d.device_id == device_id; } save(&devs)?; Ok(out(Some(device_id), None, None)) }
        DeviceRegInput::UpdateName { device_id, name } => { match devs.iter_mut().find(|d| d.device_id == device_id) { Some(d) => { d.name = name; } None => return Ok(fail(format!("device {device_id} is not registered"))) } save(&devs)?; Ok(out(Some(device_id), None, None)) }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    for i in 1..args.len() { if args[i] == "--input" && i + 1 < args.len() { input_json = ozone_input_arg(&args[i + 1]); } }
    let input: DeviceRegInput = serde_json::from_str(&input_json).unwrap_or_else(|e| { eprintln!("Parse error: {}", e); std::process::exit(1); });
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
