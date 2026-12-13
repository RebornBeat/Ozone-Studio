//! Connect-model integration tests: a pipeline registers itself over HTTP,
//! the executor dispatches to it remote-FIRST (never spawning), and
//! deregistration falls back cleanly.

use ozone_studio::pipeline::{PipelineExecutor, RemotePipelines};
use ozone_studio::types::pipeline::{ExecutionID, PipelineInput};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;

/// One-shot HTTP responder: consumes exactly one POST and replies with a
/// canned JSON output object (the same contract a real pipeline serves).
fn spawn_canned_pipeline_server(response_json: String) -> (String, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let addr = listener.local_addr().expect("local addr");

    let handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = vec![0u8; 65536];
            let _ = stream.read(&mut buf);
            let body = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response_json.len(),
                response_json
            );
            let _ = stream.write_all(body.as_bytes());
            let _ = stream.flush();
        }
    });

    (format!("http://{addr}/execute"), handle)
}

fn test_executor() -> PipelineExecutor {
    let tmp = std::env::temp_dir().join(format!("oz-remote-test-{}", std::process::id()));
    std::fs::create_dir_all(tmp.join("builtin")).unwrap();
    std::fs::create_dir_all(tmp.join("custom")).unwrap();
    let config = ozone_studio::config::PipelineConfig {
        builtin_path: tmp.join("builtin").to_string_lossy().to_string(),
        custom_path: tmp.join("custom").to_string_lossy().to_string(),
        max_concurrent_pipelines: 4,
        index_path: tmp.join("no-index.json").to_string_lossy().to_string(),
        ..Default::default()
    };
    PipelineExecutor::new(&config).expect("executor")
}

#[tokio::test]
async fn register_execute_and_count() {
    let executor = test_executor();
    let remotes: std::sync::Arc<RemotePipelines> = executor.remote_pipelines();

    let (url, server) = spawn_canned_pipeline_server(
        r#"{"success": true, "result": "remote-worked"}"#.to_string(),
    );

    // The pipeline "connects": it announces itself.
    let entry = remotes.register(999, "test-remote".to_string(), url, vec![]).await;
    assert_eq!(entry.pipeline_id, 999);

    // Host dispatch lands on the remote, not on a spawn path.
    let input = PipelineInput {
        data: HashMap::new(),
        context: Default::default(),
    };
    let output = remotes
        .execute(999, &input, ExecutionID::new(), None)
        .await
        .expect("remote dispatch");

    assert!(output.success);
    assert_eq!(
        output.data.get("result"),
        Some(&serde_json::json!("remote-worked"))
    );

    let listed = remotes.list().await;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].call_count, 1);

    server.join().expect("responder thread");
}

#[tokio::test]
async fn deregister_falls_back_to_absent() {
    let remotes = RemotePipelines::new();

    remotes
        .register(1000, "gone-soon".to_string(), "http://127.0.0.1:1/x".to_string(), vec![])
        .await;
    assert!(remotes.deregister(1000).await);
    assert!(!remotes.deregister(1000).await); // second deregister: nothing there
    assert!(remotes.get(1000).await.is_none());
    assert!(remotes.is_empty().await);

    // Dispatch with no registration is an Err (executor would fall back to spawn).
    let input = PipelineInput {
        data: HashMap::new(),
        context: Default::default(),
    };
    assert!(remotes.execute(1000, &input, ExecutionID::new(), None).await.is_err());
}


#[tokio::test]
async fn search_registry_default_is_selectable() {
    let registry = ozone_studio::zsei::search::SearchRegistry::new();
    assert!(registry.set_default("exact").await);
    assert!(registry.set_default("scan").await);
    assert!(!registry.set_default("nonexistent").await);
}

/// EDIT #509: a serve-mode pipeline hands the host a per-registration call token; the host presents it as `x-oz-call` on every dispatch
/// (and sends nothing when the registrant supplied none). The server here captures the raw request so the header is asserted for real.
fn spawn_capturing_pipeline_server() -> (String, std::sync::mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    let addr = listener.local_addr().expect("local addr");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = vec![0u8; 65536];
            let n = stream.read(&mut buf).unwrap_or(0);
            let _ = tx.send(String::from_utf8_lossy(&buf[..n]).to_string());
            let resp = r#"{"success": true}"#;
            let body = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                resp.len(),
                resp
            );
            let _ = stream.write_all(body.as_bytes());
            let _ = stream.flush();
        }
    });
    (format!("http://{addr}/execute"), rx)
}

#[tokio::test]
async fn dispatch_sends_the_call_token_only_when_registered_with_one() {
    let executor = test_executor();
    let remotes: std::sync::Arc<RemotePipelines> = executor.remote_pipelines();
    let input = PipelineInput { data: HashMap::new(), context: Default::default() };

    // with a token
    let (url, rx) = spawn_capturing_pipeline_server();
    remotes.register(998, "tok-remote".to_string(), url, vec![]).await;
    remotes.set_call_token(998, Some("calltok-xyz".to_string())).await;
    remotes.execute(998, &input, ExecutionID::new(), None).await.expect("dispatch with token");
    let req = rx.recv_timeout(std::time::Duration::from_secs(5)).expect("captured request");
    assert!(req.to_ascii_lowercase().contains("x-oz-call: calltok-xyz"), "request was: {req}");

    // re-registration without a token clears it: nothing is sent
    let (url2, rx2) = spawn_capturing_pipeline_server();
    remotes.register(998, "tok-remote".to_string(), url2, vec![]).await;
    remotes.set_call_token(998, None).await;
    remotes.execute(998, &input, ExecutionID::new(), None).await.expect("dispatch without token");
    let req2 = rx2.recv_timeout(std::time::Duration::from_secs(5)).expect("captured request");
    assert!(!req2.to_ascii_lowercase().contains("x-oz-call"), "request was: {req2}");
}
