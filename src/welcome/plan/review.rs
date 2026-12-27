//! A new look replaces the selected program's answer even when its path is unchanged.
//! Other rows keep the session's normal discovery rules.

use crate::firstrun::{Probe, Row};
use super::Agent;

/// A reopened card must wait for this look. Even an interrupted check that
/// finishes without an answer must not leave the previous session on screen.
pub(crate) fn reopen(rows: &mut [Row], mut forget: impl FnMut(Agent)) {
    for row in rows {
        if row.here && matches!(row.probe, Probe::Answered { .. } | Probe::Silent | Probe::Broken(_)) {
            forget(row.agent);
            row.probe = Probe::Pending;
        }
    }
}

/// A missing PATH entry can still be resolved by the existing shell lookup. Let it
/// establish presence again, without carrying the old path or sign-in across.
pub(crate) fn refresh(rows: &mut [Row], mut now: Vec<Row>, selected: Option<Agent>) {
    if let Some(agent) = selected
        && let Some(row) = rows.iter_mut().find(|row| row.agent == agent)
    {
        if let Some(index) = now.iter().position(|fresh| fresh.agent == agent) {
            *row = now.remove(index);
        } else {
            row.here = false;
            row.program = None;
            row.probe = Probe::NotAsked;
        }
    }
    crate::firstrun::take_in(rows, now);
}

/// Only a present program that was eligible for the probe can answer. A configured
/// command is never probed and cannot inherit an earlier program's answer.
pub(crate) fn answer(rows: &mut [Row], agent: Agent, probe: Probe) {
    if let Some(row) = rows.iter_mut().find(|row| row.agent == agent && row.here && row.probe != Probe::NotAsked) {
        row.probe = probe;
    }
}

/// Shell aliases have no file to check. A known file, including an override, must
/// still be runnable before setup can touch settings or open a Thread.
pub(crate) fn present(row: &Row, executable: impl FnOnce(&std::path::Path) -> bool) -> bool {
    row.here && row.program.as_deref().is_none_or(executable)
}

#[cfg(test)]
mod tests;
