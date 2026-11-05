//! Where a card lies when the pull request of its branch is part of what is known of it (`build144_board_follows_pr`).
//!
//! The four columns stay, and so does the rule that put a card in one of them by how its agents look (`classify_tab`, which this calls and
//! keeps). What the pull request adds is a few facts that move a card out of a place that says the opposite: a pull request whose checks
//! fail under Done, or one that is merged under Review. The order, and why:
//!
//! 1. What asks today (a question, a failed run, an agent that ended unseen) is in Needs you: a person is asked first.
//! 2. An agent at work is in Running, also when its pull request is red: it may be mending it, and Stop is the one thing to do.
//! 3. An open pull request that is not a draft, whose checks fail or where a reviewer asked for changes, is in Needs you: it waits for a
//!    person and its agent does not.
//! 4. Any other open pull request that is not a draft is in Review, whether or not files are left in the folder: it is there to be looked
//!    over (its checks may still run, or have passed, or it has none).
//! 5. A pull request that is merged or closed is in Done, whatever the folder holds: nothing is left to review of it.
//! 6. Every other card lies where `classify_tab` puts it: a draft is not for review, and a branch with no pull request is placed by its
//!    agents and its files alone.
//!
//! The facts are `PrView`'s only. A card whose pull request has not been read (the Board has not asked yet, or it could not) is placed as
//! it was before, and so is the card of every tab when the Board is closed (`Workspace::board_pr_of`).

use super::board::PrView;
use super::*;

/// The column of a tab from how its panes look, whether one of them wants a look, how many uncommitted files its folder has, and the pull
/// request of its branch where the Board has read one.
pub(super) fn place(looks: &[rail::Look], attention: bool, dirty_files: usize, pr: Option<&PrView>) -> Column {
    // Steps 1 and 2 are the first two arms of `classify_tab`: what asks and what runs are placed by the agents, whatever the pull request is.
    let by_agents = classify_tab(looks, attention, dirty_files);
    if matches!(by_agents, Column::NeedsInput | Column::Working) {
        return by_agents;
    }
    match pr {
        Some(pr) if pr.open && !pr.draft && (pr.ci_failed || pr.sent_back) => Column::NeedsInput,
        Some(pr) if pr.open && !pr.draft => Column::ReviewReady,
        Some(pr) if !pr.open => Column::IdleDone,
        _ => by_agents,
    }
}

#[cfg(test)]
#[path = "placing_tests.rs"]
mod tests;
