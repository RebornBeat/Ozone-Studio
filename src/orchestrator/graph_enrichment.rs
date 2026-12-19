//! The judged pass of a graph, queued and resumed (2026-12-18, master prompt 0.13 B).
//!
//! A modality pipeline that judges parts of its graph used to make every vote inside `CreateGraph`, so a walk's graph existed only after its last vote, and a
//! provider outage held the graph with it. The pipelines built in two passes (100 = text, 121 = kinematics) now return their STRUCTURAL graph at once, with no
//! model call. The judged pass runs here: `adapters.rs` queues the graph as soon as that creation succeeds, and the worker started at boot (`graph_on_link.rs`)
//! asks the same pipeline for `EnrichGraph` with the judge on.
//!
//! The queue is a directory, `<data_dir>/graph_enrichment/`, one small file per graph (`<pipeline>_<graph>.json`, written whole through a temporary file):
//! `{ "pipeline", "graph", "queued", "attempts": [ { "ts", "reason" } ] }`. A file is read when its turn comes, so a restart, a pause or a model outage loses
//! nothing: it leaves only when the pipeline reports the pass ran. A pass that cannot run (the pipeline answers with an error, the call is held, the binary is
//! missing) keeps its file with the reason appended and goes behind the others. There is no timeout on a vote (the pipeline's own vote core waits for a real
//! answer), so an unanswered question never becomes a NO here. A row that cannot be written stays owed in this process until it can be. Every finished pass is a
//! line in `<data_dir>/graph_enrichment_done.jsonl`.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Graphs whose judged pass is owed and whose row file could not be written (the data dir was not writable at that moment). Emptied into the queue as soon
/// as a write succeeds.
static OWED: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());

fn wake() -> &'static tokio::sync::Notify {
    static N: OnceLock<tokio::sync::Notify> = OnceLock::new();
    N.get_or_init(tokio::sync::Notify::new)
}

fn queue_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("graph_enrichment")
}

fn row_path(data_dir: &Path, pipeline: u64, graph: u64) -> PathBuf {
    queue_dir(data_dir).join(format!("{pipeline}_{graph}.json"))
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn write_whole(path: &Path, value: &Value) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // the temporary name carries this process's id: two processes never write the same temporary file
    let tmp = path.with_extension(format!("json.tmp-{}", std::process::id()));
    std::fs::write(&tmp, value.to_string())?;
    std::fs::rename(&tmp, path)
}

/// A two-pass graph was created without the judge: queue its judged pass. A graph already queued is left as it is. When the row cannot be written the pass
/// is still owed: it is kept in this process (and written as soon as that is possible) and said here. It is never reported as done.
pub(crate) fn request(data_dir: &Path, pipeline: u64, graph: u64) {
    let path = row_path(data_dir, pipeline, graph);
    if path.exists() {
        return;
    }
    let row = json!({ "pipeline": pipeline, "graph": graph, "queued": now_secs(), "attempts": [] });
    if let Err(e) = write_whole(&path, &row) {
        if let Ok(mut owed) = OWED.lock() {
            if !owed.contains(&(pipeline, graph)) {
                owed.push((pipeline, graph));
            }
        }
        tracing::error!(pipeline, graph, error = %e, "graph enrichment: the judged pass could NOT be queued; it stays owed in this process");
        eprintln!("graph enrichment: the judged pass of graph {graph} (pipeline {pipeline}) could not be queued: {e}; it stays owed in this process");
        return;
    }
    tracing::info!(pipeline, graph, "graph enrichment: judged pass queued");
    wake().notify_one();
}

/// Rows that could not be written earlier, written now. Anything that still fails stays owed.
fn write_owed(data_dir: &Path) {
    let owed: Vec<(u64, u64)> = OWED.lock().map(|mut o| std::mem::take(&mut *o)).unwrap_or_default();
    for (pipeline, graph) in owed {
        request(data_dir, pipeline, graph);
    }
}

/// The graph whose turn it is: the one asked for least so far (a pass that keeps failing goes behind the others, never away), then the oldest file name.
/// Only `.json` files are rows; a temporary file is never read. A file that cannot be read or does not parse is reported and left where it is.
fn next_row(data_dir: &Path) -> Option<(PathBuf, Value)> {
    let mut rows: Vec<(usize, String, PathBuf, Value)> = Vec::new();
    for entry in std::fs::read_dir(queue_dir(data_dir)).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!(path = %path.display(), error = %e, "graph enrichment: a queued pass cannot be read; it is left where it is");
                continue;
            }
        };
        let row = match serde_json::from_str::<Value>(&text) {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!(path = %path.display(), error = %e, "graph enrichment: a queued pass does not parse; it is left where it is");
                continue;
            }
        };
        let asked = row["attempts"].as_array().map(|a| a.len()).unwrap_or(0);
        let name = path.file_name().and_then(|n| n.to_str()).map(String::from).unwrap_or_default();
        rows.push((asked, name, path, row));
    }
    rows.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    rows.into_iter().next().map(|(_, _, path, row)| (path, row))
}

/// Ask the pipeline for the judged pass of one graph. The row leaves the queue only when the pipeline reports that the pass ran; anything else is a noted
/// attempt, and the row stays.
async fn run_one(executor: &dyn super::PipelineExecutor, data_dir: &Path, path: &Path, mut row: Value) {
    use std::io::Write;
    let pipeline = row["pipeline"].as_u64().unwrap_or(0);
    let graph = row["graph"].as_u64().unwrap_or(0);
    let ran = match executor.execute(pipeline, json!({ "action": { "type": "EnrichGraph", "graph_id": graph, "judge": true } })).await {
        Ok(out) if out.get("success").and_then(Value::as_bool) == Some(false) => {
            Err(out.get("error").and_then(Value::as_str).unwrap_or("the pipeline reported failure without a reason").to_string())
        }
        Ok(out) => Ok(out),
        Err(e) => Err(e),
    };
    match ran {
        Ok(out) => {
            let notes = out.get("reader_notes").or_else(|| out.get("query_result")).cloned().unwrap_or(Value::Null);
            let done = json!({ "ts": now_secs(), "pipeline": pipeline, "graph": graph, "attempts_before": row["attempts"], "result": notes });
            let appended = std::fs::OpenOptions::new().create(true).append(true).open(data_dir.join("graph_enrichment_done.jsonl"))
                .and_then(|mut f| writeln!(f, "{done}"));
            if let Err(e) = appended {
                tracing::warn!(pipeline, graph, error = %e, "graph enrichment: the pass ran but its record could not be written");
            }
            if let Err(e) = std::fs::remove_file(path) {
                tracing::warn!(pipeline, graph, error = %e, "graph enrichment: the pass ran but its row could not be removed (a repeat pass adds nothing twice)");
            }
            tracing::info!(pipeline, graph, "graph enrichment: judged pass done");
        }
        Err(reason) => {
            if let Some(attempts) = row.get_mut("attempts").and_then(Value::as_array_mut) {
                attempts.push(json!({ "ts": now_secs(), "reason": reason }));
            }
            if let Err(e) = write_whole(path, &row) {
                tracing::warn!(pipeline, graph, error = %e, "graph enrichment: the attempt could not be noted; the row stays as it was");
            }
            tracing::warn!(pipeline, graph, %reason, attempts = row["attempts"].as_array().map(|a| a.len()).unwrap_or(0),
                "graph enrichment: the judged pass did not run; it stays queued");
        }
    }
}

/// Boot spawn (`graph_on_link.rs`, beside the two cross-modal workers): take the first row that is owed, or sleep until a pass is queued.
pub(crate) fn spawn_worker(executor: Arc<dyn super::PipelineExecutor>, data_dir: PathBuf) {
    tokio::spawn(async move {
        loop {
            write_owed(&data_dir);
            match next_row(&data_dir) {
                Some((path, row)) => run_one(&*executor, &data_dir, &path, row).await,
                None => wake().notified().await,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ozone-graph-enrichment-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn attempts(path: &Path, n: usize) {
        let mut row: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        row["attempts"] = json!((0..n).map(|i| json!({ "ts": i, "reason": "held" })).collect::<Vec<_>>());
        std::fs::write(path, row.to_string()).unwrap();
    }

    #[test]
    fn a_graph_is_queued_once_however_often_it_is_asked_for() {
        let dir = temp_dir("queued-once");
        request(&dir, 100, 4321);
        request(&dir, 100, 4321);
        let files: Vec<_> = std::fs::read_dir(queue_dir(&dir)).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        assert_eq!(files, vec!["100_4321.json".to_string()]);
        let row: Value = serde_json::from_str(&std::fs::read_to_string(row_path(&dir, 100, 4321)).unwrap()).unwrap();
        assert_eq!(row["pipeline"], 100);
        assert_eq!(row["graph"], 4321);
        assert_eq!(row["attempts"].as_array().unwrap().len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_graph_asked_for_least_comes_first_and_a_failing_one_goes_behind_not_away() {
        let dir = temp_dir("least-asked-first");
        request(&dir, 100, 1);
        request(&dir, 121, 2);
        request(&dir, 100, 3);
        attempts(&row_path(&dir, 100, 3), 2);
        attempts(&row_path(&dir, 100, 1), 1);
        let (_, first) = next_row(&dir).unwrap();
        assert_eq!(first["graph"], 2, "the graph never asked for comes first");
        attempts(&row_path(&dir, 121, 2), 1);
        let (path, second) = next_row(&dir).unwrap();
        assert_eq!(second["graph"], 1, "then the one asked for once, oldest file name first");
        assert!(path.ends_with("100_1.json"));
        assert_ne!(second["graph"], 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_temporary_file_is_never_read_as_a_queued_pass() {
        let dir = temp_dir("no-temporary-file");
        request(&dir, 100, 7);
        std::fs::write(queue_dir(&dir).join("100_8.json.tmp-999999"), "{ not json").unwrap();
        std::fs::create_dir_all(queue_dir(&dir)).unwrap();
        std::fs::write(queue_dir(&dir).join("100_9.json"), "{ not json").unwrap();
        let (path, row) = next_row(&dir).unwrap();
        assert!(path.ends_with("100_7.json"));
        assert_eq!(row["graph"], 7);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
