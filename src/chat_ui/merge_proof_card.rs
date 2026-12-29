//! Presentation data for the newest task report. The row supplies localized words and Theme colours.
#![cfg(feature = "gui")]

use crate::assistant_tasks::merge_proof::{BaseState, Checklist};
use crate::assistant_tasks::ship::{Action, PrOfferState, ShipRefusal};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Badge {
    Open,
    Head,
    Checks,
    Base(BaseState),
    Diff,
    Tests,
    Failures,
}

pub struct MergeProofCard {
    pub title: String,
    pub offer: Option<PrOfferState>,
    pub refusal: Option<ShipRefusal>,
    pub badges: Vec<(Badge, bool)>,
}

impl MergeProofCard {
    pub fn present(title: &str, offer: Option<&PrOfferState>, refusal: Option<ShipRefusal>, proof: Option<Checklist>) -> Self {
        let title = crate::graphemes::head(title.lines().next().unwrap_or_default(), 80).to_owned();
        let badges = proof.map(|c| vec![
            (Badge::Open, c.open),
            (Badge::Head, c.same_head),
            (Badge::Checks, c.checks),
            (Badge::Base(c.base), c.base == BaseState::Current),
            (Badge::Diff, c.readable),
            (Badge::Tests, c.tests_intact),
            (Badge::Failures, c.no_ignored_failures),
        ]).unwrap_or_default();
        Self { title, offer: offer.cloned(), refusal, badges }
    }

    pub fn first_gap(&self) -> Option<Badge> {
        self.badges.iter().find_map(|&(badge, passed)| (!passed).then_some(badge))
    }

    pub fn passed(&self) -> (usize, usize) {
        (self.badges.iter().filter(|(_, ok)| *ok).count(), self.badges.len())
    }

    /// The caller translates the three prompts and formats the PR number in its own locale.
    pub fn prompt(&self, open: &str, update: &str, merge: impl FnOnce(u64) -> String) -> Option<String> {
        if self.refusal.is_some() { return None; }
        Some(match self.offer.as_ref()?.action {
            Action::OpenPr => open.to_owned(),
            Action::UpdateBranch(_) => update.to_owned(),
            Action::MergePr(number) => merge(number),
        })
    }
}

/// A Thread can show its own completed operation or a report delivered
/// to this exact binding. A report from an earlier round cannot authorize it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Origin {
    Inspector { key: String, stamp: String },
    Worker { key: String, session: String },
    Report { report: String, owner: String, project: String, binding: String },
}

pub(super) struct Receipt {
    pub key: String,
    pub stamp: String,
    pub title: String,
    pub totals: Option<crate::assistant_tasks::evidence::Totals>,
}

impl Origin {
    /// Resolve on a background thread. Only the inspector supplies a review
    /// callback. Automatic discovery never grants permission to apply edits.
    pub(super) fn receipt(&self) -> Option<Receipt> {
        use crate::assistant_tasks::{evidence::{self, saved}, id::OperationId, phase::Phase, record::{Access, Kind}, store::Tasks};
        use crate::assistant_find::access;
        let key = match self {
            Self::Inspector { key, .. } | Self::Worker { key, .. } => key.as_str(),
            Self::Report { report, .. } => report.rsplit_once("-r")?.0,
        };
        let tasks = Tasks::here();
        let book = tasks.read();
        let task = book.get(&OperationId::parse(key)?)?;
        let stamp = saved::identity(task)?;
        match self {
            Self::Inspector { stamp: expected, .. } if *expected != stamp => return None,
            Self::Worker { session, .. } if task.child.as_ref()?.native != *session => return None,
            Self::Report { report, owner, project, binding } if task.id.report_key(task.round) != *report
                || task.owner.as_str() != owner || task.project.as_str() != project
                || task.caller.binding.as_ref()?.as_str() != binding => return None,
            _ => {}
        }
        let people = crate::assistants::store::Store::here();
        let proof = saved::Proof::read(task)?;
        if task.phase != Phase::Ended || task.access != Access::Edit || task.replaced_by.is_some()
            || task.report.as_ref()?.kind != Kind::Result || !task.account.is_empty()
            || proof.reviewed(task) == Some(false) || proof.returned(task)
            || !access::history_gate(&people.read(), &book, &access::Disk, &task.owner, &task.project)(task)
        {
            return None;
        }
        let totals = match evidence::look(task, tasks.now(), &people, &saved::ProjectTree(task)) {
            evidence::Look::Seen(seen) if !seen.changes.partly => Some(seen.changes.totals),
            _ => None,
        };
        Some(Receipt { key: key.to_owned(), stamp, title: crate::assistant_grants::scrub::text(&task.title), totals })
    }
}

#[derive(Default)]
pub(crate) struct ShipState {
    pub offer: Option<PrOfferState>,
    pub checklist: Option<Checklist>,
    pub refusal: Option<ShipRefusal>,
    pub(crate) pending: bool,
    pub(crate) watching: bool,
}

/// An unavailable read can back off only after an open pull was observed.
pub(super) fn refresh_delay(watching: bool, failures: u8) -> Option<std::time::Duration> {
    (watching && failures < 4).then(|| std::time::Duration::from_secs(30 << failures))
}

#[cfg(test)]
mod refresh_tests {
    use super::*;
    #[test]
    fn checklist_counts_only_observed_passes_and_reports_the_first_gap() {
        let card = |proof| MergeProofCard::present("", None, None, proof);
        assert_eq!(card(None).passed(), (0, 0));
        assert_eq!(card(None).first_gap(), None);
        let mut proof = Checklist { open: true, same_head: false, checks: false, base: BaseState::Behind,
            readable: true, tests_intact: true, no_ignored_failures: true };
        assert_eq!(card(Some(proof)).passed(), (4, 7));
        assert_eq!(card(Some(proof)).first_gap(), Some(Badge::Head));
        proof.same_head = true;
        assert_eq!(card(Some(proof)).first_gap(), Some(Badge::Checks));
        proof.checks = true;
        assert_eq!(card(Some(proof)).first_gap(), Some(Badge::Base(BaseState::Behind)));
        proof.base = BaseState::Current;
        assert_eq!(card(Some(proof)).first_gap(), None);
        assert_eq!(card(Some(proof)).passed(), (7, 7));
    }

    #[test]
    fn idle_and_closed_pulls_stop_and_transient_errors_back_off() {
        assert_eq!(refresh_delay(false, 0), None);
        let delays = (0..=4).map(|n| refresh_delay(true, n).map(|d| d.as_secs())).collect::<Vec<_>>();
        assert_eq!(delays, [Some(30), Some(60), Some(120), Some(240), None]);
    }
}
