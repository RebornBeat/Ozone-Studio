//! NATIVE MJCF (MuJoCo XML) READER (written 2026-12-03; EDITED; compiles and unit tests pass, 2026-12-14), on the shared XML reader: bodies, their joints and motor gears as the file states them.
//! The format's own defaults are applied: joint type `hinge`, axis (0 0 1), angles in DEGREES unless `<compiler angle="radian">`, a joint
//! limited when it states a range (unless `limited="false"`, or `autolimits="false"` without `limited="true"`). `<default>` classes are
//! inherited as MuJoCo does (element `class`, else the nearest body `childclass`, else the main class) and `<include>` files are expanded
//! relative to the model's folder. A body without a joint is welded to its parent. Composite / flexcomp bodies are NOT expanded and are listed.
use crate::xml::{parse_xml, El};

pub struct MJoint { pub name: String, pub kind: String, pub parent: String, pub child: String, pub pos_m: [f64; 3], pub axis: [f64; 3], pub range: Option<(f64, f64)>, pub damping: Option<f64> }
pub struct MMotor { pub name: String, pub joint: String, pub gear: Option<f64> }
pub struct Model { pub name: String, pub links: Vec<(String, Option<f64>)>, pub joints: Vec<MJoint>, pub motors: Vec<MMotor>, pub notes: Vec<String> }

fn nums(s: Option<&str>) -> Vec<f64> { s.map(|v| v.split_whitespace().filter_map(|x| x.parse().ok()).collect()).unwrap_or_default() }
fn v3(s: Option<&str>, default: [f64; 3]) -> [f64; 3] { let v = nums(s); if v.len() >= 3 { [v[0], v[1], v[2]] } else { default } }

/// class → element tag → attributes, each class starting from its parent's.
type Classes = std::collections::BTreeMap<String, std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>>;

fn collect_defaults(e: &El, class: &str, classes: &mut Classes) {
    for c in &e.children {
        if c.name == "default" {
            let name = c.attr("class").unwrap_or(class).to_string();
            if name != class { let inherited = classes.get(class).cloned().unwrap_or_default(); classes.entry(name.clone()).or_insert(inherited); }
            collect_defaults(c, &name, classes);
        } else {
            let attrs = classes.entry(class.to_string()).or_default().entry(c.name.clone()).or_default();
            for (k, v) in &c.attrs { attrs.insert(k.clone(), v.clone()); }
        }
    }
}

struct Ctx { classes: Classes, radians: bool, autolimits: bool }

impl Ctx {
    /// An element's attribute: its own, else its class's default for this tag.
    fn attr<'b>(&'b self, e: &'b El, tag: &str, class: Option<&str>, key: &str) -> Option<&'b str> {
        e.attr(key).or_else(|| {
            let class = e.attr("class").or(class).unwrap_or("main");
            self.classes.get(class).or_else(|| self.classes.get("main")).and_then(|t| t.get(tag)).and_then(|a| a.get(key)).map(String::as_str)
        })
    }
}

/// The joint axis is a direction: stored as a unit vector (as MuJoCo does); a zero vector stays as written.
fn unit(v: [f64; 3]) -> [f64; 3] { let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt(); if n > 0.0 { [v[0] / n, v[1] / n, v[2] / n] } else { v } }

fn walk(body: &El, parent: &str, ctx: &Ctx, inherited: Option<&str>, m: &mut Model) {
    let class = body.attr("childclass").or(inherited);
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
            let free = j.name == "freejoint";
            let get = |k: &str| if free { j.attr(k) } else { ctx.attr(j, "joint", class, k) };
            let kind = if free { "free".to_string() } else { get("type").unwrap_or("hinge").to_string() };
            let r = nums(get("range"));
            let limited = match get("limited") { Some("true") => true, Some("false") => false, _ => ctx.autolimits };
            let factor = if ctx.radians || kind == "slide" { 1.0 } else { std::f64::consts::PI / 180.0 };
            m.joints.push(MJoint { name: j.attr("name").map(String::from).unwrap_or_else(|| format!("joint_{name}")), kind, parent: parent.to_string(), child: name.clone(), pos_m: pos,
                axis: unit(v3(get("axis"), [0.0, 0.0, 1.0])), range: (r.len() == 2 && limited).then(|| (r[0] * factor, r[1] * factor)), damping: get("damping").and_then(|v| v.parse().ok()) });
        }
    }
    for c in body.children.iter() {
        if c.name == "body" { walk(c, &name, ctx, class, m); }
        else if c.name == "composite" || c.name == "flexcomp" { m.notes.push(format!("<{}> inside body {name} is not expanded", c.name)); }
    }
}

/// Replace every `<include file="…">` with the children of that file's root (paths relative to the model's folder).
fn expand(e: &mut El, dir: &std::path::Path, open: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    let mut out = Vec::with_capacity(e.children.len());
    for mut c in std::mem::take(&mut e.children) {
        if c.name == "include" {
            let file = dir.join(c.attr("file").ok_or("<include> without a file")?);
            if open.contains(&file) { return Err(format!("{}: includes itself", file.display())); }
            let mut inner = parse_xml(&std::fs::read_to_string(&file).map_err(|x| format!("included {}: {x}", file.display()))?)?;
            open.push(file);
            expand(&mut inner, dir, open)?;
            open.pop();
            out.extend(inner.children);
        } else {
            expand(&mut c, dir, open)?;
            out.push(c);
        }
    }
    e.children = out;
    Ok(())
}

/// A model file: its includes are read from beside it.
pub fn read_path(path: &str) -> Result<Model, String> {
    let mut root = parse_xml(&std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?)?;
    expand(&mut root, std::path::Path::new(path).parent().unwrap_or(std::path::Path::new(".")), &mut Vec::new())?;
    model(&root)
}

pub fn read(text: &str) -> Result<Model, String> {
    let root = parse_xml(text)?;
    model(&root)
}

fn model(root: &El) -> Result<Model, String> {
    if root.name != "mujoco" { return Err(format!("root element is <{}>, not <mujoco>", root.name)); }
    let compiler = |k: &str| root.all("compiler").filter_map(|c| c.attr(k)).last();
    let mut classes = Classes::new();
    classes.entry("main".to_string()).or_default();
    for d in root.all("default") { collect_defaults(d, d.attr("class").unwrap_or("main"), &mut classes); }
    let ctx = Ctx { classes, radians: compiler("angle") == Some("radian"), autolimits: compiler("autolimits") != Some("false") };
    let mut m = Model { name: root.attr("model").unwrap_or("").to_string(), links: vec![("world".to_string(), None)], joints: Vec::new(), motors: Vec::new(), notes: Vec::new() };
    let mut worlds = 0;
    for world in root.all("worldbody") { worlds += 1; for c in &world.children { if c.name == "body" { walk(c, "world", &ctx, world.attr("childclass"), &mut m); } } }
    if worlds == 0 { return Err("no <worldbody>".into()); }
    for actuators in root.all("actuator") {
        for a in &actuators.children {
            let Some(joint) = ctx.attr(a, &a.name, None, "joint") else { continue };
            m.motors.push(MMotor { name: a.attr("name").map(String::from).unwrap_or_else(|| a.name.clone()), joint: joint.to_string(), gear: nums(ctx.attr(a, &a.name, None, "gear")).first().copied() });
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
        let d = r#"<mujoco><default><joint axis="0 1 0"/><default class="leg"><joint range="0 90" damping="2"/></default></default><worldbody><body name="a" childclass="leg"><joint name="j1"/><joint name="j2" class="main"/></body></worldbody></mujoco>"#;
        let m = super::read(d).unwrap();
        assert_eq!((m.joints[0].axis, m.joints[0].damping, m.joints[0].range.is_some()), ([0.0, 1.0, 0.0], Some(2.0), true));
        assert_eq!((m.joints[1].axis, m.joints[1].range), ([0.0, 1.0, 0.0], None));
    }
}
