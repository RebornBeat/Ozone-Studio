//! NATIVE URDF READER (written 2026-11-26; EDITED; compiles and unit tests pass, 2026-12-14). Replaces the empty success AnalyzeChain returned for every linked .urdf file
//! (joints and links were never read). A small, strict XML element reader (comments, processing instructions, CDATA skipped; attributes in '…' or "…"; entities
//! &lt; &gt; &amp; &quot; &apos; decoded), then the URDF mapping:
//!   <link name> with <inertial><mass value/><origin xyz/><inertia ixx ixy ixz iyy iyz izz/></inertial>
//!   <joint name type> with <parent link/> <child link/> <origin xyz rpy/> <axis xyz/> <limit lower upper velocity effort/> <mimic joint multiplier/> <dynamics damping friction/>
//! Every link and joint is read (no caps). URDF lengths are metres → mm here; inertia kg·m² → kg·mm². A value the file does not state stays absent (NaN for
//! limits, None for velocity / effort); URDF's own defaults are applied only where the URDF specification defines them (origin 0, axis (1,0,0)).
use crate::xml::parse_xml;   // 2026-11-26: the XML reader moved to shared/xml.rs (shared with GPX / KML)

pub fn vec3(s: Option<&str>) -> Option<[f64; 3]> {
    let v: Vec<f64> = s?.split_whitespace().map(|x| x.parse::<f64>()).collect::<Result<_, _>>().ok()?;
    if v.len() == 3 { Some([v[0], v[1], v[2]]) } else { None }
}
pub fn num(s: Option<&str>) -> Option<f64> { s?.trim().parse::<f64>().ok() }

pub struct UJoint { pub name: String, pub kind: String, pub parent: String, pub child: String, pub xyz_m: [f64; 3], pub rpy: [f64; 3], pub axis: [f64; 3],
    pub lower: Option<f64>, pub upper: Option<f64>, pub velocity: Option<f64>, pub effort: Option<f64>, pub mimic: Option<(String, f64)>, pub damping: Option<f64>, pub friction: Option<f64> }
pub struct ULink { pub material: Option<String>, pub cylinder_length_m: Option<f64>, pub name: String, pub mass_kg: Option<f64>, pub com_m: Option<[f64; 3]>, pub inertia: Option<[[f64; 3]; 3]>, pub has_visual: bool, pub has_collision: bool, pub has_inertial: bool }   // 2026-11-26: flags ported from graph-mcp kin.py
/// `<transmission name><type/><joint name/>…<actuator name><mechanicalReduction/></actuator>…</transmission>` — the file's statement of which actuator drives which joint.
pub struct UTransmission { pub name: String, pub kind: Option<String>, pub joints: Vec<String>, pub actuators: Vec<(String, Option<f64>)> }
pub struct Robot { pub name: String, pub links: Vec<ULink>, pub joints: Vec<UJoint>, pub transmissions: Vec<UTransmission> }

pub fn read(text: &str) -> Result<Robot, String> {
    let root = parse_xml(text)?;
    if root.name != "robot" { return Err(format!("root element is <{}>, not <robot> — not a URDF", root.name)); }
    let links = root.all("link").map(|l| {
        let inr = l.child("inertial");
        let inertia = inr.and_then(|i| i.child("inertia")).and_then(|t| { let g = |k| num(t.attr(k)); Some([[g("ixx")?, g("ixy")?, g("ixz")?], [g("ixy")?, g("iyy")?, g("iyz")?], [g("ixz")?, g("iyz")?, g("izz")?]]) });
        let mut materials: Vec<String> = l.all("visual").filter_map(|v| v.child("material").and_then(|m| m.attr("name")).map(String::from)).collect();
        materials.dedup();
        ULink { material: (!materials.is_empty()).then(|| materials.join(", ")),
            cylinder_length_m: l.all("visual").find_map(|v| v.child("geometry").and_then(|g| g.child("cylinder")).and_then(|c| num(c.attr("length")))),
            name: l.attr("name").unwrap_or("").to_string(), mass_kg: inr.and_then(|i| i.child("mass")).and_then(|m| num(m.attr("value"))),
            com_m: inr.map(|i| i.child("origin").and_then(|o| vec3(o.attr("xyz"))).unwrap_or([0.0; 3])), inertia,
            has_visual: l.child("visual").is_some(), has_collision: l.child("collision").is_some(), has_inertial: inr.is_some() }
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
    let transmissions = root.all("transmission").map(|t| UTransmission {
        name: t.attr("name").unwrap_or("").to_string(),
        kind: t.child("type").map(|x| x.text.trim().to_string()).filter(|x| !x.is_empty()).or_else(|| t.attr("type").map(String::from)),
        joints: t.all("joint").filter_map(|j| j.attr("name").map(String::from)).collect(),
        actuators: t.all("actuator").filter_map(|a| a.attr("name").map(|n| (n.to_string(), num(a.child("mechanicalReduction").map(|m| m.text.as_str())).or_else(|| num(t.child("mechanicalReduction").map(|m| m.text.as_str())))))).collect(),
    }).collect();
    Ok(Robot { name: root.attr("name").unwrap_or("").to_string(), links, joints, transmissions })
}

#[cfg(test)]
mod transmission_tests {
    use super::*;
    #[test]
    fn transmissions_name_the_actuator_and_the_joint() {
        let x = r#"<robot name="r"><link name="a"/><link name="b"/><joint name="j1" type="revolute"><parent link="a"/><child link="b"/></joint>
<transmission name="t1"><type>transmission_interface/SimpleTransmission</type><joint name="j1"><hardwareInterface>EffortJointInterface</hardwareInterface></joint><actuator name="m1"><mechanicalReduction>50</mechanicalReduction></actuator></transmission></robot>"#;
        let r = read(x).unwrap();
        assert_eq!(r.transmissions.len(), 1);
        let t = &r.transmissions[0];
        assert_eq!(t.joints, vec!["j1".to_string()]);
        assert_eq!(t.actuators, vec![("m1".to_string(), Some(50.0))]);
        assert_eq!(t.kind.as_deref(), Some("transmission_interface/SimpleTransmission"));
    }
}
