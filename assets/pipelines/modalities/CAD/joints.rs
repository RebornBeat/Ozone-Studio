//! Joint geometry an assembly's mates state (2026-12-17), for the kinematics pipeline (121).
//!
//! Which kinematic pair a single mate defines is a definition, not a judgement: an insert (concentric + flush) leaves one rotation, a concentric mate leaves a rotation and a
//! slide, a fixed mate leaves nothing, and gear / rack / screw mates state their coupling. A mate that defines no pair on its own (coincident, parallel ...) gives none.
//! The axis and the point are the ones the mate's geometry states; where it states none they are absent. Limits are not in a mate and are never filled.

use super::{AssemblyConstraint, AssemblyConstraintType as T};
use serde_json::{json, Value};

/// The stored record of a mate, or None for a mate that defines no kinematic pair. The whole constraint as stated is kept in the record, and a suppressed mate is kept and marked.
pub fn of(c: &AssemblyConstraint) -> Option<Value> {
    let axis = c.geometry_a.axis.or(c.geometry_b.axis);
    let point = c.geometry_a.point_mm.or(c.geometry_b.point_mm);
    let (kind, dof, coupling) = match &c.constraint_type {
        T::Insert if axis.is_some() => ("revolute", Some(1), Value::Null),
        T::Concentric if axis.is_some() => ("cylindrical", Some(2), Value::Null),
        T::Fixed | T::RigidGroup => ("fixed", Some(0), Value::Null),
        T::GearMate { ratio } => ("gear", None, json!({ "ratio": ratio })),
        T::RackPinion { pitch_mm } => ("rack_pinion", None, json!({ "pitch_mm": pitch_mm })),
        T::ScrewMate { pitch_mm_per_rev } => ("screw", Some(1), json!({ "pitch_mm_per_rev": pitch_mm_per_rev })),
        _ => return None,
    };
    Some(json!({
        "constraint_id": c.constraint_id,
        "joint_type": kind,
        "degrees_of_freedom": dof,
        "coupling": coupling,
        "component_a_id": c.component_a_id,
        "component_b_id": c.component_b_id,
        "axis": axis,
        "point_mm": point,
        "locked": c.is_locked,
        "suppressed": c.is_suppressed,
        "constraint": serde_json::to_value(c).unwrap_or(Value::Null),
        "basis": "the kinematic pair this one mate defines; other mates between the same two components may remove further freedom",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mate(t: T, axis: Option<[f64; 3]>) -> AssemblyConstraint {
        let mut c = AssemblyConstraint { constraint_type: t, component_a_id: 1, component_b_id: 2, ..Default::default() };
        c.geometry_a.axis = axis;
        c
    }

    #[test]
    fn an_insert_is_revolute_about_its_stated_axis() {
        let j = of(&mate(T::Insert, Some([0.0, 0.0, 1.0]))).unwrap();
        assert_eq!(j["joint_type"], "revolute");
        assert_eq!(j["axis"], json!([0.0, 0.0, 1.0]));
    }

    #[test]
    fn a_concentric_mate_keeps_the_slide() {
        assert_eq!(of(&mate(T::Concentric, Some([1.0, 0.0, 0.0]))).unwrap()["degrees_of_freedom"], 2);
    }

    #[test]
    fn a_mate_that_defines_no_pair_or_states_no_axis_gives_no_joint() {
        assert!(of(&mate(T::Parallel, Some([0.0, 0.0, 1.0]))).is_none());
        assert!(of(&mate(T::Insert, None)).is_none());
    }

    #[test]
    fn a_suppressed_mate_is_kept_and_marked() {
        let mut c = mate(T::GearMate { ratio: 3.0 }, None);
        c.is_suppressed = true;
        let j = of(&c).unwrap();
        assert_eq!(j["suppressed"], true);
        assert!(j["constraint"].is_object());
    }
}
