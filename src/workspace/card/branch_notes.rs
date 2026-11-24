//! What the Branch view keeps under its line about the checks when a check has failed (b3396): the notes that GitHub holds for the job of the check (a file, a line and a
//! message each), the first five of them, and `More on GitHub` where there are more. It is data and knows no window: `ship/branch.rs` reads what it is made from, one `gh api`
//! call for each failing check (`gitops::annotations`), `branch_view::plan` carries it as `Plan::failing`, and `branch_block` draws it.
//!
//! Only the first three failing checks that have an address are looked at, and only where the pull request is open: a closed or merged one has no checks to mend.

use crate::gitops::annotations::{Annotated, Note};
use crate::gitops::{self, CheckState, Pr, PrState};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How many failing checks are read and shown; one `gh api` call is made for each.
pub(in crate::workspace) const MOST_CHECKS: usize = 3;

/// How many notes stand under one check. Where a check has more, the row after them is `More on GitHub`.
pub(in crate::workspace) const MOST_NOTES: usize = 5;

/// How long a read that failed (no network, not signed in, a check that GitHub keeps no notes for) is left alone before it is made again. One that came is kept for as long as
/// the check fails: the notes of a job that has ended do not change.
const RETRY_AFTER: Duration = Duration::from_secs(300);

/// What was read of one failing check, and when.
pub(in crate::workspace) struct Read {
    pub at: Instant,
    pub said: Result<Annotated, gitops::Error>,
}

/// What a folder has read of the checks of its pull request, by the address of each check.
pub(in crate::workspace) type Reads = HashMap<String, Read>;

/// The failing checks of an open pull request that have an address to be read from, as `(name, address)` in the order that the pull request lists them, at most `MOST_CHECKS`.
pub(in crate::workspace) fn failing(pr: &Pr) -> Vec<(&str, &str)> {
    if pr.state != PrState::Open {
        return Vec::new();
    }
    pr.checks
        .items
        .iter()
        .filter(|check| check.state == CheckState::Failed)
        .filter_map(|check| Some((check.name.as_str(), check.url.as_deref()?)))
        .take(MOST_CHECKS)
        .collect()
}

/// What was read of a check that no longer fails, or is no longer among the ones looked at, is dropped: a branch that is pushed to again and again keeps what its pull request has now.
pub(in crate::workspace) fn forget_stale(pr: &Pr, read: &mut Reads) {
    let keep: Vec<&str> = failing(pr).into_iter().map(|(_, address)| address).collect();
    read.retain(|address, _| keep.contains(&address.as_str()));
}

/// The addresses to read now: the failing checks that were not read yet, and those whose read failed `RETRY_AFTER` ago or longer.
pub(in crate::workspace) fn to_read(pr: &Pr, read: &Reads, now: Instant) -> Vec<String> {
    failing(pr)
        .into_iter()
        .map(|(_, address)| address)
        .filter(|address| read.get(*address).is_none_or(|had| had.said.is_err() && now.saturating_duration_since(had.at) >= RETRY_AFTER))
        .map(str::to_string)
        .collect()
}

/// What stands under one failing check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Failing {
    pub name: String,
    /// The first `MOST_NOTES` notes, the worst first.
    pub notes: Vec<Note>,
    /// The address of the check, where it has more notes than are shown.
    pub more: Option<String>,
}

/// The sections of the view, one for each failing check whose notes were read and are not none. A check that was not read, whose read failed or that GitHub has nothing to say of has no
/// section: the line about the checks is all that the view says of it.
pub(in crate::workspace) fn section(pr: &Pr, read: &Reads) -> Vec<Failing> {
    failing(pr)
        .into_iter()
        .filter_map(|(name, address)| {
            let Ok(annotated) = &read.get(address)?.said else { return None };
            if annotated.notes.is_empty() {
                return None;
            }
            Some(Failing {
                name: name.to_string(),
                notes: annotated.notes.iter().take(MOST_NOTES).cloned().collect(),
                more: (annotated.notes.len() > MOST_NOTES).then(|| address.to_string()),
            })
        })
        .collect()
}

/// How many rows of the view the sections take: a row for the name of each check, one for each of its notes and one for `More on GitHub` where it is there.
pub(in crate::workspace) fn rows(sections: &[Failing]) -> usize {
    sections.iter().map(|one| 1 + one.notes.len() + usize::from(one.more.is_some())).sum()
}

#[cfg(test)]
#[path = "branch_notes_tests.rs"]
mod tests;
