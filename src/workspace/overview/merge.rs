//! Merge on the card of a task that is done (`build11_board_merge`, the owner's way A of `design10_board_card_acts`): once the pull
//! request of the task has all its checks passed and merges cleanly, the one button of its card is `Merge`; before that the foot is
//! `Open` and a line under the title says what is waited for; after the merge the card says `Merged into main as #12` and is
//! Archive's again. Only the pull request's merge is here: nothing merges into the folder of the person, and the sheet that comes
//! before the merge is `tasks/sheet/merge.rs`.
//!
//! What decides it is plain functions over what GitHub said (`gitops::Pr::holds` has the one list of what holds a merge back, and
//! `pr_merge` asks it again before it calls `gh`), with tests; what the Board keeps of the merge once it was made is at the end.

use super::board::{self, PrView};
use super::*;
use crate::gitops::{self, Hold};

/// How the pull request of a task stands for its card's Merge button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Merge {
    /// Nothing the card can say for a merge: no pull request, or none that was read, one that is closed, or one whose failing checks or
    /// whose review asking for changes have buttons of their own (Fix CI, Fix review).
    #[default]
    Unknown,
    /// Open, every check passed or it has none, no draft, no review in the way, and GitHub says it merges cleanly.
    Ready,
    /// Not yet: checks run, a review is awaited, it is a draft, or GitHub has not worked out whether it merges cleanly.
    Waiting,
    /// It conflicts with its base: it cannot be merged until it is mended and pushed.
    Blocked,
    /// It is merged.
    Merged,
}

/// How `pr` stands for Merge. The one list of what holds a merge back is `Pr::holds`: this only sorts it by what a card does about it.
pub(super) fn merge_of(pr: &gitops::Pr) -> Merge {
    let holds = pr.holds();
    if holds.is_empty() {
        return Merge::Ready;
    }
    if holds.contains(&Hold::Merged) {
        return Merge::Merged;
    }
    let has_own_button = |hold: &Hold| matches!(hold, Hold::Failing { .. } | Hold::ChangesRequested | Hold::Closed);
    if holds.iter().any(has_own_button) {
        Merge::Unknown
    } else if holds.contains(&Hold::Conflicts) {
        Merge::Blocked
    } else {
        Merge::Waiting
    }
}

/// What the card of a task that is done says of a pull request that waits to be merged, or is merged: one line, in the card's own
/// words. None for the pull requests that need no line (ready to merge, which has the button, and the ones that have their own words
/// and buttons: `PrView::trouble`).
pub(super) fn line_of(pr: &gitops::Pr) -> Option<String> {
    let base = if pr.base.is_empty() { "main" } else { pr.base.as_str() };
    match merge_of(pr) {
        Merge::Merged => Some(tr_f!("Merged into {base} as #{}", pr.number, base = base)),
        // The one sentence of a conflict is `ship::conflict_said`: the popover of the chip in the Changes panel says it in the same words.
        Merge::Blocked => Some(ship::conflict_said(pr)),
        Merge::Waiting => pr.holds().first().map(|hold| match hold {
            Hold::Pending { total: 1, .. } => tr!("Waiting for its check: it is still running").to_string(),
            Hold::Pending { running, total } => tr_f!("Waiting for checks: {running} of {total} still running", running = running, total = total),
            Hold::Unclear => tr!("Waiting for checks: GitHub did not say how one stands").to_string(),
            Hold::ReviewRequired => tr!("Waiting for a review: it cannot be merged without one").to_string(),
            Hold::Draft => tr!("A draft: it cannot be merged yet").to_string(),
            _ => tr!("Waiting for GitHub to say whether it merges cleanly").to_string(),
        }),
        Merge::Ready | Merge::Unknown => None,
    }
}

/// What a card says under its facts of its pull request: what the pull request itself says is the matter (`PrView::trouble`: checks
/// that fail, changes that were asked for), and on the card of a task that is done what Merge waits for, or that it was merged. The same
/// on a task in Review whose folder has nothing left to commit (`clean`): its pull request is what puts it there (`placing.rs`), and the
/// words that were under it while it lay in Done are the ones it needs. A card in Review for files that are left says what it did.
pub(super) fn trouble_of(column: Column, task: bool, clean: bool, pr: Option<&PrView>) -> Option<&str> {
    let pr = pr?;
    let own = pr.trouble.as_deref();
    let says_merge = task && (column == Column::IdleDone || (column == Column::ReviewReady && clean));
    if says_merge { own.or(pr.merge_line.as_deref()) } else { own }
}

/// What was read of a pull request, unless the Board knows more: a poll that was out while the merge was made comes back saying that the
/// pull request is open, and the card would offer Merge again for a pull request that is merged. A merged pull request stays merged: nothing
/// opens it again.
pub(super) fn newest(known: Option<&PrView>, read: PrView) -> PrView {
    match known {
        Some(known) if known.merge == Merge::Merged && known.pill.number == read.pill.number && read.merge != Merge::Merged => known.clone(),
        _ => read,
    }
}

impl Workspace {
    /// The sheet merged the pull request of the task in the folder `root` on the branch `branch`, and asked GitHub again how it stands
    /// (`after`): the Board keeps that for the card, which follows the answer of GitHub, and not a timer or a guess. When the second read
    /// failed, the card is asked again at the next frame.
    pub(in crate::workspace) fn board_merged(&mut self, root: &Path, branch: &str, after: Option<gitops::Pr>, cx: &mut Context<Self>) {
        let now = Instant::now();
        let machine = self.machine.clone();
        board::reads(machine.as_deref(), |cache| match after {
            Some(pr) => board::store_asked(cache, root.to_path_buf(), branch.to_string(), Ok(Some(pr)), now),
            None => board::ask_again(cache, root),
        });
        cx.notify();
    }

    /// The number of the pull request of the branch of the folder `root` when the Board has read that it is merged: what Archive's question
    /// goes by, since a squash merge never makes the branch an ancestor of its base and git alone cannot say that its work is in.
    pub(in crate::workspace) fn board_merged_pull(&self, root: &Path, branch: Option<&str>) -> Option<u64> {
        board::reads(self.machine.as_deref(), |cache| board::merged_in(cache, root, branch))
    }
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;
