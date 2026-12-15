//! The line that says another agent worked in the folder during a turn (`GitRow::Company`): where it stands under its turn and how an undo of that turn finds it.

use super::*;
use crate::testkit::small::log_of;
use crate::testkit::small::user;

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 1 }
}

fn checkpoint(turn: u32) -> Event {
    Event::Checkpoint { turn, scope: "s".into(), root: "/w".into(), files: 2 }
}

fn others(names: &[&str]) -> GitRow {
    GitRow::Company(Company { others: names.iter().map(|name| name.to_string()).collect() })
}

/// Where the checkpoint rows of the log stand, oldest first.
fn checkpoints(log: &ChatLog) -> Vec<usize> {
    log.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Checkpoint { .. })).map(|(at, _)| at).collect()
}

#[test]
fn the_line_of_a_turn_stands_under_its_checkpoint_and_is_found_from_it_and_from_no_other_turn() {
    let mut log = log_of(vec![user("one"), Event::Started, done(), checkpoint(1)]);
    assert!(log.company_of(checkpoints(&log)[0]).is_none(), "nothing was said of the turn yet");

    // The first turn ended with another agent at work in its folder; the second, which comes after it, did not.
    assert!(log.put_under_turn(1, others(&["Codex"])));
    for event in [user("two"), Event::Started, done(), checkpoint(2)] {
        log.apply(event);
    }
    let at = checkpoints(&log);
    assert_eq!(at.len(), 2);
    assert_eq!(log.company_of(at[0]).map(|company| company.others.clone()), Some(vec!["Codex".to_string()]));
    assert!(log.company_of(at[1]).is_none(), "the line of the first turn is not the second turn's");
}

#[test]
fn another_line_of_git_under_the_same_turn_does_not_hide_the_line_of_company() {
    let mut log = log_of(vec![user("one"), Event::Started, done(), checkpoint(1), user("two")]);
    let first = checkpoints(&log)[0];
    let card = GitRow::Ci(CiLine { root: "/w".into(), number: 7, sha: "abc1234".into(), total: 3, failed: 1, at: 0, hidden: false });
    assert!(log.put_under_turn(1, card), "a line of the checks of a pull request stands under the turn first");
    assert!(log.company_of(first).is_none(), "and says nothing of another agent");
    assert!(log.put_under_turn(1, others(&["Codex", "Claude Code"])), "the line of company is put after it");
    assert_eq!(log.company_of(first).map(|company| company.others.len()), Some(2), "and is found past the row of git that stands before it");
}
