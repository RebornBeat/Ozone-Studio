//! Monitor — the activity hub and agent feed for Ozone-Studio's monitoring
//! surface (dashboard panel, browser plugin, ZCode connector).
//!
//! Forked from the gamedev-all-in-one activity-hub concept, adapted to the
//! store-contract architecture: the hub is in-memory ring buffer + poll API
//! (SSE/streaming can layer on later without changing the event shape).
//!
//! Everything that connects — ZCode itself, browser plugin, pipelines,
//! engines — is an AGENT in the connect-model registry
//! (`pipeline::RemotePipelines`); this module records what they DO.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

pub const MAX_EVENTS: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ActivityKind {
    Log,
    Agent,
    Tool,
    Job,
    Bridge,
    /// Browser-plugin / external-observer events.
    External,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ActivityLevel {
    Info,
    Ok,
    Warn,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityEvent {
    pub id: u64,
    /// Unix seconds.
    pub timestamp: u64,
    pub kind: ActivityKind,
    pub level: ActivityLevel,
    pub source: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<serde_json::Value>,
    /// Promoted out of `detail` when a real task id is present there (only
    /// the pipeline-executor dispatch/completion events include one) — kept
    /// `None` for every other event kind rather than guessed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<u64>,
}

#[derive(Default)]
pub struct ActivityHub {
    events: Mutex<Vec<ActivityEvent>>,
    next_id: AtomicU64,
}

impl ActivityHub {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record an event (ring buffer, oldest dropped past MAX_EVENTS).
    pub fn record(
        &self,
        kind: ActivityKind,
        level: ActivityLevel,
        source: &str,
        message: impl Into<String>,
        detail: Option<serde_json::Value>,
    ) -> ActivityEvent {
        let task_id = detail
            .as_ref()
            .and_then(|d| d.get("task_id"))
            .and_then(|v| v.as_u64());
        let event = ActivityEvent {
            id: self.next_id.fetch_add(1, Ordering::Relaxed),
            timestamp: now_secs(),
            kind,
            level,
            source: source.to_string(),
            message: message.into(),
            detail,
            task_id,
        };

        let mut events = self.events.lock().unwrap();
        events.push(event.clone());
        // every event is kept on disk; the ring below is only the live view
        if let Ok(line) = serde_json::to_string(&event) {
            let dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
            crate::durable_write::append(format!("{dir}/monitor/events.jsonl"), line);
        }
        let overflow = events.len().saturating_sub(MAX_EVENTS);
        if overflow > 0 {
            events.drain(0..overflow);
        }
        event
    }

    /// Most recent events, newest first, optionally filtered by kind.
    pub fn recent(
        &self,
        limit: usize,
        kind: Option<ActivityKind>,
    ) -> Vec<ActivityEvent> {
        let events = self.events.lock().unwrap();
        let limit = limit.min(MAX_EVENTS);
        let filtered: Vec<ActivityEvent> = events
            .iter()
            .filter(|e| kind.as_ref().map(|k| e.kind == *k).unwrap_or(true))
            .rev()
            .take(limit)
            .cloned()
            .collect();
        filtered
    }

    pub fn len(&self) -> usize {
        self.events.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_recent_filter() {
        let hub = ActivityHub::new();
        hub.record(ActivityKind::Agent, ActivityLevel::Info, "test", "a", None);
        hub.record(ActivityKind::Tool, ActivityLevel::Ok, "test", "b", None);
        hub.record(ActivityKind::Agent, ActivityLevel::Warn, "test", "c", None);

        let all = hub.recent(10, None);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].message, "c"); // newest first

        let agents = hub.recent(10, Some(ActivityKind::Agent));
        assert_eq!(agents.len(), 2);
        assert!(agents.iter().all(|e| e.kind == ActivityKind::Agent));
    }

    #[test]
    fn ring_buffer_caps() {
        let hub = ActivityHub::new();
        for i in 0..(MAX_EVENTS + 50) {
            hub.record(ActivityKind::Log, ActivityLevel::Info, "test", format!("{i}"), None);
        }
        assert_eq!(hub.len(), MAX_EVENTS);
        let recent = hub.recent(1, None);
        assert_eq!(recent[0].message, format!("{}", MAX_EVENTS + 49));
    }
}
