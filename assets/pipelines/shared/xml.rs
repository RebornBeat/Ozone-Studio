//! SHARED NATIVE XML READER (2026-11-26; EDITED; compiles and unit tests pass, 2026-12-14) — moved out of kinematics/urdf.rs so URDF, GPX, KML (and later MJCF / OSIM / Simulink
//! XML) use one reader. Strict element tree: comments, processing instructions, CDATA and declarations skipped; attributes in '…' or "…"; the five standard
//! entities decoded; TEXT content kept per element (`text`, concatenated, trimmed) for formats that carry data in text (KML coordinates, GPX <ele>/<time>).
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct El { pub name: String, pub attrs: BTreeMap<String, String>, pub children: Vec<El>, pub text: String }
impl El {
    pub fn child(&self, n: &str) -> Option<&El> { self.children.iter().find(|c| c.name == n || c.name.rsplit(':').next() == Some(n)) }   // namespace prefixes (kml:, gpx:) ignored
    pub fn all<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a El> + 'a { self.children.iter().filter(move |c| c.name == n || c.name.rsplit(':').next() == Some(n)) }
    /// every descendant (depth-first) with this local name
    pub fn descendants<'a>(&'a self, n: &str, out: &mut Vec<&'a El>) { for c in &self.children { if c.name == n || c.name.rsplit(':').next() == Some(n) { out.push(c); } c.descendants(n, out); } }
    pub fn attr(&self, n: &str) -> Option<&str> { self.attrs.get(n).map(|s| s.as_str()) }
}

/// The five named entities and NUMERIC character references (`&#945;`, `&#x3B1;`), decoded in ONE pass (so `&amp;lt;` stays the text `&lt;`). An unknown or malformed
/// reference is kept exactly as written. (2026-12-02: numeric references were missing here — the KGML reader's own scanner had them before it moved onto this one.)
fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let named = [("&lt;", '<'), ("&gt;", '>'), ("&quot;", '"'), ("&apos;", '\''), ("&amp;", '&')];
        if let Some((e, c)) = named.iter().find(|(e, _)| rest.starts_with(e)) {
            out.push(*c);
            rest = &rest[e.len()..];
            continue;
        }
        if let Some(body) = rest.strip_prefix("&#") {
            if let Some(end) = body.find(';') {
                let digits = &body[..end];
                let n = match digits.strip_prefix('x').or_else(|| digits.strip_prefix('X')) { Some(h) => u32::from_str_radix(h, 16).ok(), None => digits.parse::<u32>().ok() };
                if let Some(c) = n.and_then(char::from_u32) {
                    out.push(c);
                    rest = &body[end + 1..];
                    continue;
                }
            }
        }
        out.push('&');
        rest = &rest[1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod decode_tests {
    #[test]
    fn named_and_numeric_references_in_one_pass() {
        assert_eq!(super::decode("a &lt;b&gt; &amp;lt; &#945;&#x3B2; &unknown; & &#zz;"), "a <b> &lt; \u{3b1}\u{3b2} &unknown; & &#zz;");
    }
}

/// Parse an XML document into its root element. Err names the position of the first malformation.
pub fn parse_xml(text: &str) -> Result<El, String> {
    let b = text.as_bytes(); let mut i = 0usize; let mut stack: Vec<El> = vec![El { name: "#document".into(), ..Default::default() }];
    while i < b.len() {
        if b[i] != b'<' { let k = text[i..].find('<').map(|k| i + k).unwrap_or(b.len()); let t = text[i..k].trim(); if !t.is_empty() { if let Some(top) = stack.last_mut() { if !top.text.is_empty() { top.text.push(' '); } top.text.push_str(&decode(t)); } } i = k; continue; }
        if text[i..].starts_with("<!--") { i = text[i..].find("-->").map(|k| i + k + 3).ok_or(format!("unterminated comment at byte {i}"))?; continue; }
        if text[i..].starts_with("<?") { i = text[i..].find("?>").map(|k| i + k + 2).ok_or(format!("unterminated processing instruction at byte {i}"))?; continue; }
        if text[i..].starts_with("<![CDATA[") { let e = text[i..].find("]]>").map(|k| i + k).ok_or(format!("unterminated CDATA at byte {i}"))?; if let Some(top) = stack.last_mut() { top.text.push_str(&text[i + 9..e]); } i = e + 3; continue; }
        if text[i..].starts_with("<!") { i = text[i..].find('>').map(|k| i + k + 1).ok_or(format!("unterminated declaration at byte {i}"))?; continue; }
        if text[i..].starts_with("</") {
            let end = text[i..].find('>').map(|k| i + k).ok_or(format!("unterminated end tag at byte {i}"))?;
            let name = text[i + 2..end].trim();
            let el = stack.pop().ok_or("end tag with no open element")?;
            if el.name != name { return Err(format!("end tag </{name}> closes <{}> at byte {i}", el.name)); }
            stack.last_mut().ok_or("stack underflow")?.children.push(el); i = end + 1; continue;
        }
        // start tag: name, attributes, optional self-close
        let mut j = i + 1; while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' && b[j] != b'/' { j += 1; }
        let mut el = El { name: text[i + 1..j].to_string(), ..Default::default() };
        loop {
            while j < b.len() && b[j].is_ascii_whitespace() { j += 1; }
            if j >= b.len() { return Err(format!("unterminated start tag <{}>", el.name)); }
            if b[j] == b'>' { stack.push(el); i = j + 1; break; }
            if b[j] == b'/' && b.get(j + 1) == Some(&b'>') { stack.last_mut().ok_or("stack underflow")?.children.push(el); i = j + 2; break; }
            let k0 = j; while j < b.len() && b[j] != b'=' && !b[j].is_ascii_whitespace() && b[j] != b'>' { j += 1; }
            let key = text[k0..j].to_string(); while j < b.len() && (b[j].is_ascii_whitespace() || b[j] == b'=') { j += 1; }
            let q = *b.get(j).ok_or("attribute without value")?; if q != b'"' && q != b'\'' { return Err(format!("attribute {key} of <{}> is not quoted", el.name)); }
            let v0 = j + 1; let v1 = text[v0..].find(q as char).map(|k| v0 + k).ok_or(format!("unterminated attribute {key}"))?;
            el.attrs.insert(key, decode(&text[v0..v1])); j = v1 + 1;
        }
    }
    let doc = stack.pop().ok_or("empty document")?;
    if !stack.is_empty() { return Err(format!("unclosed element <{}>", doc.name)); }
    doc.children.into_iter().next().ok_or_else(|| "no root element".to_string())
}

