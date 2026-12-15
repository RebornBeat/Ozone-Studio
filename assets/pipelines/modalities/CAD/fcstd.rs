//! C2 — NATIVE FreeCAD .FCStd READER (written 2026-11-25; EDITED; compiles and unit tests pass, 2026-12-14). An .FCStd file is a zip archive; its `Document.xml` holds the document's
//! objects (type + name), every object's properties (scalars, links, link lists, link-subs) and, for sketches, the geometry + constraint lists. This module reads the zip
//! (`zip` crate), scans the XML with a small native element scanner (no XML dependency; entities &lt; &gt; &amp; &quot; &apos; decoded), and returns objects,
//! properties and the DEPENDENCY edges (every link property → the linked object) — the graph FreeCAD's `OutList` gives, without FreeCAD. Shape geometry lives in the
//! zip's OpenCASCADE `.brp` text files: NOT read here yet (C2b, stated) — Tier-1 topology for FCStd therefore comes from the dependency tree, not the B-rep.
use std::collections::BTreeMap;
use std::io::Read;

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct FObj { pub name: String, pub type_: String, pub label: Option<String>, pub scalars: BTreeMap<String, String>, pub links: Vec<(String, String)>, /// 2026-12-03: the expression engine's (property path, expression) pairs, as written
    pub expressions: Vec<(String, String)>, pub sketch_geometry: usize, pub sketch_constraints: Vec<(String, String)> }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct FDoc { pub objects: Vec<FObj>, pub brp_files: Vec<String>, pub notes: Vec<String>, /// C2b (2026-11-25): the .brp members' text, read for the native BRep reader
    pub brp_texts: Vec<(String, String)> }

fn unescape(s: &str) -> String { s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&") }
/// (tag name, attributes, is_closing, is_self_closing) for every tag in document order
fn tags(xml: &str) -> Vec<(String, BTreeMap<String, String>, bool, bool)> {
    let b = xml.as_bytes(); let mut out = Vec::new(); let mut i = 0;
    while let Some(p) = xml[i..].find('<') { let st = i + p; if xml[st..].starts_with("<?") || xml[st..].starts_with("<!") { i = st + xml[st..].find('>').map(|x| x + 1).unwrap_or(xml.len() - st); continue; }
        let Some(e) = xml[st..].find('>') else { break }; let inner = &xml[st + 1..st + e]; i = st + e + 1;
        let closing = inner.starts_with('/'); let selfc = inner.ends_with('/'); let body = inner.trim_start_matches('/').trim_end_matches('/');
        let name_end = body.find(|c: char| c.is_whitespace()).unwrap_or(body.len()); let name = body[..name_end].to_string(); let mut attrs = BTreeMap::new();
        let rest = &body[name_end..]; let rb = rest.as_bytes(); let mut k = 0;
        while k < rb.len() { while k < rb.len() && (rb[k] as char).is_whitespace() { k += 1; } let ks = k; while k < rb.len() && rb[k] != b'=' && !(rb[k] as char).is_whitespace() { k += 1; } let key = rest[ks..k].to_string(); while k < rb.len() && rb[k] != b'"' && rb[k] != b'\'' { k += 1; } if k >= rb.len() { break; } let q = rb[k]; k += 1; let vs = k; while k < rb.len() && rb[k] != q { k += 1; } if !key.is_empty() { attrs.insert(key, unescape(&rest[vs..k.min(rest.len())])); } k += 1; }
        let _ = b; out.push((name, attrs, closing, selfc));
    }
    out
}

/// The document's objects with their properties, from `Document.xml`.
fn objects(xml: &str) -> Vec<FObj> {
    let ts = tags(xml);
    let mut by_name: BTreeMap<String, FObj> = BTreeMap::new(); let mut order: Vec<String> = Vec::new();
    let mut in_data = false; let mut cur_obj: Option<String> = None; let mut cur_prop: Option<(String, String)> = None;
    for (name, a, closing, selfc) in &ts {
        match (name.as_str(), closing) {
            ("Objects", false) => in_data = false,
            ("ObjectData", false) => in_data = true,
            ("Object", false) if !in_data => { if let (Some(t), Some(n)) = (a.get("type"), a.get("name")) { order.push(n.clone()); by_name.insert(n.clone(), FObj { name: n.clone(), type_: t.clone(), ..Default::default() }); } }
            ("Object", false) if in_data => { cur_obj = a.get("name").cloned(); if *selfc { cur_obj = None; } }
            ("Object", true) if in_data => cur_obj = None,
            ("Property", false) => { cur_prop = a.get("name").cloned().zip(a.get("type").cloned()); if *selfc { cur_prop = None; } }
            ("Property", true) => cur_prop = None,
            (_, false) => if let (Some(o), Some((pn, pt))) = (&cur_obj, &cur_prop) { if let Some(obj) = by_name.get_mut(o) {
                match name.as_str() {
                    "Float" | "Integer" | "Bool" | "String" | "Uuid" | "Enum" => if let Some(v) = a.get("value") { obj.scalars.insert(pn.clone(), v.clone()); if pn == "Label" { obj.label = Some(v.clone()); } },
                    "Link" | "LinkSub" => if let Some(v) = a.get("value").or_else(|| a.get("obj")) { if !v.is_empty() { obj.links.push((pn.clone(), v.clone())); } },
                    "LinkList" | "LinkSubList" => {}
                    "Geom" | "GeoExtension" => if pt.contains("GeometryList") && name == "Geom" { obj.sketch_geometry += 1; },
                    "Expression" => if let (Some(path), Some(expr)) = (a.get("path"), a.get("expression")) { obj.expressions.push((path.clone(), expr.clone())); },
                    "Constrain" => obj.sketch_constraints.push((a.get("Type").cloned().unwrap_or_default(), a.get("Name").cloned().unwrap_or_default())),
                    _ => {}
                }
            } },
            _ => {}
        }
    }
    // LinkList items are <Link obj="X"/> children of a LinkList element — handled above as "Link" with attribute `obj`
    order.into_iter().filter_map(|n| by_name.remove(&n)).collect()
}

pub fn read(path: &str) -> Result<FDoc, String> {
    let f = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("{path}: not a zip (.FCStd): {e}"))?;
    let mut doc = FDoc::default();
    for k in 0..z.len() { if let Ok(e) = z.by_index(k) { let n = e.name().to_string(); if n.to_lowercase().ends_with(".brp") || n.to_lowercase().ends_with(".brep") { doc.brp_files.push(n); } } }
    let mut xml = String::new(); z.by_name("Document.xml").map_err(|e| format!("{path}: no Document.xml: {e}"))?.read_to_string(&mut xml).map_err(|e| e.to_string())?;
    doc.objects = objects(&xml);
    // C2b (EDITED 2026-11-25): every .brp member read as text for the native BRep reader (brep.rs); a member that is binary BRep (not text) is reported, not guessed
    for n in doc.brp_files.clone() { let mut t = String::new(); match z.by_name(&n).map_err(|e| e.to_string()).and_then(|mut e| e.read_to_string(&mut t).map_err(|e| e.to_string())) { Ok(_) => doc.brp_texts.push((n, t)), Err(e) => doc.notes.push(format!("{n}: not readable as text BRep ({e}) — binary BRep is not read yet")) } }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    #[test]
    fn expression_engine_entries_are_read_per_object() {
        let xml = r#"<Document><Objects><Object type="PartDesign::Pad" name="Pad"/></Objects><ObjectData><Object name="Pad">
<Properties><Property name="ExpressionEngine" type="App::PropertyExpressionEngine"><ExpressionEngine count="1">
<Expression path="Length" expression="Spreadsheet.width * 0.5"/></ExpressionEngine></Property></Properties></Object></ObjectData></Document>"#;
        let o = super::objects(xml);
        assert_eq!(o.len(), 1);
        assert_eq!(o[0].expressions, vec![("Length".to_string(), "Spreadsheet.width * 0.5".to_string())]);
    }
}
