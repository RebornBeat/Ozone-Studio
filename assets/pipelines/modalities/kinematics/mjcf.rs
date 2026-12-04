//! NATIVE MJCF (MuJoCo XML) READER (written 2026-12-03; EDITED, not compiled, not tested), on the shared XML reader: bodies, their joints and motor gears as the file states them.
//! The format's own defaults are applied and reported: joint type `hinge`, axis (0 0 1), angles in DEGREES unless `<compiler angle="radian">`. A body without a joint is welded to
//! its parent (a fixed joint). `<include>`, `<default>` classes and composite bodies are NOT expanded and are listed.
use crate::xml::{parse_xml, El};

pub struct MJoint { pub name: String, pub kind: String, pub parent: String, pub child: String, pub pos_m: [f64; 3], pub axis: [f64; 3], pub range: Option<(f64, f64)>, pub damping: Option<f64> }
pub struct MMotor { pub name: String, pub joint: String, pub gear: Option<f64> }
pub struct Model { pub name: String, pub links: Vec<(String, Option<f64>)>, pub joints: Vec<MJoint>, pub motors: Vec<MMotor>, pub notes: Vec<String> }

fn nums(s: Option<&str>) -> Vec<f64> { s.map(|v| v.split_whitespace().filter_map(|x| x.parse().ok()).collect()).unwrap_or_default() }
fn v3(s: Option<&str>, default: [f64; 3]) -> [f64; 3] { let v = nums(s); if v.len() >= 3 { [v[0], v[1], v[2]] } else { default } }

fn walk(body: &El, parent: &str, radians: bool, m: &mut Model) {
    let name = body.attr("name").map(String::from).unwrap_or_else(|| format!("body{}", m.links.len()));
    let mass = body.child("inertial").and_then(|i| i.attr("mass")).and_then(|v| v.parse().ok());
    m.links.push((name.clone(), mass));
    let pos = v3(body.attr("pos"), [0.0; 3]);
    let joints: Vec<&El> = body.children.iter().filter(|c| c.name == "joint" || c.name == "freejoint").collect();
    if parent != "world" || !joints.is_empty() {
        if joints.is_empty() {
            m.joints.push(MJoint { name: format!("weld_{name}"), kind: "fixed".into(), parent: parent.to_string(), child: name.clone(), pos_m: pos, axis: [0.0; 3], range: None, damping: None });
        }
        for j in joints {
            let kind = if j.name == "freejoint" { "free".to_string() } else { j.attr("type").unwrap_or("hinge").to_string() };
            let r = nums(j.attr("range"));
            let factor = if radians || kind == "slide" { 1.0 } else { std::f64::consts::PI / 180.0 };
            m.joints.push(MJoint { name: j.attr("name").map(String::from).unwrap_or_else(|| format!("joint_{name}")), kind, parent: parent.to_string(), child: name.clone(), pos_m: pos,
                axis: v3(j.attr("axis"), [0.0, 0.0, 1.0]), range: (r.len() == 2).then(|| (r[0] * factor, r[1] * factor)), damping: j.attr("damping").and_then(|v| v.parse().ok()) });
        }
    }
    for c in body.children.iter() {
        if c.name == "body" { walk(c, &name, radians, m); }
        else if c.name == "composite" || c.name == "include" { m.notes.push(format!("<{}> inside body {name} is not expanded", c.name)); }
    }
}

pub fn read(text: &str) -> Result<Model, String> {
    let root = parse_xml(text)?;
    if root.name != "mujoco" { return Err(format!("root element is <{}>, not <mujoco>", root.name)); }
    let radians = root.child("compiler").and_then(|c| c.attr("angle")) == Some("radian");
    let mut m = Model { name: root.attr("model").unwrap_or("").to_string(), links: Vec::new(), joints: Vec::new(), motors: Vec::new(), notes: Vec::new() };
    for tag in ["include", "default"] { if root.child(tag).is_some() { m.notes.push(format!("<{tag}> is not expanded: values it would supply are absent")); } }
    let world = root.child("worldbody").ok_or("no <worldbody>")?;
    m.links.push(("world".to_string(), None));
    for c in &world.children { if c.name == "body" { walk(c, "world", radians, &mut m); } }
    if let Some(actuators) = root.child("actuator") {
        for a in &actuators.children {
            let Some(joint) = a.attr("joint") else { continue };
            m.motors.push(MMotor { name: a.attr("name").map(String::from).unwrap_or_else(|| a.name.clone()), joint: joint.to_string(), gear: nums(a.attr("gear")).first().copied() });
        }
    }
    if m.links.len() == 1 { return Err("the worldbody holds no body".to_string()); }
    Ok(m)
}

#[cfg(test)]
mod tests {
    #[test]
    fn bodies_joints_degrees_and_motor_gears() {
        let x = r#"<mujoco model="arm"><worldbody><body name="upper" pos="0 0 1"><joint name="shoulder" range="-90 90"/><body name="tip" pos="0 0 0.5"/></body></worldbody><actuator><motor name="m1" joint="shoulder" gear="50"/></actuator></mujoco>"#;
        let m = super::read(x).unwrap();
        assert_eq!(m.links.len(), 3);
        assert_eq!((m.joints[0].kind.as_str(), m.joints[0].parent.as_str(), m.joints[1].kind.as_str()), ("hinge", "world", "fixed"));
        assert!((m.joints[0].range.unwrap().1 - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        assert_eq!(m.motors[0].gear, Some(50.0));
        assert!(super::read("<robot/>").is_err());
    }
}
