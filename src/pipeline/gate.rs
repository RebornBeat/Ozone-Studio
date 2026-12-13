//! PIPELINE ADMISSION GATE — universal order applied to pipeline calls
//! (operator, 2026-10-05: "we should never be skipping — it should all be
//! properly ordered").
//!
//! Replaces the hard reject at `executor.rs`'s concurrency cap (11th call
//! got an error and the caller's work was lost — the AMT branch lanes
//! swallowed it silently). Nothing is rejected here: every call is
//! ENQUEUED in the order it arrived and executes when a slot frees.
//!
//! Two-tier ordering (universal order: user work first, system work
//! fills in behind):
//!   `User`  — orchestrate steps, gates, anything a request is waiting on
//!   `Lane`  — AMT batch lanes (parallel, but below user work)
//!   `Loop`  — background loop calls (I-loop, assistant, meta, amt_loop)
//! Within a tier: strict FIFO. User tier always drains before Lane, Lane
//! before Loop.
//!
//! TASK-LOCAL DISCIPLINE (shared with the trace spine): the call tier lives in
//! a `tokio::task_local!` (`CALL_PRIORITY`, set by `with_priority`), exactly
//! like the trace context in `crate::trace` (`TRACE`, set by `with_trace`).
//! Both share the same limits: a `tokio::spawn`ed future does NOT inherit
//! them, and neither does `spawn_blocking` or a child process — so every
//! spawned future that makes pipeline calls must be wrapped by hand with
//! `with_priority(..)` AND `with_trace(..)` (the loops, AMT lane spawns and
//! the confirmation-vote JoinSet already do this for the tier). An unwrapped
//! spawn silently degrades: its calls are admitted as `User` and run
//! untraced. Anything the child process needs from either must be copied
//! into its command/env BEFORE the move into `spawn_blocking`
//! (`executor::invoke_pipeline` does this for the trace).
//!
//! Safety: this gate REPLACES nothing safety-critical — the adapter and
//! metered watchdogs still bound every call once it executes; the gate
//! only orders the START. Queue depth and wait times are real metrics
//! (take_snapshot) for the monitor — never fabricated.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::Instant;

/// Who is asking to run a pipeline. Order of the enum = priority order
/// (User drains first).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CallPriority {
    User,
    Lane,
    Loop,
}

// THE HIERARCHY (operator 2026-12-13): global ceiling → workspace → project → task → the calls that task makes (pipelines, graph building).
// A call is admitted only when EVERY level above it has room; levels without a cap of their own are bounded by what is above them.
tokio::task_local! {
    /// work with no trace of its own (a graph-building job): its lane and where it belongs
    static OWN_LANE: (String, u64, u64);
    /// set for a call that came back from a running pipeline (which already holds a slot): the trace it belongs to
    static NESTED: String;
}

/// trace id → (project id, workspace id); 0 = none. Keyed by trace so spawned futures and nested calls of the task keep their place.
fn trace_scopes() -> &'static Mutex<HashMap<String, (u64, u64)>> {
    static M: std::sync::OnceLock<Mutex<HashMap<String, (u64, u64)>>> = std::sync::OnceLock::new();
    M.get_or_init(Default::default)
}

/// Said once where a walk starts: everything under this trace counts against this project and workspace.
pub fn bind_trace_scope(trace_id: &str, project_id: u64, workspace_id: u64) {
    trace_scopes().lock().unwrap().insert(trace_id.to_string(), (project_id, workspace_id));
}

/// Run `f` as one task's lane in this project / workspace (for work that has no trace).
pub async fn in_lane<F: std::future::Future>(lane: String, project_id: u64, workspace_id: u64, f: F) -> F::Output {
    OWN_LANE.scope((lane, project_id, workspace_id), f).await
}

/// Run `f` as a call made from inside a running pipeline of this trace.
pub async fn as_nested<F: std::future::Future>(trace_id: String, f: F) -> F::Output {
    NESTED.scope(trace_id, f).await
}

/// (task lane, project, workspace, nested) of the call being made
fn current_place() -> (String, u64, u64, bool) {
    let nested = NESTED.try_with(|t| t.clone()).ok();
    if let Ok((lane, p, w)) = OWN_LANE.try_with(|v| v.clone()) {
        return (lane, p, w, nested.is_some());
    }
    let lane = nested.clone().filter(|t| !t.is_empty()).or_else(|| crate::trace::current_trace().map(|t| t.trace_id)).unwrap_or_else(|| "untraced".to_string());
    let (p, w) = trace_scopes().lock().unwrap().get(&lane).copied().unwrap_or((0, 0));
    (lane, p, w, nested.is_some())
}

fn has_room(scopes: &[String], used: &HashMap<String, usize>, caps: &HashMap<String, usize>) -> bool {
    scopes.iter().all(|s| caps.get(s).map_or(true, |cap| used.get(s).copied().unwrap_or(0) < *cap))
}

/// Next waiter of one tier: the head of each lane whose scope has room; among those the lane served longest ago (ties: arrival).
fn next_in_tier(tier: &VecDeque<Waiter>, served: &HashMap<String, u64>, used: &HashMap<String, usize>, caps: &HashMap<String, usize>) -> Option<usize> {
    let mut seen = std::collections::HashSet::new();
    let mut best: Option<(u64, u64, usize)> = None;
    for (pos, w) in tier.iter().enumerate() {
        if !seen.insert(w.lane.as_str()) || !has_room(&w.scopes, used, caps) {
            continue;
        }
        let key = (served.get(&w.lane).copied().unwrap_or(0), w.seq, pos);
        if best.map_or(true, |b| key < b) {
            best = Some(key);
        }
    }
    best.map(|(_, _, pos)| pos)
}

struct Waiter {
    lane: String,
    /// every level it counts against below the global ceiling: its workspace, its project
    scopes: Vec<String>,
    nested: bool,
    priority: CallPriority,
    seq: u64,
    enqueued_at: Instant,
    tx: tokio::sync::oneshot::Sender<()>,
}

/// The admission gate. One per process (the executor holds it).
pub struct OrderedPipelineGate {
    max_active: usize,
    /// Waiters older than this are granted past strict tier order (see the
    /// starvation-guard notes). Per-gate so tests can shorten it without
    /// leaking into parallel tests through a process-global.
    age_grant_ms: u64,
    inner: Mutex<GateInner>,
    next_seq: std::sync::atomic::AtomicU64,
}

struct GateInner {
    active: usize,
    /// caps of the scopes that have their own lanes; a scope not listed is bounded by `max_active` only
    caps: HashMap<String, usize>,
    used: HashMap<String, usize>,
    /// lane → grant counter when it was last served (turn-taking between tasks)
    served: HashMap<String, u64>,
    grants: u64,
    /// FIFO per tier; User drained before Lane, Lane before Loop.
    waiters: [VecDeque<Waiter>; 3],
    total_enqueued: u64,
    total_executed: u64,
    total_wait_ms_peak: u64,
    /// Grants made past max_active by the starvation guard (see
    /// force_grant_aged) — real metrics, never folded into "executed".
    total_overflow_grants: u64,
}

/// A waiter queued longer than this is granted on the next slot OR by the
/// starvation guard, whichever comes first. Rationale: (a) tier priority
/// must not become indefinite starvation for Loop/Lane work under sustained
/// user traffic; (b) a nested/remote dispatch that calls back into the host
/// while holding its own ticket can deadlock a fully-saturated gate — the
/// callback sits in the queue and NO release() can ever fire. The guard's
/// grant breaks that circular wait from outside; overflow is bounded by the
/// number of aged waiters (the nesting depth), reported in the snapshot.
const AGE_GRANT_DEFAULT_MS: u64 = 90_000;

fn tier_index(p: CallPriority) -> usize {
    match p {
        CallPriority::User => 0,
        CallPriority::Lane => 1,
        CallPriority::Loop => 2,
    }
}

impl OrderedPipelineGate {
    pub fn new(max_active: usize) -> Self {
        Self {
            max_active: max_active.max(1),
            age_grant_ms: AGE_GRANT_DEFAULT_MS,
            inner: Mutex::new(GateInner {
                active: 0,
                caps: HashMap::new(),
                used: HashMap::new(),
                served: HashMap::new(),
                grants: 0,
                waiters: [VecDeque::new(), VecDeque::new(), VecDeque::new()],
                total_enqueued: 0,
                total_executed: 0,
                total_wait_ms_peak: 0,
                total_overflow_grants: 0,
            }),
            next_seq: std::sync::atomic::AtomicU64::new(0),
        }
    }

    /// Lane caps per scope ("project:<id>" / "workspace:<id>"). `max_active` stays the ceiling over all of them.
    pub fn set_scope_caps(&self, caps: HashMap<String, usize>) {
        let mut g = self.inner.lock().unwrap();
        g.caps = caps.into_iter().map(|(k, v)| (k, v.max(1))).collect();
        self.dispatch(&mut g);
    }

    fn grant(g: &mut GateInner, w: Waiter) {
        if w.tx.is_closed() {
            return; // cancelled while queued: it takes no slot
        }
        g.active += 1;
        g.total_executed += 1;
        g.grants += 1;
        for s in &w.scopes {
            *g.used.entry(s.clone()).or_insert(0) += 1;
        }
        g.served.insert(w.lane, g.grants);
        g.total_wait_ms_peak = g.total_wait_ms_peak.max(w.enqueued_at.elapsed().as_millis() as u64);
        let _ = w.tx.send(());
    }

    /// Fill free slots: User → Lane → Loop; inside a tier one lane per task, turns taken, arrival order kept within a lane.
    fn dispatch(&self, g: &mut GateInner) {
        while g.active < self.max_active {
            // STARVATION BOUND: the oldest aged waiter goes first (it is also the head of its lane) — within the ceiling and the caps
            let aged = g.waiters.iter().enumerate()
                .flat_map(|(t, q)| q.iter().enumerate().map(move |(p, w)| (t, p, w)))
                .filter(|(_, _, w)| w.enqueued_at.elapsed() >= self.age_grant() && has_room(&w.scopes, &g.used, &g.caps))
                .min_by_key(|(_, _, w)| w.seq)
                .map(|(t, p, _)| (t, p));
            let next = aged.or_else(|| (0..3).find_map(|t| next_in_tier(&g.waiters[t], &g.served, &g.used, &g.caps).map(|p| (t, p))));
            let Some((t, pos)) = next else { return };
            if let Some(w) = g.waiters[t].remove(pos) {
                Self::grant(g, w);
            }
        }
    }

    /// Enqueue the call and await its turn. ALWAYS resolves — nothing is rejected or skipped; the only delay is the wait for a slot.
    pub async fn admit(&self, priority: CallPriority) -> AdmissionTicket<'_> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let seq = self.next_seq.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (lane, project, workspace, nested) = current_place();
        let scopes = vec![format!("workspace:{workspace}"), format!("project:{project}")];
        {
            let mut g = self.inner.lock().unwrap();
            g.total_enqueued += 1;
            g.waiters[tier_index(priority)].push_back(Waiter { lane, scopes: scopes.clone(), nested, priority, seq, enqueued_at: Instant::now(), tx });
            self.dispatch(&mut g);
        }
        let _ = rx.await; // the sender is in the queue (or already fired), so the wake-up cannot be lost
        AdmissionTicket { scopes, enqueued_at: Instant::now(), gate: self }
    }

    /// Release a slot of this scope and hand free slots to the next waiters.
    fn release(&self, scopes: &[String]) {
        let mut g = self.inner.lock().unwrap();
        g.active = g.active.saturating_sub(1);
        for s in scopes {
            if let Some(n) = g.used.get_mut(s) {
                *n = n.saturating_sub(1);
            }
        }
        self.dispatch(&mut g);
    }

    /// Grant every waiter older than AGE_GRANT_AFTER, even past max_active
    /// (overflow). Called by the gate's own keeper thread: this is the ONLY
    /// path that can break a fully-saturated nested-callback deadlock, where
    /// every ticket is held by a call waiting on a queued callback and no
    /// release() can ever fire. Returns how many were granted.
    pub fn force_grant_aged(&self) -> usize {
        let mut granted = 0usize;
        let mut guard = self.inner.lock().unwrap();
        let g = &mut *guard;
        for t in 0..3 {
            let mut pos = 0;
            while pos < g.waiters[t].len() {
                // only a nested call may pass the ceiling: its parent holds a slot and waits for it, so no release can ever come
                let aged = g.waiters[t][pos].nested && g.waiters[t][pos].enqueued_at.elapsed() >= self.age_grant();
                if !aged {
                    pos += 1;
                    continue;
                }
                let w = g.waiters[t].remove(pos).unwrap();
                if w.tx.is_closed() {
                    continue; // cancelled while queued: no slot accounting
                }
                g.total_overflow_grants += 1;
                granted += 1;
                Self::grant(g, w);
                // do not advance pos: the next element shifted into it
            }
        }
        if granted > 0 {
            tracing::warn!(
                granted,
                active = g.active,
                max_active = self.max_active,
                "gate starvation guard granted aged waiter(s) past max_active — sustained saturation or a nested-callback deadlock just broke"
            );
        }
        granted
    }

    fn age_grant(&self) -> std::time::Duration {
        std::time::Duration::from_millis(self.age_grant_ms)
    }

    /// TEST-ONLY constructor with a shortened aging threshold.
    #[cfg(test)]
    fn new_with_age_grant(max_active: usize, age_grant_ms: u64) -> Self {
        let mut g = Self::new(max_active);
        g.age_grant_ms = age_grant_ms;
        g
    }

    /// Spawn the starvation-guard keeper: every 5s it grants waiters older
    /// than the aging threshold even past max_active. This is the only
    /// enforcer that can break a fully-saturated nested-callback deadlock
    /// (every ticket held by a call waiting on a queued callback — no
    /// release() can ever fire). Exits when the gate is dropped.
    pub fn spawn_keeper(self: &std::sync::Arc<Self>) {
        let weak = std::sync::Arc::downgrade(self);
        let spawned = std::thread::Builder::new()
            .name("gate-starvation-keeper".into())
            .spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(5));
                let Some(gate) = weak.upgrade() else { return };
                gate.force_grant_aged();
                drop(gate);
            });
        if spawned.is_err() {
            tracing::warn!("gate starvation keeper failed to spawn — aged waiters still get grants on every release(), but a fully-saturated nested deadlock would need operator intervention");
        }
    }

    /// Real gate metrics for the monitor — measured, never estimated.
    pub fn snapshot(&self) -> GateSnapshot {
        let g = self.inner.lock().unwrap();
        GateSnapshot {
            active: g.active,
            max_active: self.max_active,
            queued: [
                g.waiters[0].len(),
                g.waiters[1].len(),
                g.waiters[2].len(),
            ],
            total_enqueued: g.total_enqueued,
            total_executed: g.total_executed,
            peak_wait_ms: g.total_wait_ms_peak,
            total_overflow_grants: g.total_overflow_grants,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GateSnapshot {
    pub active: usize,
    pub max_active: usize,
    /// Queued per tier: [user, lane, loop]
    pub queued: [usize; 3],
    pub total_enqueued: u64,
    pub total_executed: u64,
    pub peak_wait_ms: u64,
    /// Grants past max_active by the starvation guard.
    pub total_overflow_grants: u64,
}

/// Held from grant until the caller finishes; releasing it hands the slot
/// to the next waiter in order. Forgetting to release would wedge the gate,
/// so the ticket releases on Drop.
pub struct AdmissionTicket<'a> {
    scopes: Vec<String>,
    enqueued_at: Instant,
    gate: &'a OrderedPipelineGate,
}

impl AdmissionTicket<'_> {
    pub fn wait_ms_so_far(&self) -> u64 {
        self.enqueued_at.elapsed().as_millis() as u64
    }
}

impl Drop for AdmissionTicket<'_> {
    fn drop(&mut self) {
        self.gate.release(&self.scopes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiter(lane: &str, scope: &str, seq: u64) -> Waiter {
        Waiter { lane: lane.into(), scopes: vec![scope.into()], nested: false, priority: CallPriority::User, seq, enqueued_at: Instant::now(), tx: tokio::sync::oneshot::channel().0 }
    }

    #[test]
    fn tasks_take_turns_keep_their_order_and_respect_scope_caps() {
        let q: VecDeque<Waiter> = [waiter("a", "global", 1), waiter("a", "global", 2), waiter("b", "project:7", 3)].into();
        let (none, caps): (HashMap<String, u64>, HashMap<String, usize>) = (HashMap::new(), [("project:7".to_string(), 1)].into());
        assert_eq!(next_in_tier(&q, &none, &HashMap::new(), &caps), Some(0), "first come: lane a's head");
        let served: HashMap<String, u64> = [("a".to_string(), 1)].into();
        assert_eq!(next_in_tier(&q, &served, &HashMap::new(), &caps), Some(2), "a was just served: b's turn, ahead of a's second call");
        let full: HashMap<String, usize> = [("project:7".to_string(), 1)].into();
        assert_eq!(next_in_tier(&q, &served, &full, &caps), Some(0), "b's project is at its cap");
    }

    #[test]
    fn grants_immediately_when_slots_free() {
        let gate = OrderedPipelineGate::new(2);
        let _a = futures_test_block(&gate, CallPriority::User);
        let _b = futures_test_block(&gate, CallPriority::Lane);
        let snap = gate.snapshot();
        assert_eq!(snap.active, 2);
        assert_eq!(snap.queued, [0, 0, 0]);
    }

    // Tiny sync helper — the gate's admit is async only because of the
    // oneshot await; under no contention it completes without parking.
    fn futures_test_block<'a>(
        gate: &'a OrderedPipelineGate,
        p: CallPriority,
    ) -> AdmissionTicket<'a> {
        tokio_test_block_on(gate.admit(p))
    }

    fn tokio_test_block_on<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(f)
    }

    #[tokio::test]
    async fn user_tier_drains_before_loop() {
        let gate = std::sync::Arc::new(OrderedPipelineGate::new(1));
        let order = std::sync::Arc::new(std::sync::Mutex::new(Vec::<&'static str>::new()));
        let held = gate.admit(CallPriority::User).await;

        let (g, o) = (gate.clone(), order.clone());
        let loop_h = tokio::spawn(async move {
            let _t = g.admit(CallPriority::Loop).await;
            o.lock().unwrap().push("loop");
        });
        while gate.snapshot().queued[2] < 1 {
            tokio::task::yield_now().await;
        }
        let (g, o) = (gate.clone(), order.clone());
        let user_h = tokio::spawn(async move {
            let _t = g.admit(CallPriority::User).await;
            o.lock().unwrap().push("user");
        });
        while gate.snapshot().queued[0] < 1 {
            tokio::task::yield_now().await;
        }

        drop(held);
        loop_h.await.unwrap();
        user_h.await.unwrap();
        assert_eq!(*order.lock().unwrap(), vec!["user", "loop"]);
    }

    #[tokio::test]
    async fn starvation_guard_grants_without_release() {
        let gate = std::sync::Arc::new(OrderedPipelineGate::new_with_age_grant(1, 0));
        let held = gate.admit(CallPriority::User).await;

        let g = gate.clone();
        let waiter = tokio::spawn(as_nested(String::new(), async move {
            let _t = g.admit(CallPriority::Loop).await;
            true
        }));
        while gate.snapshot().queued[2] < 1 {
            tokio::task::yield_now().await;
        }
        // No release() ever fires — the guard must break the wait.
        let granted = gate.force_grant_aged();
        assert_eq!(granted, 1, "aged waiter must be force-granted");
        // Assert BEFORE awaiting the waiter: its ticket drops when the task
        // finishes, and the test task must observe the overflow state first.
        let snap = gate.snapshot();
        assert_eq!(snap.active, 2, "overflow grant past max_active");
        assert_eq!(snap.total_overflow_grants, 1);
        assert!(waiter.await.unwrap(), "force-granted waiter must proceed");
        drop(held); // both tickets drop → release twice → active 0
    }

    #[tokio::test]
    async fn cancelled_waiter_does_not_leak_a_slot() {
        let gate = std::sync::Arc::new(OrderedPipelineGate::new(1));
        let held = gate.admit(CallPriority::User).await;

        let g = gate.clone();
        let waiter = tokio::spawn(async move {
            let _t = g.admit(CallPriority::Loop).await;
        });
        while gate.snapshot().queued[2] < 1 {
            tokio::task::yield_now().await;
        }
        waiter.abort();
        let _ = waiter.await;

        drop(held);
        let granted = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            gate.admit(CallPriority::User),
        )
        .await;
        assert!(granted.is_ok(), "a cancelled waiter consumed the only slot");
    }
}

tokio::task_local! {
    static CALL_PRIORITY: CallPriority;
}

/// Tags the pipeline calls made inside `fut` with an origin tier. Untagged calls are User.
pub fn with_priority<F: std::future::Future>(
    priority: CallPriority,
    fut: F,
) -> impl std::future::Future<Output = F::Output> {
    CALL_PRIORITY.scope(priority, fut)
}

pub fn current_call_priority() -> CallPriority {
    CALL_PRIORITY.try_with(|p| *p).unwrap_or(CallPriority::User)
}
