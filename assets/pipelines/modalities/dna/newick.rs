//! NATIVE NEWICK READER (written 2026-11-27; compiled and tested; checked on public sample files 2026-12-14) — the native replacement for the Newick parse +
//! genus monophyly of `tools/craft-mcp/studies/phylo.py` used by the graph tool's `phylo_graph.py` (kept as phylo_graph_legacy.py).
//! ITERATIVE (explicit stack; no recursion limit on deep trees). Grammar as the legacy (arXiv 2012.12697): nested parentheses, quoted
//! labels ('' escapes), `:length`. Fixes over the legacy (which lost or refused data):
//!   * `[...]` comments were DELETED before parsing — they carry NHX / BEAST annotations (`[&&NHX:S=human]`, `[&rate=0.1]`); each is kept
//!     as the `annotations` of the node it follows;
//!   * a file with SEVERAL trees (`;`-separated, e.g. bootstrap / posterior sets) was refused ("unexpected text after the tree"); every
//!     tree is read;
//!   * an unparseable branch length became None silently; its raw text is kept in `length_raw`;
//!   * single-tip genera were skipped; they are listed (`tips: 1`, trivially monophyletic, `singleton: true`).
//! Genus = the first space / underscore token of a tip label (a naming CONVENTION, stated). Monophyletic = the MRCA of a genus's tips has
//! exactly that many tips below it (one cut separates the clade).
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Default, Clone)]
struct N { parent: Option<usize>, children: Vec<usize>, name: Option<String>, length: Option<f64>, length_raw: Option<String>, annotations: Vec<String> }

fn parse_tree(s: &[char], i: &mut usize) -> Result<Vec<N>, String> {
    let mut nodes: Vec<N> = vec![N::default()];
    let mut stack: Vec<usize> = vec![0];   // the node whose label / length is being read is stack.last()
    let skip_ws = |i: &mut usize| { while *i < s.len() && s[*i].is_whitespace() { *i += 1; } };
    let read_comment = |i: &mut usize| -> Option<String> { if *i < s.len() && s[*i] == '[' { let j0 = *i + 1; let mut j = j0; while j < s.len() && s[j] != ']' { j += 1; } let c: String = s[j0..j.min(s.len())].iter().collect(); *i = (j + 1).min(s.len()); Some(c) } else { None } };
    loop {
        skip_ws(i);
        if *i >= s.len() { break; }
        let cur = *stack.last().ok_or("Newick: unbalanced parentheses")?;
        match s[*i] {
            '(' => { *i += 1; let k = nodes.len(); nodes.push(N { parent: Some(cur), ..Default::default() }); nodes[cur].children.push(k); stack.push(k); }
            ',' => {
                *i += 1; stack.pop(); let p = *stack.last().ok_or_else(|| format!("Newick syntax error near position {}", *i))?;
                let k = nodes.len(); nodes.push(N { parent: Some(p), ..Default::default() }); nodes[p].children.push(k); stack.push(k);
            }
            ')' => { *i += 1; stack.pop(); if stack.is_empty() { return Err(format!("Newick: unbalanced ')' near position {}", *i)); } }
            ';' => { *i += 1; break; }
            '[' => { if let Some(c) = read_comment(i) { nodes[cur].annotations.push(c); } }
            ':' => {
                *i += 1; let j0 = *i; while *i < s.len() && !"(),;[".contains(s[*i]) { *i += 1; }
                let raw: String = s[j0..*i].iter().collect::<String>().trim().to_string();
                match raw.parse::<f64>() { Ok(v) => nodes[cur].length = Some(v), Err(_) => nodes[cur].length_raw = Some(raw) }
            }
            '\'' => {
                let mut j = *i + 1; let mut out = String::new();
                while j < s.len() { if s[j] == '\'' && j + 1 < s.len() && s[j + 1] == '\'' { out.push('\''); j += 2; continue; } if s[j] == '\'' { break; } out.push(s[j]); j += 1; }
                *i = (j + 1).min(s.len()); nodes[cur].name = Some(out);
            }
            _ => {
                let j0 = *i; while *i < s.len() && !"(),:;[".contains(s[*i]) { *i += 1; }
                // a line break inside an unquoted label is the file's wrapping, not part of the name
                let t: String = s[j0..*i].iter().filter(|c| !matches!(c, '\r' | '\n')).collect::<String>().trim().to_string();
                if !t.is_empty() { nodes[cur].name = Some(t); }
            }
        }
    }
    if stack.len() != 1 { return Err("Newick: unbalanced parentheses (a '(' was never closed)".into()); }
    Ok(nodes)
}

fn genus(label: &str) -> Option<String> { label.trim().split(|c| c == ' ' || c == '_').next().filter(|t| !t.is_empty()).map(String::from) }

pub fn read_newick(path: &str) -> Result<Value, String> {
    let txt = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let s: Vec<char> = txt.chars().collect();
    let mut i = 0usize; let mut trees = Vec::new();
    loop {
        while i < s.len() && s[i].is_whitespace() { i += 1; }
        if i >= s.len() { break; }
        let nodes = parse_tree(&s, &mut i)?;
        // tips below each node (children always have larger indices than their parent: reverse order is post-order)
        let mut cnt = vec![0usize; nodes.len()];
        for k in (0..nodes.len()).rev() { cnt[k] = if nodes[k].children.is_empty() { 1 } else { nodes[k].children.iter().map(|&c| cnt[c]).sum() }; }
        let path_to_root = |mut k: usize| { let mut p = vec![k]; while let Some(q) = nodes[k].parent { p.push(q); k = q; } p.reverse(); p };
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (k, n) in nodes.iter().enumerate() { if n.children.is_empty() { if let Some(g) = n.name.as_deref().and_then(genus) { groups.entry(g).or_default().push(k); } } }
        let genera: Vec<Value> = groups.iter().map(|(g, ts)| {
            let paths: Vec<Vec<usize>> = ts.iter().map(|&t| path_to_root(t)).collect();
            let mut d = 0; while paths.iter().all(|p| p.len() > d) && paths.iter().all(|p| p[d] == paths[0][d]) { d += 1; }
            let m = paths[0][d.saturating_sub(1)];
            json!({"genus": g, "tips": ts, "mrca": m, "tips_under_mrca": cnt[m], "monophyletic": cnt[m] == ts.len(), "singleton": ts.len() == 1})
        }).collect();
        trees.push(json!({
            "nodes": nodes.iter().enumerate().map(|(k, n)| json!({"index": k, "parent": n.parent, "children": n.children, "name": n.name, "length": n.length,
                "length_raw": n.length_raw, "annotations": n.annotations, "tips_below": cnt[k]})).collect::<Vec<_>>(),
            "genera": genera,
            "tips": nodes.iter().filter(|n| n.children.is_empty()).count(), "internal": nodes.iter().filter(|n| !n.children.is_empty()).count(),
        }));
    }
    if trees.is_empty() { return Err("no Newick tree found".into()); }
    Ok(json!({"trees": trees, "genus_rule": "genus = first space / underscore token of a tip label (a naming CONVENTION)"}))
}
