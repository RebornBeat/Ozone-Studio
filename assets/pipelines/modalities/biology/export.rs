//! EXPORT of a STORED biology graph (written 2026-12-03; EDITED; compiles and unit tests pass, 2026-12-14): GraphML, Cytoscape JSON and a TSV edge list. Only what the graph holds is
//! written (node id, type, text; edge ends, type, weight). Formats that need a model the graph does not hold (SBML, BioPAX, KGML, GMT, GeoJSON) are not produced here.

pub struct XNode { pub id: u64, pub kind: String, pub label: String }
pub struct XEdge { pub from: u64, pub to: u64, pub kind: String, pub weight: f32 }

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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_formats_escape_and_keep_every_edge() {
        let n = [XNode { id: 1, kind: "GeneNode".into(), label: "A<b>\t&".into() }, XNode { id: 2, kind: "GeneNode".into(), label: "B".into() }];
        let e = [XEdge { from: 1, to: 2, kind: "Transcribes".into(), weight: 1.0 }];
        assert!(graphml(&n, &e).contains("A&lt;b&gt;\t&amp;"));
        assert!(graphml(&n, &e).contains("<edge source=\"n1\" target=\"n2\">"));
        assert!(tsv(&n, &e).lines().nth(1).unwrap().starts_with("1\tA<b> &\tTranscribes\t2\tB"));
        let v: serde_json::Value = serde_json::from_str(&cytoscape_json(&n, &e)).unwrap();
        assert_eq!(v["elements"]["edges"][0]["data"]["source"], "n1");
    }
}
