//! EXPORT of a STORED modality graph as a PLAIN VIEW (2026-12-05; EDITED; compiles and unit tests pass, 2026-12-14): GraphML, Cytoscape JSON and a TSV edge list — the three writers
//! of biology/export.rs, shared by the pipelines whose `ExportProduct` refused every format. Only what the graph holds is written (node id, type, text; edge ends,
//! type, weight); every node and every edge is written. A DOMAIN format (NWB, LAS, GeoTIFF, SigMF, NetCDF …) needs recordings, samples or geometry the stored graph
//! does not hold, so it is not produced here — those stay refused by name in the pipeline that was asked.

pub struct XNode { pub id: u64, pub kind: String, pub label: String }
pub struct XEdge { pub from: u64, pub to: u64, pub kind: String, pub weight: f32 }

/// The plain views of a stored graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View { GraphML, CytoscapeJson, Tsv }

fn xml_escape(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r'))
        .map(|c| match c { '&' => "&amp;".to_string(), '<' => "&lt;".to_string(), '>' => "&gt;".to_string(), '"' => "&quot;".to_string(), other => other.to_string() })
        .collect()
}

pub fn graphml(nodes: &[XNode], edges: &[XEdge]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\">\n");
    for (id, scope, kind) in [("type", "node", "string"), ("label", "node", "string"), ("relation", "edge", "string"), ("weight", "edge", "double")] {
        out.push_str(&format!("  <key id=\"{id}\" for=\"{scope}\" attr.name=\"{id}\" attr.type=\"{kind}\"/>\n"));
    }
    out.push_str("  <graph edgedefault=\"directed\">\n");
    for n in nodes {
        out.push_str(&format!("    <node id=\"n{}\"><data key=\"type\">{}</data><data key=\"label\">{}</data></node>\n", n.id, xml_escape(&n.kind), xml_escape(&n.label)));
    }
    for e in edges {
        out.push_str(&format!("    <edge source=\"n{}\" target=\"n{}\"><data key=\"relation\">{}</data><data key=\"weight\">{}</data></edge>\n", e.from, e.to, xml_escape(&e.kind), e.weight));
    }
    out.push_str("  </graph>\n</graphml>\n");
    out
}

pub fn cytoscape_json(nodes: &[XNode], edges: &[XEdge]) -> String {
    serde_json::json!({ "elements": {
        "nodes": nodes.iter().map(|n| serde_json::json!({ "data": { "id": format!("n{}", n.id), "type": n.kind, "label": n.label } })).collect::<Vec<_>>(),
        "edges": edges.iter().enumerate().map(|(i, e)| serde_json::json!({ "data": { "id": format!("e{i}"), "source": format!("n{}", e.from), "target": format!("n{}", e.to), "relation": e.kind, "weight": e.weight } })).collect::<Vec<_>>()
    } })
    .to_string()
}

pub fn tsv(nodes: &[XNode], edges: &[XEdge]) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let label: std::collections::HashMap<u64, String> = nodes.iter().map(|n| (n.id, clean(&n.label))).collect();
    let mut out = String::from("source_id\tsource\trelation\ttarget_id\ttarget\tweight\n");
    for e in edges {
        let name = |id: u64| label.get(&id).cloned().unwrap_or_default();
        out.push_str(&format!("{}\t{}\t{}\t{}\t{}\t{}\n", e.from, name(e.from), e.kind, e.to, name(e.to), e.weight));
    }
    out
}

/// `<data dir>/exports`: the durable directory every real export is written to (`OZONE_ZSEI_DATA_DIR`, else `zsei_data`).
pub fn exports_dir() -> std::path::PathBuf {
    std::path::Path::new(&std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())).join("exports")
}

/// Write one view to `<dir>/<modality>_<graph id>_<file id>.<ext>`. The path written, or the reason nothing was written — a failed write is never a success.
pub fn write_in(dir: &std::path::Path, modality: &str, graph_id: u64, file_id: impl std::fmt::Display, view: View, nodes: &[XNode], edges: &[XEdge]) -> Result<String, String> {
    let (extension, text) = match view {
        View::GraphML => ("graphml", graphml(nodes, edges)),
        View::CytoscapeJson => ("json", cytoscape_json(nodes, edges)),
        View::Tsv => ("tsv", tsv(nodes, edges)),
    };
    let path = dir.join(format!("{modality}_{graph_id}_{file_id}.{extension}"));
    std::fs::create_dir_all(dir)
        .map_err(|e| e.to_string())
        .and_then(|_| std::fs::write(&path, text).map_err(|e| e.to_string()))
        .map(|_| path.to_string_lossy().to_string())
}

/// `write_in` under the data dir's `exports/`.
pub fn write(modality: &str, graph_id: u64, file_id: impl std::fmt::Display, view: View, nodes: &[XNode], edges: &[XEdge]) -> Result<String, String> {
    write_in(&exports_dir(), modality, graph_id, file_id, view, nodes, edges)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_views_escape_and_keep_every_edge() {
        let n = [XNode { id: 1, kind: "ElectrodeNode".into(), label: "A<b>\t&".into() }, XNode { id: 2, kind: "ElectrodeNode".into(), label: "B".into() }];
        let e = [XEdge { from: 1, to: 2, kind: "SynchronizedWith".into(), weight: 1.0 }];
        assert!(graphml(&n, &e).contains("A&lt;b&gt;\t&amp;"));
        assert!(graphml(&n, &e).contains("<edge source=\"n1\" target=\"n2\">"));
        assert!(tsv(&n, &e).lines().nth(1).unwrap().starts_with("1\tA<b> &\tSynchronizedWith\t2\tB"));
        let v: serde_json::Value = serde_json::from_str(&cytoscape_json(&n, &e)).unwrap();
        assert_eq!(v["elements"]["edges"][0]["data"]["source"], "n1");
    }

    /// Each view lands under the directory said with its own extension and its own content; a write that cannot happen is an Err, never a path.
    #[test]
    fn a_view_is_written_where_said_and_a_failed_write_is_an_error() {
        let n = [XNode { id: 7, kind: "Detection".into(), label: "hot".into() }];
        let e = [XEdge { from: 7, to: 7, kind: "Adjacent".into(), weight: 0.5 }];
        let dir = std::env::temp_dir().join(format!("ozone_graph_export_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let at = |view: View, file_id: u64| write_in(&dir, "test", 42, file_id, view, &n, &e).unwrap();
        assert_eq!(at(View::Tsv, 1).as_str(), dir.join("test_42_1.tsv").to_string_lossy().as_ref());
        assert!(at(View::GraphML, 2).ends_with("test_42_2.graphml"));
        assert!(at(View::CytoscapeJson, 3).ends_with("test_42_3.json"));
        assert_eq!(std::fs::read_to_string(dir.join("test_42_1.tsv")).unwrap(), "source_id\tsource\trelation\ttarget_id\ttarget\tweight\n7\thot\tAdjacent\t7\thot\t0.5\n");
        assert!(std::fs::read_to_string(dir.join("test_42_2.graphml")).unwrap().starts_with("<?xml"));
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("test_42_3.json")).unwrap()).unwrap();
        assert_eq!(v["elements"]["nodes"][0]["data"]["label"], "hot");
        // the directory to write into is a regular file: nothing can be written, and the call says so
        std::fs::write(dir.join("blocker"), b"").unwrap();
        assert!(write_in(&dir.join("blocker"), "test", 42, 4, View::Tsv, &n, &e).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
