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

use crate::assistant_triggers::{event::Source, gate_probes::Watch, record::Trigger};

pub(in crate::workspace) fn validate(schedule: &str, brief: &str) -> Result<(), ()> {
    let (watch, _) = Watch::split(brief)?;
    let Some(watch) = watch else { return Ok(()) };
    let Ok(Source::Time(spec)) = Source::parse(schedule) else { return Err(()) };
    if matches!(spec, crate::schedule::Spec::Once { .. }) { return Err(()) }
    if let Watch::Gate(kind) = watch {
        GateDraft::edit(Some(&kind)).checked(true)?;
    }
    Ok(())
}

pub(super) fn summary(rule: &Trigger, now: i64) -> Option<String> {
    let (Some(watch), _) = Watch::split(&rule.brief).ok()? else { return None };
    if matches!(watch, Watch::Patrol(_)) { return Some(tr!("Read-only patrol · New items only").into()) }
    let zone = crate::assistant_triggers::make::zone_of(rule.tz.as_deref()).ok()?;
    let state = GateState::load(&Watch::file(rule)).ok()?;
    let info = GateSummary::new(&state, zone.local_of(now).div_euclid(86400));
    let baseline = info.baseline.as_deref().map(|value| crate::graphemes::head(value, 16)).unwrap_or("—");
    Some(tr_f!("Watch Gate · Baseline {value} · {left} of {total} wakes left today", value = baseline, left = info.remaining, total = info.limit))
}
