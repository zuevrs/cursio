//! The two caps on the Worktrees of Tasks, in Settings, Projects, after the rows of the clean-up of merged Tasks (b3715): the most Worktrees that one Project keeps and the most
//! room that all of them take together. Both are OFF (`0`, which is what the file says until it says a number), because a delete that runs by itself is the person's word:
//! each is a stepper over plain numbers whose first step is Off, so a press down from the first number puts the cap away again. What a cap does and what it leaves alone is
//! `worktree::cap`, and the window that does it is `workspace/auto_clean.rs`; the keys are `worktree_max_count` and `worktree_max_gb`.

use super::*;

/// What the number of Worktrees for each Project steps through: Off, and plain numbers a person reaches in a few presses, 25 among them.
pub(super) const COUNT_STEPS: [u32; 7] = [0, 5, 10, 15, 25, 50, 100];

/// What the number of gigabytes for all the Worktrees steps through: Off, and plain numbers.
pub(super) const GB_STEPS: [u32; 8] = [0, 5, 10, 25, 50, 100, 250, 500];

/// The words that find the first row, and the words that find the second.
pub(super) const COUNT_WORDS: &str = "worktree worktrees task tasks most limit cap count number each project clean cleanup remove delete archive disk space automatic";
pub(super) const GB_WORDS: &str = "worktree worktrees task tasks most limit cap room size gb gigabytes disk space total together clean cleanup remove delete archive automatic";

/// The title of the first row, and of the second.
pub(super) fn count_title() -> &'static str {
    tr!("Most Worktrees for each Project")
}

pub(super) fn gb_title() -> &'static str {
    tr!("Most room for all Worktrees, in GB")
}

/// The numbers one press down and one press up from `now` among `steps`: the steps that are below and above it, so that a number that the file says by hand (8) still has a step
/// on each side. None at the ends.
pub(super) fn neighbours(steps: &[u32], now: u32) -> (Option<u32>, Option<u32>) {
    (steps.iter().rev().find(|step| **step < now).copied(), steps.iter().find(|step| **step > now).copied())
}

/// What the stepper shows: the number, and Off for none.
fn number_said(number: u32) -> String {
    if number == 0 { tr!("Off").to_string() } else { number.to_string() }
}

/// What stands under the title of the first row: what happens with the cap off, and what it does and leaves alone when it is on. The row and the search's table say it with this
/// one function.
pub(super) fn count_about(count: u32) -> String {
    if count == 0 {
        tr!("Off: no limit on the number of Worktrees a Project keeps").to_string()
    } else {
        tr_f!(
            "On: a Project with more than {count} Worktrees of Tasks loses the one used longest ago, if Archive Task would take it without asking. A Worktree with changes, a tab open in it, or used in the last day stays. The branch stays",
            count = count
        )
    }
}

/// What stands under the title of the second row.
pub(super) fn gb_about(gb: u32) -> String {
    if gb == 0 {
        tr!("Off: no limit on the room the Worktrees take together").to_string()
    } else {
        tr_f!("On: over {gb} GB together, the Worktree of a Task used longest ago goes first, with the same care as for the number of Worktrees. The branch stays", gb = gb)
    }
}

impl SettingsView {
    /// The two rows, each with its stepper. They stand in the card of the rows above them (the page's rows are two or three cards of two to eight).
    pub(super) fn cap_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let (count, gb) = (self.config.worktree_max_count, self.config.worktree_max_gb);
        let (count_down, count_up) = neighbours(&COUNT_STEPS, count);
        let (gb_down, gb_up) = neighbours(&GB_STEPS, gb);
        let by_count = self.stepper_walk("worktree-max-count", number_said(count), Some(Pick::WorktreeMaxCount(count)), count_down.map(Pick::WorktreeMaxCount), count_up.map(Pick::WorktreeMaxCount), number_drag::Walk::along(COUNT_STEPS.iter().map(|count| f64::from(*count)).collect(), f64::from(count), |count| Pick::WorktreeMaxCount(count as u32)), cx);
        let by_room = self.stepper_walk("worktree-max-gb", number_said(gb), Some(Pick::WorktreeMaxGb(gb)), gb_down.map(Pick::WorktreeMaxGb), gb_up.map(Pick::WorktreeMaxGb), number_drag::Walk::along(GB_STEPS.iter().map(|gb| f64::from(*gb)).collect(), f64::from(gb), |gb| Pick::WorktreeMaxGb(gb as u32)), cx);
        let told = |text: String| Some((SharedString::from(text), self.theme.text_dim));
        vec![
            self.row_told(count_title(), told(count_about(count)), COUNT_WORDS, by_count),
            self.row_told(gb_title(), told(gb_about(gb)), GB_WORDS, by_room),
        ]
    }

    /// The rows of this part that the search reads, in the order of `cap_items`.
    pub(super) fn cap_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        vec![
            (count_title(), count_about(self.config.worktree_max_count), COUNT_WORDS, None),
            (gb_title(), gb_about(self.config.worktree_max_gb), GB_WORDS, None),
        ]
    }

    /// The lines a script reads for this part: none while both caps are off, so that the page says what it said.
    pub(super) fn cap_describe(&self) -> String {
        let mut out = String::new();
        if self.config.worktree_max_count > 0 {
            out.push_str(&format!("  worktrees: at most {} for each project\n", self.config.worktree_max_count));
        }
        if self.config.worktree_max_gb > 0 {
            out.push_str(&format!("  worktrees: at most {} GB together\n", self.config.worktree_max_gb));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_start_at_off_go_up_in_order_and_have_the_numbers_to_start_from_among_them() {
        for steps in [&COUNT_STEPS[..], &GB_STEPS[..]] {
            assert_eq!(steps[0], 0, "Off is the first step");
            assert!(steps.windows(2).all(|pair| pair[0] < pair[1]), "in order, none twice");
        }
        assert!(COUNT_STEPS.contains(&25) && GB_STEPS.contains(&50), "25 Worktrees and 50 GB, the usual numbers for a cap, are steps");
        assert!(*COUNT_STEPS.last().unwrap() <= crate::config::MOST_WORKTREE_COUNT && *GB_STEPS.last().unwrap() <= crate::config::MOST_WORKTREE_GB);
    }

    #[test]
    fn a_number_has_a_step_on_each_side_of_it_and_none_beyond_the_ends() {
        assert_eq!(neighbours(&COUNT_STEPS, 0), (None, Some(5)), "from Off the first number is one press up and nothing is below");
        assert_eq!(neighbours(&COUNT_STEPS, 5), (Some(0), Some(10)), "one press down from the first number is Off");
        assert_eq!(neighbours(&COUNT_STEPS, 8), (Some(5), Some(10)), "a number that the file says by hand");
        assert_eq!(neighbours(&COUNT_STEPS, 100), (Some(50), None));
        assert_eq!(neighbours(&COUNT_STEPS, 400), (Some(100), None), "past the last step there is none above");
        assert_eq!(neighbours(&GB_STEPS, 50), (Some(25), Some(100)));
    }

    #[test]
    fn the_rows_say_the_number_of_a_cap_that_is_on_and_say_another_thing_when_it_is_off() {
        // What the words are is the table's; that a cap that is on says its own number, and that one that is off says what is true of it, is the logic.
        assert_ne!(count_about(0), count_about(25));
        assert_ne!(gb_about(0), gb_about(50));
        assert_ne!(count_about(0), gb_about(0), "two rows of one card do not say one sentence: each cap off says its own limit");
        assert!(count_about(25).contains("25") && !count_about(25).contains("{count}"), "{}", count_about(25));
        assert!(gb_about(50).contains("50") && !gb_about(50).contains("{gb}"), "{}", gb_about(50));
        assert_ne!(count_about(25), count_about(50), "each number says its own");
        assert!(!count_about(0).chars().any(|letter| letter.is_ascii_digit()) && !gb_about(0).chars().any(|letter| letter.is_ascii_digit()), "a cap that is off has no number to say");
        assert_eq!(number_said(25), "25");
        assert_ne!(number_said(0), number_said(5), "Off is not a number");
    }

    #[test]
    fn a_press_writes_its_own_key_with_the_number_and_off_writes_nothing_that_the_file_would_keep() {
        use crate::config::Config;
        use crate::config_edit::{Pick, apply};
        let start = "theme = \"dark\"\n";
        let written = apply(start, &Pick::WorktreeMaxCount(25).changes()).expect("the file is written");
        let config = Config::parse(&written).expect("the file is read");
        assert_eq!((config.worktree_max_count, config.worktree_max_gb), (25, 0), "{written}");
        let written = apply(&written, &Pick::WorktreeMaxGb(50).changes()).expect("the file is written");
        let config = Config::parse(&written).expect("the file is read");
        assert_eq!((config.worktree_max_count, config.worktree_max_gb), (25, 50), "{written}");
        // Off is the number `0`, which the file reads as no cap, and it is the only thing the press changes.
        let written = apply(&written, &Pick::WorktreeMaxCount(0).changes()).expect("the file is written");
        let config = Config::parse(&written).expect("the file is read");
        assert_eq!((config.worktree_max_count, config.worktree_max_gb), (0, 50), "{written}");
        assert!(written.contains("theme = \"dark\""), "the rest of the file stays: {written}");
        // A number past what a disk can hold is held to it.
        let written = apply("", &Pick::WorktreeMaxGb(u32::MAX).changes()).expect("the file is written");
        assert_eq!(Config::parse(&written).expect("the file is read").worktree_max_gb, crate::config::MOST_WORKTREE_GB, "{written}");
    }
}
