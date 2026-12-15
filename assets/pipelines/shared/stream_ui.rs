//! STREAM A STORED GRAPH TO THE UI (written 2026-11-26; EDITED; compiles and unit tests pass, 2026-12-14). Replaces the `StreamToUI` arms that returned
//! success without streaming anything (18 modality crates). The UI already listens to per-node construction events: the host's
//! `POST /orchestration/node-event` republishes each event on its hub (`orchestration_events::emit_node_event`) and the engine views render
//! them (ThreeDEngine's live indicator was the only consumer that ever saw a real producer). This sends EVERY node (`node_streamed`) and
//! EVERY edge (`edge_streamed`) of the stored graph through that bridge, in stored order, with the walk's trace id. Field names are read
//! generically from the graph's own JSON (node_id / node_type; from_node / to_node / edge_type), so one module serves every modality.
//! A failed post is counted and reported (never hidden); `session_id` / `display_mode` are passed through to the event's operation text
//! because the bridge has no per-session channel (stated).
use serde_json::Value;

fn host() -> String { std::env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string()) }

fn first_u64(v: &Value, keys: &[&str]) -> Option<u64> { keys.iter().find_map(|k| v.get(*k).and_then(|x| x.as_u64())) }
fn first_str(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| v.get(*k).map(|x| match x { Value::String(s) => s.clone(), other => other.to_string() }))
}

/// Stream `graph` (the graph struct serialised to JSON) to the UI. Returns {nodes_sent, edges_sent, failed, first_error}.
pub async fn stream_graph(modality: &str, graph: &Value, view: &str) -> Result<Value, String> {
    let graph_id = first_u64(graph, &["graph_id"]).ok_or("graph has no graph_id")?;
    let project_id = first_u64(graph, &["project_id"]);
    let nodes = graph.get("nodes").and_then(|n| n.as_array()).cloned().unwrap_or_default();
    let edges = graph.get("edges").and_then(|e| e.as_array()).cloned().unwrap_or_default();
    let client = reqwest::Client::new();
    let trace = std::env::var("OZONE_TRACE_ID").unwrap_or_default();
    let (mut sent_n, mut sent_e, mut failed, mut first_error) = (0usize, 0usize, 0usize, None::<String>);
    let post = |body: Value| {
        let c = client.clone(); let t = trace.clone(); let url = format!("{}/orchestration/node-event", host());
        async move { c.post(url).header("x-ozone-trace", t).json(&body).send().await.map_err(|e| e.to_string()).and_then(|r| if r.status().is_success() { Ok(()) } else { Err(format!("HTTP {}", r.status())) }) }
    };
    for n in &nodes {
        let Some(id) = first_u64(n, &["node_id", "id"]) else { failed += 1; first_error.get_or_insert("a node without node_id".into()); continue };
        let ty = first_str(n, &["node_type", "kind", "type"]).unwrap_or_default();
        let body = serde_json::json!({"project_id": project_id, "modality": modality, "graph_id": graph_id, "node_id": id, "related_node_id": null,
            "node_type": ty, "operation": format!("node_streamed{}", if view.is_empty() { String::new() } else { format!(" ({view})") }), "trace_id": trace});
        match post(body).await { Ok(()) => sent_n += 1, Err(e) => { failed += 1; first_error.get_or_insert(e); } }
    }
    for e in &edges {
        let (Some(a), Some(b)) = (first_u64(e, &["from_node", "from", "source"]), first_u64(e, &["to_node", "to", "target"])) else { failed += 1; first_error.get_or_insert("an edge without endpoints".into()); continue };
        let ty = first_str(e, &["edge_type", "relation", "kind", "type"]).unwrap_or_default();
        let body = serde_json::json!({"project_id": project_id, "modality": modality, "graph_id": graph_id, "node_id": a, "related_node_id": b,
            "node_type": ty, "operation": format!("edge_streamed{}", if view.is_empty() { String::new() } else { format!(" ({view})") }), "trace_id": trace});
        match post(body).await { Ok(()) => sent_e += 1, Err(er) => { failed += 1; first_error.get_or_insert(er); } }
    }
    Ok(serde_json::json!({"graph_id": graph_id, "nodes_sent": sent_n, "edges_sent": sent_e, "failed": failed, "first_error": first_error,
        "nodes_total": nodes.len(), "edges_total": edges.len(), "channel": "POST /orchestration/node-event → host hub → UI engine views"}))
}
