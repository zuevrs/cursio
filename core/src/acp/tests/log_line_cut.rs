//! What an agent prints that is not its protocol (its error output, the lines of a program that does not speak ACP) is kept, a line at a time,
//! to say why it ended, and a line is kept to `MOST_LOG_LINE` letters of `engine.rs`: the cut is where a whole cluster ends, as every other cut
//! of a person's text is (a flag, a family of emoji, a letter with its accent are not torn at the bound).

use super::*;
use crate::testkit::hostile;

/// `MOST_LOG_LINE` of `engine.rs`, which is private there: a line that the agent printed is kept to so many letters.
const MOST_LOG_LINE: usize = 2000;

/// What a terminal that is wide enough for all of it shows of the lines that were kept: the readers that cut a kept line again (a window at 200
/// letters, a narrow terminal at its width less six) leave the bound itself unseen, and only a pane of 2,006 columns or more shows it.
#[test]
fn a_line_that_the_agent_printed_is_kept_to_the_bound_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(MOST_LOG_LINE, "tail", |what, line, kept| {
        let mut talk = Talk::new(Options { width: MOST_LOG_LINE + 100, ..options(true) });
        talk.ev(Ev::Start);
        talk.ev(Ev::Log(line.to_string()));
        talk.ev(Ev::Gone(Some(1)));
        let shown = talk.plain();
        let lengths: Vec<usize> = shown.lines().map(|row| row.chars().count()).collect();
        assert!(shown.lines().any(|row| row == format!("  {kept}")), "{what} at the bound: rows of {lengths:?} letters, none of them the {} kept", kept.chars().count());
    });
}

/// A line that is shorter than the bound is what the agent printed, and one that is longer is cut to it and no further.
#[test]
fn a_line_that_is_not_longer_than_the_bound_is_kept_whole_and_a_longer_one_is_cut_to_it() {
    for (printed, kept) in [(MOST_LOG_LINE - 1, MOST_LOG_LINE - 1), (MOST_LOG_LINE, MOST_LOG_LINE), (MOST_LOG_LINE + 1, MOST_LOG_LINE), (5 * MOST_LOG_LINE, MOST_LOG_LINE)] {
        let mut talk = Talk::new(Options { width: MOST_LOG_LINE + 100, ..options(true) });
        talk.ev(Ev::Start);
        talk.ev(Ev::Log("w".repeat(printed)));
        talk.ev(Ev::Gone(Some(1)));
        let shown = talk.plain();
        assert!(shown.lines().any(|row| row == format!("  {}", "w".repeat(kept))), "{printed} letters printed, {kept} kept");
    }
}
