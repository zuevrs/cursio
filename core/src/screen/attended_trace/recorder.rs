use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const MAX_EVENTS: usize = 500;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TraceState {
    #[default]
    Off,
    Active,
    ProtectedPaused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraceEventKind {
    Preview, Show, Act, VisualProposal, VisualApprove, VisualDispatch, Refusal, Takeover, Verify, Pause, Stop,
}

// Redaction alone cannot distinguish arbitrary typed text from a description.
// Accept only protocol status labels, even when reading a file back for display.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Summary {
    Requested, Allowed, Denied, Succeeded, Failed, Redacted,
}

impl Summary {
    fn status(label: &str) -> Self {
        let safe = crate::report::redact(label);
        let short = crate::graphemes::head(&safe, 32);
        match short {
            "requested" => Self::Requested,
            "allowed" => Self::Allowed,
            "denied" => Self::Denied,
            "succeeded" => Self::Succeeded,
            "failed" => Self::Failed,
            _ => Self::Redacted,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Event {
    pub at_ms: u64,
    pub kind: TraceEventKind,
    pub summary: Summary,
}

#[derive(Default)]
pub struct TraceRecorder {
    state: TraceState,
    started_ms: u64,
    events: VecDeque<Event>,
    needs_prune: bool,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

impl TraceRecorder {
    /// Construct a fresh recorder only after the person opts in for this session.
    pub fn start() -> Self {
        Self { state: TraceState::Active, started_ms: now_ms(), ..Self::default() }
    }

    pub fn state(&self) -> TraceState {
        self.state
    }

    /// Pass a fixed status label and fresh protection flags. Treat unknown protection as enabled.
    pub fn record(&mut self, kind: TraceEventKind, status: &str, has_password_field: bool, secure_input: bool) {
        if self.state == TraceState::Off {
            return;
        }
        let protected = has_password_field || secure_input;
        let repeated = protected && self.state == TraceState::ProtectedPaused;
        self.state = if kind == TraceEventKind::Stop {
            TraceState::Off
        } else if protected {
            TraceState::ProtectedPaused
        } else {
            TraceState::Active
        };
        if repeated {
            return;
        }
        let (kind, summary) = if protected {
            (TraceEventKind::Pause, Summary::Redacted)
        } else {
            (kind, Summary::status(status))
        };
        if self.events.len() == MAX_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(Event { at_ms: now_ms(), kind, summary });
    }

    /// Flush once on the host's worker. Keep the ring for retry if the write fails.
    pub fn finish(&mut self, data_dir: &Path) -> io::Result<()> {
        self.state = TraceState::Off;
        if !self.events.is_empty() {
            super::storage::save_session(data_dir, self.started_ms, &self.events)?;
            self.events.clear();
            self.needs_prune = true;
        }
        if self.needs_prune {
            super::storage::prune(data_dir)?;
            self.needs_prune = false;
        }
        Ok(())
    }
}
