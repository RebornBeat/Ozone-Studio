//! F1 — the GRAPH FEEDBACK CONTRACT every modality's feedback loop uses (written 2026-11-25; EDITED; compiles 2026-12-14). docs/GRAPH_FEEDBACK_LOOPS_AUDIT_ALL_MODALITIES_2026-11-25.md §2.
//! (1) ON/OFF: `OZONE_FEEDBACK=off` is the global kill switch; each loop is OFF by default and turned on per loop (`OZONE_FEEDBACK_<LOOP>=on`) only after its gate passed —
//!     a loop never decides for itself that it helps. (2) EVIDENCE, NOT SELF-CONFIRMATION: `revised_by` must name relationships / graphs that are NOT derived from the same
//!     measurement (another modality, time, file, the corpus prior, or a constraint); `Run::new` refuses an empty evidence list. (3) RE-MEASURE, DO NOT OVERWRITE: callers
//!     keep the originals and emit revised values as new versions carrying this record. (4) BOUNDED + RECORDED: iterations and the change per iteration are kept.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Run { pub loop_name: String, pub revised_by: Vec<String>, pub iterations: usize, pub change_per_iteration: Vec<f64>, pub converged: bool, pub budget: usize, pub gate: Option<String> }
pub fn enabled(loop_name: &str) -> bool {
    if std::env::var("OZONE_FEEDBACK").map(|v| v == "off").unwrap_or(false) { return false; }
    std::env::var(format!("OZONE_FEEDBACK_{}", loop_name.to_uppercase())).map(|v| v == "on").unwrap_or(false)
}
impl Run {
    pub fn new(loop_name: &str, revised_by: Vec<String>, budget: usize, gate: Option<&str>) -> Result<Run, String> {
        if revised_by.is_empty() { return Err(format!("feedback loop {loop_name}: no independent evidence named (self-confirmation is not allowed)")); }
        Ok(Run { loop_name: loop_name.into(), revised_by, iterations: 0, change_per_iteration: vec![], converged: false, budget: budget.max(1), gate: gate.map(String::from) })
    }
    /// record one iteration's measured change; returns false when the budget is used up
    pub fn step(&mut self, change: f64) -> bool { self.iterations += 1; self.change_per_iteration.push(change); if change == 0.0 { self.converged = true; } self.iterations < self.budget && !self.converged }
}
