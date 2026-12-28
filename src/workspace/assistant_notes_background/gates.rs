//! State for the existing background editor. Rendering never starts a probe.
#![cfg(feature = "gui")]

use crate::assistant_triggers::gate::{DAILY_LIMIT, GateState, WatchGateKind};

#[derive(Clone, Debug, Default)]
pub(super) enum GateDraft {
    #[default]
    Off,
    PrChecks(String),
    BranchHead(String),
    Url(String),
}

impl GateDraft {
    pub(super) fn edit(gate: Option<&WatchGateKind>) -> Self {
        match gate {
            None => Self::Off,
            Some(WatchGateKind::PrChecks(n)) => Self::PrChecks(n.to_string()),
            Some(WatchGateKind::BranchHead(name)) => Self::BranchHead(name.clone()),
            Some(WatchGateKind::Url(url)) => Self::Url(url.clone()),
        }
    }

    /// Invalid input remains in the editor and cannot silently turn a gate off.
    pub(super) fn checked(&self, repeating: bool) -> Result<Option<WatchGateKind>, ()> {
        let gate = match self {
            Self::Off => return Ok(None),
            Self::PrChecks(n) => WatchGateKind::PrChecks(n.trim().parse().map_err(|_| ())?),
            Self::BranchHead(name) => WatchGateKind::BranchHead(name.trim().to_owned()),
            Self::Url(url) => WatchGateKind::Url(url.trim().to_owned()),
        };
        if repeating && gate.valid() { Ok(Some(gate)) } else { Err(()) }
    }
}

pub(super) struct GateSummary {
    pub baseline: Option<String>,
    pub remaining: u8,
    pub limit: u8,
}

impl GateSummary {
    pub(super) fn new(state: &GateState, day: i64) -> Self {
        Self { baseline: state.baseline(), remaining: state.remaining(day), limit: DAILY_LIMIT }
    }
}
