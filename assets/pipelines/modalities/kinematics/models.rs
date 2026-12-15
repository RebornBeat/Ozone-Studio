//! NATIVE SDF (Gazebo) and OpenSim `.osim` READERS (written 2026-12-03; EDITED; compiles and unit tests pass, 2026-12-14), on the shared XML reader. Both return the same links / joints
//! shape as the MJCF reader (`mjcf::Model`), with the joint kinds spelled as there: hinge | slide | ball | free | fixed | the file's own word otherwise. Only what the file states
//! is taken; what is not read (nested models, muscles, includes) is listed in `notes`. Units are metres and radians as both formats define.
use crate::mjcf::{MJoint, Model};
use crate::xml::{parse_xml, El};

fn nums(s: &str) -> Vec<f64> { s.split_whitespace().filter_map(|x| x.parse().ok()).collect() }
fn text_of(e: &El, child: &str) -> Option<String> { e.child(child).map(|c| c.text.trim().to_string()).filter(|t| !t.is_empty()) }
fn number(e: &El, child: &str) -> Option<f64> { text_of(e, child).and_then(|t| t.parse().ok()) }
fn vec3(e: Option<String>, default: [f64; 3]) -> [f64; 3] { let v = e.map(|t| nums(&t)).unwrap_or_default(); if v.len() >= 3 { [v[0], v[1], v[2]] } else { default } }

/// SDF: `<sdf>` → `<model>` (or `<world><model>`) → `<link>` and `<joint type><parent/><child/><axis>`.
pub fn sdf(text: &str) -> Result<Model, String> {
    let root = parse_xml(text)?;
    if root.name != "sdf" { return Err(format!("root element is <{}>, not <sdf>", root.name)); }
    let model = root.child("model").or_else(|| root.child("world").and_then(|w| w.child("model"))).ok_or("no <model>")?;
    let mut m = Model { name: model.attr("name").unwrap_or("").to_string(), links: Vec::new(), joints: Vec::new(), motors: Vec::new(), notes: Vec::new() };
    for tag in ["include", "model"] { if model.child(tag).is_some() { m.notes.push(format!("a nested <{tag}> is not expanded")); } }
    for l in model.all("link") {
        m.links.push((l.attr("name").unwrap_or("").to_string(), l.child("inertial").and_then(|i| number(i, "mass"))));
    }
    for j in model.all("joint") {
        let name = j.attr("name").unwrap_or("").to_string();
        let (Some(parent), Some(child)) = (text_of(j, "parent"), text_of(j, "child")) else { m.notes.push(format!("joint {name} names no parent / child: not read")); continue };
        let word = j.attr("type").unwrap_or("").to_string();
        let axis = j.child("axis");
        let limit = axis.and_then(|a| a.child("limit"));
        let range = limit.and_then(|l| Some((number(l, "lower")?, number(l, "upper")?)));
        let (kind, range) = match word.as_str() {
            "revolute" => ("hinge".to_string(), range),
            "continuous" => ("hinge".to_string(), None),
            "prismatic" => ("slide".to_string(), range),
            other => (other.to_string(), range),
        };
        if j.child("axis2").is_some() { m.notes.push(format!("joint {name}: its second axis is not represented")); }
        m.joints.push(MJoint {
            name, kind, parent, child,
            pos_m: vec3(text_of(j, "pose"), [0.0; 3]),
            axis: vec3(axis.and_then(|a| text_of(a, "xyz")), [0.0, 0.0, 1.0]),
            range,
            damping: axis.and_then(|a| a.child("dynamics")).and_then(|d| number(d, "damping")),
        });
    }
    if m.links.is_empty() { return Err("the model holds no link".to_string()); }
    Ok(m)
}

fn last_segment(path: &str) -> String { path.trim().rsplit('/').next().unwrap_or("").to_string() }

/// OpenSim: version 4 (`JointSet` joints naming two frames) and version 3 (`Body/Joint` naming `parent_body`).
pub fn osim(text: &str) -> Result<Model, String> {
    let root = parse_xml(text)?;
    if root.name != "OpenSimDocument" { return Err(format!("root element is <{}>, not <OpenSimDocument>", root.name)); }
    let model = root.child("Model").ok_or("no <Model>")?;
    let mut m = Model { name: model.attr("name").unwrap_or("").to_string(), links: vec![("ground".to_string(), None)], joints: Vec::new(), motors: Vec::new(), notes: Vec::new() };
    let objects = |set: &str| -> Vec<&El> { model.child(set).and_then(|s| s.child("objects")).map(|o| o.children.iter().collect()).unwrap_or_default() };
    let kind_of = |element: &str| match element {
        "PinJoint" => "hinge".to_string(),
        "SliderJoint" => "slide".to_string(),
        "BallJoint" => "ball".to_string(),
        "FreeJoint" => "free".to_string(),
        "WeldJoint" => "fixed".to_string(),
        other => other.to_string(),
    };
    for b in objects("BodySet").into_iter().filter(|b| b.name == "Body") {
        let name = b.attr("name").unwrap_or("").to_string();
        if name == "ground" { continue; }
        m.links.push((name.clone(), number(b, "mass")));
        // version 3: the joint is inside its child body
        if let Some(joint) = b.child("Joint").and_then(|j| j.children.first()) {
            if let Some(parent) = text_of(joint, "parent_body") {
                m.joints.push(MJoint {
                    name: joint.attr("name").unwrap_or("").to_string(), kind: kind_of(&joint.name), parent, child: name.clone(),
                    pos_m: vec3(text_of(joint, "location_in_parent"), [0.0; 3]), axis: [f64::NAN; 3], range: None, damping: None,
                });
            }
        }
    }
    for j in objects("JointSet") {
        let name = j.attr("name").unwrap_or("").to_string();
        let frames: Vec<&El> = j.child("frames").map(|f| f.children.iter().collect()).unwrap_or_default();
        // a socket names either one of the joint's own offset frames (which names the body) or a body directly
        let body_of = |socket: &str| -> Option<String> {
            let target = text_of(j, socket)?;
            let frame = frames.iter().find(|f| f.attr("name") == Some(last_segment(&target).as_str()));
            Some(match frame { Some(f) => last_segment(&text_of(f, "socket_parent")?), None => last_segment(&target) })
        };
        let (Some(parent), Some(child)) = (body_of("socket_parent_frame"), body_of("socket_child_frame")) else { m.notes.push(format!("joint {name}: its parent / child frames could not be resolved")); continue };
        m.joints.push(MJoint { name, kind: kind_of(&j.name), parent, child, pos_m: [f64::NAN; 3], axis: [f64::NAN; 3], range: None, damping: None });
    }
    let muscles = objects("ForceSet").len();
    if muscles > 0 { m.notes.push(format!("{muscles} force / muscle elements are not read")); }
    if m.links.len() == 1 { return Err("the model holds no body".to_string()); }
    Ok(m)
}

#[cfg(test)]
mod tests {
    #[test]
    fn sdf_links_and_joints() {
        let x = r#"<sdf version="1.7"><model name="arm"><link name="base"/><link name="upper"><inertial><mass>2.5</mass></inertial></link>
<joint name="j1" type="revolute"><parent>base</parent><child>upper</child><axis><xyz>0 1 0</xyz><limit><lower>-1</lower><upper>1</upper></limit></axis></joint></model></sdf>"#;
        let m = super::sdf(x).unwrap();
        assert_eq!(m.links, vec![("base".to_string(), None), ("upper".to_string(), Some(2.5))]);
        assert_eq!((m.joints[0].kind.as_str(), m.joints[0].range, m.joints[0].axis), ("hinge", Some((-1.0, 1.0)), [0.0, 1.0, 0.0]));
        assert!(super::sdf("<robot/>").is_err());
    }

    #[test]
    fn osim_version_four_frames_name_the_bodies() {
        let x = r#"<OpenSimDocument Version="40000"><Model name="leg"><BodySet><objects><Body name="femur"><mass>9</mass></Body></objects></BodySet>
<JointSet><objects><PinJoint name="hip"><socket_parent_frame>g_off</socket_parent_frame><socket_child_frame>f_off</socket_child_frame>
<frames><PhysicalOffsetFrame name="g_off"><socket_parent>/ground</socket_parent></PhysicalOffsetFrame><PhysicalOffsetFrame name="f_off"><socket_parent>/bodyset/femur</socket_parent></PhysicalOffsetFrame></frames></PinJoint></objects></JointSet></Model></OpenSimDocument>"#;
        let m = super::osim(x).unwrap();
        assert_eq!((m.joints[0].kind.as_str(), m.joints[0].parent.as_str(), m.joints[0].child.as_str()), ("hinge", "ground", "femur"));
        assert_eq!(m.links[1], ("femur".to_string(), Some(9.0)));
    }
}
