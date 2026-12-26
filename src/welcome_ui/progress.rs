/// One line of what Continue would change: its words, and whether it is what would fail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ChangeLine {
    pub text: String,
    pub bad: bool,
}

/// What an apply that stopped halfway left: the lines of what was done by the time it stopped, and of what is not done yet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Partial {
    pub(super) done: Vec<String>,
    pub(super) left: Vec<String>,
}

/// What an apply that stopped halfway left, from the lines of the plan before it and the lines of what the dry run still finds to do after it. A line that is no longer to be done was done; a
/// line of a failure is no thing to do, and is said where the failure is said.
pub(super) fn partial_of(before: &[ChangeLine], after: &[ChangeLine]) -> Partial {
    let left: Vec<String> = after.iter().filter(|line| !line.bad).map(|line| line.text.clone()).collect();
    let done = before.iter().filter(|line| !line.bad && !left.contains(&line.text)).map(|line| line.text.clone()).collect();
    Partial { done, left }
}

impl Partial {
    pub(super) fn record(&mut self, before: &[ChangeLine], after: &[ChangeLine]) {
        let next = partial_of(before, after);
        self.done.retain(|line| !next.left.contains(line));
        for line in next.done {
            if !self.done.contains(&line) {
                self.done.push(line);
            }
        }
        self.left = next.left;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> ChangeLine {
        ChangeLine { text: text.to_string(), bad: false }
    }

    fn trouble(text: &str) -> ChangeLine {
        ChangeLine { text: text.to_string(), bad: true }
    }

    #[test]
    fn a_line_that_is_still_to_be_done_after_the_write_is_left_and_one_that_is_not_was_done() {
        let before = [line("make the folder ~/.agent/skills"), line("link the skill"), line("put the status in place")];
        let after = [line("put the status in place")];
        let partial = partial_of(&before, &after);
        assert_eq!(partial.done, ["make the folder ~/.agent/skills", "link the skill"]);
        assert_eq!(partial.left, ["put the status in place"]);
    }

    #[test]
    fn a_failure_is_neither_done_nor_left_for_it_is_said_where_the_failure_is_said() {
        let before = [line("link the skill"), line("put the status in place")];
        let after = [line("put the status in place"), trouble("the file cannot be written")];
        let partial = partial_of(&before, &after);
        assert_eq!(partial.done, ["link the skill"]);
        assert_eq!(partial.left, ["put the status in place"]);
    }

    #[test]
    fn a_write_that_changed_nothing_leaves_every_line_and_does_none() {
        let before = [line("link the skill"), line("put the status in place")];
        let partial = partial_of(&before, &before);
        assert!(partial.done.is_empty());
        assert_eq!(partial.left, ["link the skill", "put the status in place"]);
    }

    #[test]
    fn a_write_that_finished_everything_leaves_nothing() {
        let before = [line("link the skill"), trouble("one more")];
        let partial = partial_of(&before, &[]);
        assert_eq!(partial.done, ["link the skill"]);
        assert!(partial.left.is_empty());
    }

    #[test]
    fn retries_keep_prior_progress_and_reopen_restored_work() {
        let mut progress = Partial::default();
        let initial = [line("a"), line("b"), line("c")];
        progress.record(&initial, &initial[1..]);
        progress.record(&initial[1..], &initial[2..]);
        assert_eq!(progress.done, ["a", "b"]);
        progress.record(&initial[2..], &initial);
        assert!(progress.done.is_empty());
        assert_eq!(progress.left.len(), initial.len());
    }
}
