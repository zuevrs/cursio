//! The "Worktrees" rows at the end of the Projects page (b872, the owner's way A of `research_choices`): a switch that lets Cursio clean away the
//! Worktree of a Task some days after its pull request was merged, OFF unless it is turned on, and the number of days. What it does and what it
//! leaves alone is `worktree::clean`; the window that does it is `workspace/auto_clean.rs`. The switch writes `worktree_clean_days` (`0` is
//! off, a week is what turning it on asks for), and the number is a stepper over plain numbers, as the other numbers of the settings are.
//! Before them stands the row that says how a new Task starts (`fix377_worktree_is_a_choice`, `task_worktree`): with a Worktree that its chip can turn
//! off (Ask, what a Task always did), with a Worktree and no chip (Always), or in the folder itself (Never).

use super::*;
use crate::config::{TaskWorktree, CLEAN_DAYS_ON, MOST_CLEAN_DAYS};

/// The title of the row of how a new Task starts, and the words that find it.
pub(super) const TASK_TITLE: &str = tr_const!("Worktree for each new Task");
pub(super) const TASK_WORDS: &str = "worktree worktrees task tasks new task start folder project isolated chip ask always never branch";

/// What stands under that row's title for each way: what a new Task does and what its chip can still do. The row and the search's table say it with
/// this one function.
pub(super) fn task_about(how: TaskWorktree) -> &'static str {
    match how {
        TaskWorktree::Ask => tr!("A new Task starts with a Worktree of the project, and its chip can turn that off for the Task"),
        TaskWorktree::Always => tr!("Every new Task works in a Worktree of the project and has no chip to turn that off"),
        TaskWorktree::Never => tr!("A new Task starts in the folder itself, and its chip can turn a Worktree on for the Task"),
    }
}

/// The title of the switch's row and the words that find it.
pub(super) const CLEAN_TITLE: &str = tr_const!("Clean up merged Tasks");
pub(super) const CLEAN_WORDS: &str =
    "worktree worktrees task tasks clean cleanup clean up merged merge pull request days remove delete archive disk space folders branch";

/// The title of the number's row, and the words that find it.
pub(super) const DAYS_TITLE: &str = tr_const!("Days after the merge");
pub(super) const DAYS_WORDS: &str = "days wait after merge merged worktree clean cleanup number how long week";

/// What the number of days steps through: plain numbers a person reaches in a few presses, a week among them.
pub(super) const DAY_STEPS: [u32; 13] = [1, 2, 3, 5, 7, 10, 14, 21, 30, 60, 90, 180, MOST_CLEAN_DAYS];

/// What stands under the switch's title: what it does when it is on and what happens when it is not. The row and the search's table say it
/// with this one function.
pub(super) fn clean_about(days: u32) -> String {
    if days == 0 {
        tr!("Off: the Worktree of a Task stays until you archive the Task").to_string()
    } else {
        tr_f!(
            "On: {} after its pull request is merged, the Worktree is cleaned away if Archive Task would take it without asking. The branch stays",
            crate::worktree::clean::days_said(days)
        )
    }
}

/// What stands under the number's title: what stays where it is, so that a person is not left to wonder about the Worktree that is still there.
pub(super) const DAYS_ABOUT: &str = tr_const!("A Worktree with uncommitted files, commits after the merge or a tab open in it stays, and the window says so once");

/// The numbers one press down and one press up from `days`: the steps that are below and above it, so that a number that the file says by hand
/// (8) still has a step on each side. None at the ends.
pub(super) fn neighbours(days: u32) -> (Option<u32>, Option<u32>) {
    (
        DAY_STEPS.iter().rev().find(|step| **step < days).copied(),
        DAY_STEPS.iter().find(|step| **step > days).copied(),
    )
}

impl SettingsView {
    /// The row of how a new Task starts, then the switch's row and, with the switch on, the number's row. They have no head of their own (build170 p5: a
    /// head over one row): they stand in the card of the row of the editor above them, and the page's rows are two or three cards of two to eight.
    /// The row of the folder that the Worktrees are made in stands after the first (`worktree_folder_row`).
    /// The switch of the agent's line in the message of a merge stands last (`merge_line_row`).
    pub(super) fn clean_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let (how, days) = (self.config.task_worktree, self.config.worktree_clean_days);
        let ways = [(tr!("Ask"), TaskWorktree::Ask), (tr!("Always"), TaskWorktree::Always), (tr!("Never"), TaskWorktree::Never)];
        let start = self.segments("task-worktree", &ways, how, Pick::TaskWorktree, cx);
        let on = self.switch(
            "clean-merged",
            days > 0,
            |on| Pick::CleanMergedAfter(if on { CLEAN_DAYS_ON } else { 0 }),
            cx,
        );
        let mut items = vec![
            self.row(tr!(TASK_TITLE), task_about(how), TASK_WORDS, start),
            self.worktree_folder_row(cx),
            self.row_told(tr!(CLEAN_TITLE), Some((SharedString::from(clean_about(days)), self.theme.text_dim)), CLEAN_WORDS, on),
        ];
        if days > 0 {
            let (down, up) = neighbours(days);
            let stepper = self.stepper("clean-days", days.to_string(), Some(Pick::CleanMergedAfter(days)), down.map(Pick::CleanMergedAfter), up.map(Pick::CleanMergedAfter), cx);
            items.push(self.row(tr!(DAYS_TITLE), tr!(DAYS_ABOUT), DAYS_WORDS, stepper));
        }
        // What a merge leaves in its message: after the clean-up of what was merged, the other thing that happens after a merge.
        items.push(self.merge_line_row(cx));
        items
    }

    /// The rows of this part that the search reads, in the order of `clean_items`.
    pub(super) fn clean_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let days = self.config.worktree_clean_days;
        let mut rows = vec![
            (tr!(TASK_TITLE), task_about(self.config.task_worktree).to_string(), TASK_WORDS, None),
            (tr!(worktree_folder_row::FOLDER_TITLE), self.worktree_folder_about(), worktree_folder_row::FOLDER_WORDS, None),
            (tr!(CLEAN_TITLE), clean_about(days), CLEAN_WORDS, None),
        ];
        if days > 0 {
            rows.push((tr!(DAYS_TITLE), tr!(DAYS_ABOUT).to_string(), DAYS_WORDS, None));
        }
        rows.push(self.merge_line_searchable());
        rows
    }

    /// The line a script reads for this part.
    pub(super) fn clean_describe(&self) -> String {
        let start = format!("  worktrees: new Tasks {}\n", self.config.task_worktree.word());
        match self.config.worktree_clean_days {
            0 => format!("{start}  worktrees: clean merged Tasks off\n"),
            days => format!("{start}  worktrees: clean merged Tasks after {days} days\n"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_are_plain_numbers_with_a_week_among_them_and_a_number_by_hand_has_a_step_each_side() {
        assert!(DAY_STEPS.windows(2).all(|pair| pair[0] < pair[1]), "in order, none twice");
        assert!(DAY_STEPS.contains(&CLEAN_DAYS_ON) && DAY_STEPS[0] == 1 && *DAY_STEPS.last().unwrap() == MOST_CLEAN_DAYS);
        assert_eq!(neighbours(7), (Some(5), Some(10)));
        assert_eq!(neighbours(1), (None, Some(2)), "one day is the least");
        assert_eq!(neighbours(MOST_CLEAN_DAYS), (Some(180), None), "a year is the most");
        assert_eq!(neighbours(8), (Some(7), Some(10)), "a number that the file says by hand");
    }

    #[test]
    fn the_row_says_what_happens_with_the_switch_off_and_on_in_the_same_words_of_the_row_and_the_search() {
        assert_eq!(clean_about(0), "Off: the Worktree of a Task stays until you archive the Task");
        assert!(clean_about(1).starts_with("On: 1 day after"), "{}", clean_about(1));
        assert!(clean_about(7).starts_with("On: 7 days after") && clean_about(7).ends_with("The branch stays"), "{}", clean_about(7));
    }
}
