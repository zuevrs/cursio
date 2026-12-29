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

#[derive(Default)]
pub(crate) struct ShipState {
    pub offer: Option<PrOfferState>,
    pub checklist: Option<Checklist>,
    pub refusal: Option<ShipRefusal>,
    pub(crate) pending: bool,
}
