//! NATIVE URDF READER (written 2026-11-26; EDITED, not compiled, not tested). Replaces the empty success AnalyzeChain returned for every linked .urdf file
//! (joints and links were never read). A small, strict XML element reader (comments, processing instructions, CDATA skipped; attributes in '…' or "…"; entities
//! &lt; &gt; &amp; &quot; &apos; decoded), then the URDF mapping:
//!   <link name> with <inertial><mass value/><origin xyz/><inertia ixx ixy ixz iyy iyz izz/></inertial>
//!   <joint name type> with <parent link/> <child link/> <origin xyz rpy/> <axis xyz/> <limit lower upper velocity effort/> <mimic joint multiplier/> <dynamics damping friction/>
//! Every link and joint is read (no caps). URDF lengths are metres → mm here; inertia kg·m² → kg·mm². A value the file does not state stays absent (NaN for
//! limits, None for velocity / effort); URDF's own defaults are applied only where the URDF specification defines them (origin 0, axis (1,0,0)).
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct El { pub name: String, pub attrs: BTreeMap<String, String>, pub children: Vec<El> }
impl El {
    pub fn child(&self, n: &str) -> Option<&El> { self.children.iter().find(|c| c.name == n) }
    pub fn all<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a El> + 'a { self.children.iter().filter(move |c| c.name == n) }
    pub fn attr(&self, n: &str) -> Option<&str> { self.attrs.get(n).map(|s| s.as_str()) }
}

fn decode(s: &str) -> String { s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&") }

/// Parse an XML document into its root element. Err names the position of the first malformation.
pub fn parse_xml(text: &str) -> Result<El, String> {
    let b = text.as_bytes(); let mut i = 0usize; let mut stack: Vec<El> = vec![El { name: "#document".into(), ..Default::default() }];
    while i < b.len() {
        if b[i] != b'<' { i += 1; continue; }
        if text[i..].starts_with("<!--") { i = text[i..].find("-->").map(|k| i + k + 3).ok_or(format!("unterminated comment at byte {i}"))?; continue; }
        if text[i..].starts_with("<?") { i = text[i..].find("?>").map(|k| i + k + 2).ok_or(format!("unterminated processing instruction at byte {i}"))?; continue; }
        if text[i..].starts_with("<![CDATA[") { i = text[i..].find("]]>").map(|k| i + k + 3).ok_or(format!("unterminated CDATA at byte {i}"))?; continue; }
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

pub fn vec3(s: Option<&str>) -> Option<[f64; 3]> {
    let v: Vec<f64> = s?.split_whitespace().map(|x| x.parse::<f64>()).collect::<Result<_, _>>().ok()?;
    if v.len() == 3 { Some([v[0], v[1], v[2]]) } else { None }
}
pub fn num(s: Option<&str>) -> Option<f64> { s?.trim().parse::<f64>().ok() }

pub struct UJoint { pub name: String, pub kind: String, pub parent: String, pub child: String, pub xyz_m: [f64; 3], pub rpy: [f64; 3], pub axis: [f64; 3],
    pub lower: Option<f64>, pub upper: Option<f64>, pub velocity: Option<f64>, pub effort: Option<f64>, pub mimic: Option<(String, f64)>, pub damping: Option<f64>, pub friction: Option<f64> }
pub struct ULink { pub name: String, pub mass_kg: Option<f64>, pub com_m: Option<[f64; 3]>, pub inertia: Option<[[f64; 3]; 3]> }
pub struct Robot { pub name: String, pub links: Vec<ULink>, pub joints: Vec<UJoint> }

pub fn read(text: &str) -> Result<Robot, String> {
    let root = parse_xml(text)?;
    if root.name != "robot" { return Err(format!("root element is <{}>, not <robot> — not a URDF", root.name)); }
    let links = root.all("link").map(|l| {
        let inr = l.child("inertial");
        let inertia = inr.and_then(|i| i.child("inertia")).and_then(|t| { let g = |k| num(t.attr(k)); Some([[g("ixx")?, g("ixy")?, g("ixz")?], [g("ixy")?, g("iyy")?, g("iyz")?], [g("ixz")?, g("iyz")?, g("izz")?]]) });
        ULink { name: l.attr("name").unwrap_or("").to_string(), mass_kg: inr.and_then(|i| i.child("mass")).and_then(|m| num(m.attr("value"))),
            com_m: inr.map(|i| i.child("origin").and_then(|o| vec3(o.attr("xyz"))).unwrap_or([0.0; 3])), inertia }
    }).collect();
    let mut joints = Vec::new();
    for j in root.all("joint") {
        let name = j.attr("name").unwrap_or("").to_string();
        let parent = j.child("parent").and_then(|p| p.attr("link")).ok_or(format!("joint '{name}' has no <parent link>"))?.to_string();
        let child = j.child("child").and_then(|c| c.attr("link")).ok_or(format!("joint '{name}' has no <child link>"))?.to_string();
        let o = j.child("origin"); let lim = j.child("limit"); let dy = j.child("dynamics");
        joints.push(UJoint { name, kind: j.attr("type").unwrap_or("").to_string(), parent, child,
            xyz_m: o.and_then(|o| vec3(o.attr("xyz"))).unwrap_or([0.0; 3]), rpy: o.and_then(|o| vec3(o.attr("rpy"))).unwrap_or([0.0; 3]),
            axis: j.child("axis").and_then(|a| vec3(a.attr("xyz"))).unwrap_or([1.0, 0.0, 0.0]),
            lower: lim.and_then(|l| num(l.attr("lower"))), upper: lim.and_then(|l| num(l.attr("upper"))), velocity: lim.and_then(|l| num(l.attr("velocity"))), effort: lim.and_then(|l| num(l.attr("effort"))),
            mimic: j.child("mimic").and_then(|m| Some((m.attr("joint")?.to_string(), num(m.attr("multiplier")).unwrap_or(1.0)))),
            damping: dy.and_then(|d| num(d.attr("damping"))), friction: dy.and_then(|d| num(d.attr("friction"))) });
    }
    Ok(Robot { name: root.attr("name").unwrap_or("").to_string(), links, joints })
}
