//! URLLinkPipeline - Pipeline #31
//! Link URLs to projects. Content is extracted and indexed, not copied.
//!
//! STORAGE: Persists URL references to JSON files in the data directory
//! Called FROM WorkspaceTab UI - does NOT need its own tab

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::fs;

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;

// Same real-ZSEI-over-HTTP pattern as text/code modality, file_link, and
// context_aggregation.
fn ozone_host() -> String {
    std::env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string())
}

async fn zsei_query(query: serde_json::Value) -> Result<serde_json::Value, String> {
    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{}/zsei/query", ozone_host())).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default()).header("x-ozone-origin", std::env::var("OZONE_ORIGIN").unwrap_or_default()).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
        .json(&serde_json::json!({"query": query, "session_token": ""}))
        .send()
        .await
        .map_err(|e| format!("zsei query request failed: {}", e))?;
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("zsei query response parse failed: {}", e))?;
    if body.get("success").and_then(|s| s.as_bool()) != Some(true) {
        return Err(body
            .get("error")
            .and_then(|e| e.as_str())
            .unwrap_or("zsei query failed")
            .to_string());
    }
    Ok(body.get("result").cloned().unwrap_or(serde_json::Value::Null))
}

/// Real ZSEI graph wiring for a URL link (task 64) — see file_link's
/// identical helper for the full design rationale. root=71
/// (EXTERNAL_URLS_ROOT_ID) is the fallback parent.
///
/// CALLER CONTRACT (2026-10-18, linkparent fix): `graph_parent_id` should be
/// the caller-resolved REAL ZSEI container id for the owning project when
/// known (see `URLLinkInput::Link`/`LinkMultiple`'s `zsei_parent_id`
/// field), falling back to the flat `project_id` only when no real
/// container id is available — see file_link's identical helper doc for
/// why the flat id alone silently orphaned every linked URL from the graph.
async fn link_reference_to_graph(
    graph_parent_id: u64,
    fallback_root: u64,
    container_type: &str,
    provenance: &str,
    name: String,
    keywords: Vec<String>,
) -> Option<u64> {
    let now = chrono::Utc::now().timestamp() as u64;
    let parent_id = if graph_parent_id != 0 { graph_parent_id } else { fallback_root };
    let container = serde_json::json!({
        "global_state": { "container_id": 0, "child_count": 0, "version": 1, "parent_id": 0, "child_ids": [] },
        "local_state": {
            "metadata": {
                "container_type": container_type,
                "modality": "Unknown",
                "created_at": now,
                "updated_at": now,
                "provenance": provenance,
                "permissions": 0,
                "owner_id": 0,
                "name": name,
                "materialized_path": null
            },
            "context": {
                "categories": [],
                "methodologies": [],
                "keywords": keywords,
                "topics": [],
                "relationships": [],
                "learned_associations": [],
                "embedding": null
            },
            "storage": { "db_shard_id": null, "vector_index_ref": null, "object_store_path": null, "compression_type": "None" },
            "hints": { "access_frequency": 0, "hotness_score": 0.0, "last_accessed": 0, "centroid": null, "ml_prediction_weight": 0.0 },
            "integrity": { "content_hash": vec![0u8; 32], "semantic_fingerprint": [], "last_verified": now, "integrity_score": 1.0, "version_history": [] },
            "file_context": null,
            "code_context": null,
            "text_context": null,
            "external_ref": null
        }
    });

    let result = zsei_query(serde_json::json!({
        "CreateContainer": { "parent_id": parent_id, "container": container }
    }))
    .await
    .ok()?;
    let container_id = result.get("ContainerID").and_then(|v| v.as_u64())?;

    if graph_parent_id != 0 {
        link_relation_both_ways(graph_parent_id, container_id).await;
    }

    Some(container_id)
}

/// Best-effort bidirectional Relation edge — see file_link's identical
/// helper for the full design rationale.
async fn link_relation_both_ways(project_id: u64, ref_container_id: u64) {
    for (from_id, to_id, relation_type) in [
        (project_id, ref_container_id, "Contains"),
        (ref_container_id, project_id, "PartOf"),
    ] {
        let existing = match zsei_query(serde_json::json!({ "GetContainer": { "container_id": from_id } })).await {
            Ok(v) => v,
            Err(_) => continue,
        };
        let container_json = existing.get("Container").cloned().unwrap_or(existing);
        let context = match container_json.pointer("/local_state/context") {
            Some(c) => c.clone(),
            None => continue,
        };
        let mut relationships: Vec<serde_json::Value> =
            context.get("relationships").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let already = relationships.iter().any(|r| r.get("target_id").and_then(|v| v.as_u64()) == Some(to_id));
        if already {
            continue;
        }
        relationships.push(serde_json::json!({
            "target_id": to_id,
            "relation_type": relation_type,
            "discovered_via": "Manual"
        }));
        let mut updated_context = context.clone();
        updated_context["relationships"] = serde_json::Value::Array(relationships);
        let _ = zsei_query(serde_json::json!({
            "UpdateContainer": {
                "container_id": from_id,
                "updates": { "metadata": null, "context": updated_context, "storage": null, "hints": null }
            }
        }))
        .await;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action")]
pub enum URLLinkInput {
    /// Link a single URL to a project
    Link {
        project_id: u64,
        url: String,
        analyze: bool,
        /// Real ZSEI container id for the owning project
        /// (`Project.zsei_container_id`, sourced from workspace_tab's
        /// ListProjects/GetProject), when the caller has one in scope.
        /// 2026-10-18 (linkparent fix): used as the real graph parent
        /// instead of the flat `project_id` above when present — see
        /// `link_reference_to_graph`'s doc comment. `#[serde(default)]` so
        /// a caller that doesn't send this field gets exactly today's
        /// fallback-to-flat-project_id behavior.
        #[serde(default)]
        zsei_parent_id: Option<u64>,
    },
    /// Link multiple URLs to a project
    LinkMultiple {
        project_id: u64,
        urls: Vec<String>,
        analyze: bool,
        /// See `Link`'s `zsei_parent_id` doc — same real-container-id
        /// override, applied to every URL in this batch.
        #[serde(default)]
        zsei_parent_id: Option<u64>,
    },
    /// Unlink a URL from a project
    Unlink { project_id: u64, url_ref_id: u64 },
    /// Refresh URL status (check reachability, update content)
    Refresh { url_ref_id: u64 },
    /// Get URL reference status
    GetStatus { url_ref_id: u64 },
    /// List all URL references for a project
    ListURLs { project_id: u64 },
}

/// URL reference info - stored and returned
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct URLRefInfo {
    pub id: u64,          // Use 'id' for consistency
    pub project_id: u64,
    pub url: String,
    pub title: Option<String>,
    pub domain: String,
    /// `None` = never checked (was assumed reachable)
    #[serde(default)]
    pub reachable: Option<bool>,
    pub last_fetched: u64,
    pub content_extracted: bool,
    pub created_at: u64,
    /// The real ZSEI URLReference container this link was also wired to
    /// (task 64). `#[serde(default)]` so urls_<id>.json written before
    /// this field existed still deserialize (as None).
    #[serde(default)]
    pub zsei_container_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct URLLinkOutput {
    pub success: bool,
    pub url_ref: Option<URLRefInfo>,
    pub url_refs: Option<Vec<URLRefInfo>>,
    pub error: Option<String>,
}

// ============================================================================
// Storage Layer
// ============================================================================

fn storage_path() -> PathBuf {
    let base = std::env::var("OZONE_DATA_PATH")
        .unwrap_or_else(|_| "./data".to_string());
    PathBuf::from(base).join("workspaces")
}

fn load_url_refs(project_id: u64) -> Vec<URLRefInfo> {
    let path = storage_path().join(format!("urls_{}.json", project_id));
    if path.exists() {
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(mut refs) = serde_json::from_str::<Vec<URLRefInfo>>(&content) {
                // records written before 2026-12-14 marked unfetched links reachable
                for r in refs.iter_mut().filter(|r| r.last_fetched == 0) { r.reachable = None; }
                return refs;
            }
        }
    }
    vec![]
}

fn save_url_refs(project_id: u64, refs: &[URLRefInfo]) -> Result<(), String> {
    let dir = storage_path();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create dir: {}", e))?;
    let path = dir.join(format!("urls_{}.json", project_id));
    let content = serde_json::to_string_pretty(refs)
        .map_err(|e| format!("Failed to serialize: {}", e))?;
    fs::write(&path, content).map_err(|e| format!("Failed to write: {}", e))?;
    Ok(())
}

fn generate_id() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64 % 10_000_000_000
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Extract domain from URL
fn extract_domain(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .split('/')
        .next()
        .unwrap_or("unknown")
        .to_string()
}

/// Create a URLRefInfo from a URL with optional content fetching
fn create_url_ref(project_id: u64, url: &str, analyze: bool) -> URLRefInfo {
    let domain = extract_domain(url);
    
    let (title, reachable, content_extracted) = if analyze {
        // Actually fetch the URL
        match fetch_url_content(url) {
            Ok((fetched_title, _content)) => {
                (fetched_title, Some(true), true)
            }
            Err(_) => (None, Some(false), false)
        }
    } else {
        (None, None, false) // not fetched: health unknown
    };
    
    URLRefInfo {
        id: generate_id(),
        project_id,
        url: url.to_string(),
        title,
        domain,
        reachable,
        last_fetched: if analyze { now() } else { 0 },
        content_extracted,
        created_at: now(),
        // Wired to the real graph at link time (task 64); None until
        // link_reference_to_graph fills it in.
        zsei_container_id: None,
    }
}

/// Fetch URL content using curl
/// A status of 400 or above is a failure (curl alone reports an error page as success). No `<title>` = no title.
fn fetch_url_content(url: &str) -> Result<(Option<String>, String), String> {
    use std::process::Command;
    
    // Use curl to fetch the page
    let output = Command::new("curl")
        .args([
            "-sfL",                   // Silent, fail on HTTP errors, follow redirects
            "-A", "Mozilla/5.0 OzoneStudio/0.4",  // User agent
            "--connect-timeout", "10",  // 10 second timeout
            "--max-time", "30",         // 30 second max
            url
        ])
        .output()
        .map_err(|e| format!("Failed to fetch URL: {}", e))?;
    
    if !output.status.success() {
        return Err("URL fetch failed".to_string());
    }
    
    let html = String::from_utf8_lossy(&output.stdout).to_string();
    
    // Extract title from HTML
    let title = extract_title_from_html(&html);
    
    // Clean content (remove HTML tags for basic text)
    let content = extract_text_from_html(&html);
    
    Ok((title, content))
}

/// Extract title from HTML
fn extract_title_from_html(html: &str) -> Option<String> {
    let lower = html.to_lowercase();
    let start = lower.find("<title>")?;
    let end = lower.find("</title>")?;
    if start < end {
        Some(html[start + 7..end].trim().to_string())
    } else {
        None
    }
}

/// Extract text content from HTML (basic tag stripping)
fn extract_text_from_html(html: &str) -> String {
    let mut result = html.to_string();
    
    // Remove script and style tags
    while let Some(start) = result.to_lowercase().find("<script") {
        if let Some(end) = result.to_lowercase()[start..].find("</script>") {
            result = format!("{}{}", &result[..start], &result[start + end + 9..]);
        } else { break; }
    }
    while let Some(start) = result.to_lowercase().find("<style") {
        if let Some(end) = result.to_lowercase()[start..].find("</style>") {
            result = format!("{}{}", &result[..start], &result[start + end + 8..]);
        } else { break; }
    }
    
    // Remove HTML tags
    let mut text = String::new();
    let mut in_tag = false;
    for c in result.chars() {
        match c {
            '<' => in_tag = true,
            '>' => { in_tag = false; text.push(' '); }
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    
    // Clean whitespace
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ============================================================================
// Pipeline Execution
// ============================================================================

pub async fn execute(input: URLLinkInput) -> Result<URLLinkOutput, String> {
    match input {
        URLLinkInput::Link { project_id, url, analyze, zsei_parent_id } => {
            // Validate URL format
            if !url.starts_with("http://") && !url.starts_with("https://") {
                return Ok(URLLinkOutput {
                    success: false,
                    url_ref: None,
                    url_refs: None,
                    error: Some("URL must start with http:// or https://".to_string()),
                });
            }
            
            let mut refs = load_url_refs(project_id);
            
            // Check if already linked
            if refs.iter().any(|r| r.url == url) {
                return Ok(URLLinkOutput {
                    success: false,
                    url_ref: None,
                    url_refs: None,
                    error: Some("URL already linked to this project".to_string()),
                });
            }
            
            let mut url_ref = create_url_ref(project_id, &url, analyze);

            // analyze=true will fetch content in create_url_ref

            // Real graph wiring (task 64) — a genuine URLReference
            // container + bidirectional Relation edge with the project.
            let keywords: Vec<String> = vec![url_ref.domain.to_lowercase()];
            // 2026-10-18 (linkparent fix): prefer the caller-resolved real
            // ZSEI container id for the project over the flat project_id —
            // see link_reference_to_graph's doc comment.
            let graph_parent_id = zsei_parent_id.filter(|&id| id != 0).unwrap_or(project_id);
            url_ref.zsei_container_id = link_reference_to_graph(
                graph_parent_id,
                71, // EXTERNAL_URLS_ROOT_ID
                "URLReference",
                "url_link_pipeline",
                format!("URL: {}", url_ref.url),
                keywords,
            )
            .await;

            refs.push(url_ref.clone());
            save_url_refs(project_id, &refs)?;

            Ok(URLLinkOutput {
                success: true,
                url_ref: Some(url_ref),
                url_refs: None,
                error: None,
            })
        }
        
        URLLinkInput::LinkMultiple { project_id, urls, analyze, zsei_parent_id } => {
            let mut refs = load_url_refs(project_id);
            let mut new_refs = vec![];
            // 2026-10-18 (linkparent fix): resolved once for the whole
            // batch — see link_reference_to_graph's doc comment.
            let graph_parent_id = zsei_parent_id.filter(|&id| id != 0).unwrap_or(project_id);

            for url in urls {
                // Validate URL format
                if !url.starts_with("http://") && !url.starts_with("https://") {
                    continue;
                }
                
                // Skip if already linked
                if refs.iter().any(|r| r.url == url) {
                    continue;
                }
                
                let mut url_ref = create_url_ref(project_id, &url, analyze);
                let keywords: Vec<String> = vec![url_ref.domain.to_lowercase()];
                url_ref.zsei_container_id = link_reference_to_graph(
                    graph_parent_id,
                    71,
                    "URLReference",
                    "url_link_pipeline",
                    format!("URL: {}", url_ref.url),
                    keywords,
                )
                .await;
                refs.push(url_ref.clone());
                new_refs.push(url_ref);
            }
            
            save_url_refs(project_id, &refs)?;
            
            Ok(URLLinkOutput {
                success: true,
                url_ref: None,
                url_refs: Some(new_refs),
                error: None,
            })
        }
        
        URLLinkInput::Unlink { project_id, url_ref_id } => {
            let mut refs = load_url_refs(project_id);
            let initial_len = refs.len();
            let zsei_container_id = refs.iter().find(|r| r.id == url_ref_id).and_then(|r| r.zsei_container_id);
            refs.retain(|r| r.id != url_ref_id);

            if refs.len() < initial_len {
                save_url_refs(project_id, &refs)?;
                if let Some(container_id) = zsei_container_id {
                    let _ = zsei_query(serde_json::json!({
                        "DeleteContainer": { "container_id": container_id }
                    }))
                    .await;
                }
                Ok(URLLinkOutput {
                    success: true,
                    url_ref: None,
                    url_refs: None,
                    error: None,
                })
            } else {
                Ok(URLLinkOutput {
                    success: false,
                    url_ref: None,
                    url_refs: None,
                    error: Some("URL reference not found".to_string()),
                })
            }
        }
        
        URLLinkInput::Refresh { url_ref_id } => {
            // Find the URL ref across all projects
            let dir = storage_path();
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        if name.starts_with("urls_") && name.ends_with(".json") {
                            if let Ok(content) = fs::read_to_string(&path) {
                                if let Ok(mut refs) = serde_json::from_str::<Vec<URLRefInfo>>(&content) {
                                    if let Some(url_ref) = refs.iter_mut().find(|r| r.id == url_ref_id) {
                                        // Actually fetch the URL to refresh
                                        match fetch_url_content(&url_ref.url) {
                                            Ok((title, _content)) => {
                                                url_ref.title = title;
                                                url_ref.last_fetched = now();
                                                url_ref.reachable = Some(true);
                                                url_ref.content_extracted = true;
                                            }
                                            Err(_) => {
                                                url_ref.last_fetched = now();
                                                url_ref.reachable = Some(false);
                                                url_ref.content_extracted = false;
                                            }
                                        }
                                        
                                        // Clone out of the mutable borrow
                                        // before serializing the vec.
                                        let updated = url_ref.clone();

                                        // Save updated refs
                                        let content = serde_json::to_string_pretty(&refs)
                                            .map_err(|e| e.to_string())?;
                                        fs::write(&path, content).map_err(|e| e.to_string())?;

                                        return Ok(URLLinkOutput {
                                            success: true,
                                            url_ref: Some(updated),
                                            url_refs: None,
                                            error: None,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
            
            Ok(URLLinkOutput {
                success: false,
                url_ref: None,
                url_refs: None,
                error: Some("URL reference not found".to_string()),
            })
        }
        
        URLLinkInput::GetStatus { url_ref_id } => {
            // Find the URL ref
            let dir = storage_path();
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        if name.starts_with("urls_") && name.ends_with(".json") {
                            if let Ok(content) = fs::read_to_string(&path) {
                                if let Ok(refs) = serde_json::from_str::<Vec<URLRefInfo>>(&content) {
                                    if let Some(url_ref) = refs.iter().find(|r| r.id == url_ref_id) {
                                        return Ok(URLLinkOutput {
                                            success: true,
                                            url_ref: Some(url_ref.clone()),
                                            url_refs: None,
                                            error: None,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
            
            Ok(URLLinkOutput {
                success: false,
                url_ref: None,
                url_refs: None,
                error: Some("URL reference not found".to_string()),
            })
        }
        
        URLLinkInput::ListURLs { project_id } => {
            let refs = load_url_refs(project_id);
            Ok(URLLinkOutput {
                success: true,
                url_ref: None,
                url_refs: Some(refs),
                error: None,
            })
        }
    }
}

/// See file_link's identical helper for the full rationale — real
/// orchestrator calls pass the {data, context} envelope, which the
/// previous bare serde_json::from_str(&input_json) here never unwrapped.
fn parse_cli_input<T: serde::de::DeserializeOwned>() -> Result<T, String> {
    let args: Vec<String> = std::env::args().collect();
    let mut input_json: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--input" && i + 1 < args.len() {
            input_json = Some(args[i + 1].strip_prefix('@').and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_else(|| args[i + 1].clone()) /* `@path`: an input over 100 KB is staged in a file by the host */);
            i += 2;
        } else {
            i += 1;
        }
    }
    let raw = match input_json {
        Some(s) => s,
        None => {
            use std::io::Read;
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf).map_err(|e| e.to_string())?;
            buf
        }
    };
    let v: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let inner = v.get("data").cloned().unwrap_or(v);
    serde_json::from_value(inner).map_err(|e| e.to_string())
}

fn main() {
    let input: URLLinkInput = parse_cli_input().unwrap_or_else(|e| {
        eprintln!("Parse error: {}", e);
        std::process::exit(1);
    });
    let rt = tokio::runtime::Runtime::new().unwrap();
    match rt.block_on(execute(input)) {
        Ok(o) => println!("{}", serde_json::to_string(&o).unwrap()),
        Err(e) => {
            println!("{}", serde_json::json!({"success": false, "error": e}));
            std::process::exit(1);
        }
    }
}
