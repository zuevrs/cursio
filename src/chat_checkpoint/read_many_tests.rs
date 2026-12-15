//! What `read_many` makes of the readings of several turns, with no git.
//!
//! The readings of the turns and the files that differ between two trees are told by a stand-in for git, so that the rules about a file that a newer turn changed, renamed or made again are tested at once,
//! and not by a repository with a checkpoint at the start and at the end of each turn (a start of git for each of the commands that make one). One test with a real repository is kept in `tests`
//! (`read_many_rolls_back_multiple_turns_without_false_positive_conflict_from_newer_turn`): it is the proof that the stand-in says what git says.

use super::*;
use crate::checkpoint::{ChangeKind, FileChange, Kind};
use std::cell::RefCell;
use std::collections::HashMap;

/// A checkpoint of the files as they stand in the tree `tree`: of a checkpoint, `read_many` looks at its tree.
fn at(tree: &str) -> Checkpoint {
    Checkpoint { scope: "chat-s".into(), n: 0, label: tree.into(), kind: Kind::Other, turn: None, commit: format!("c-{tree}"), tree: tree.into(), at: 0, head: None, left_out: vec![], notes: vec![] }
}

/// What `read` says of a turn that began in the tree `start` and ended in the tree `end`, with the files on disk as they are now.
fn reading(start: &str, end: &str, put_back: &[&str], delete: &[&str], conflicts: &[&str]) -> Reading {
    let owned = |list: &[&str]| -> Vec<String> { list.iter().map(|name| name.to_string()).collect() };
    Reading { start: at(start), end: at(end), put_back: owned(put_back), delete: owned(delete), conflicts: owned(conflicts), left: 0, who: Authorship::default() }
}

fn change(path: &str, from: Option<&str>, kind: ChangeKind) -> FileChange {
    FileChange { path: path.into(), from: from.map(String::from), kind, old: None, new: None, utf8: true }
}

fn modified(path: &str) -> FileChange {
    change(path, None, ChangeKind::Modified)
}

fn added(path: &str) -> FileChange {
    change(path, None, ChangeKind::Added)
}

fn renamed(from: &str, path: &str) -> FileChange {
    change(path, Some(from), ChangeKind::Renamed)
}

/// Git, as the stand-in tells it: the reading of each turn by its number, and the files that differ between two trees (a pair of trees that is not told has none; one that is told as `None` is one that git
/// could not tell). It remembers which pairs it was asked.
#[derive(Default)]
struct StandIn {
    readings: HashMap<u32, Reading>,
    differ: HashMap<(String, String), Option<Vec<FileChange>>>,
    asked: RefCell<Vec<(String, String)>>,
}

impl StandIn {
    fn turn(mut self, n: u32, reading: Reading) -> StandIn {
        self.readings.insert(n, reading);
        self
    }

    fn between(mut self, from: &str, to: &str, files: Vec<FileChange>) -> StandIn {
        self.differ.insert((from.to_string(), to.to_string()), Some(files));
        self
    }

    fn cannot_tell(mut self, from: &str, to: &str) -> StandIn {
        self.differ.insert((from.to_string(), to.to_string()), None);
        self
    }

    /// What `read_many` found of the turns with these numbers, oldest first, all of one project, the turns that it could not read included.
    fn told(&self, numbers: &[u32]) -> Readings {
        let turns: Vec<Turn> = numbers.iter().map(|&n| Turn { root: PathBuf::from("/p"), scope: "chat-s".into(), n }).collect();
        read_many_with(
            &turns,
            |turn| self.readings.get(&turn.n).cloned().ok_or_else(|| GONE.to_string()),
            |_root, from, to| {
                self.asked.borrow_mut().push((from.to_string(), to.to_string()));
                match self.differ.get(&(from.to_string(), to.to_string())) {
                    None => Ok(vec![]),
                    Some(Some(files)) => Ok(files.clone()),
                    Some(None) => Err("git could not tell".to_string()),
                }
            },
        )
    }

    /// The turns that `read_many` could read, newest first.
    fn read_many(&self, numbers: &[u32]) -> Vec<(Turn, Reading)> {
        self.told(numbers).read
    }
}

type Plan<'a> = (Vec<&'a str>, Vec<&'a str>, Vec<&'a str>);

fn names(list: &[String]) -> Vec<&str> {
    list.iter().map(String::as_str).collect()
}

/// What the reading of turn `n` in `found` puts back, takes away and keeps as a conflict, each in its order.
fn plan(found: &[(Turn, Reading)], n: u32) -> Plan<'_> {
    let (_, reading) = found.iter().find(|(turn, _)| turn.n == n).unwrap_or_else(|| panic!("turn {n} is in the answer"));
    (names(&reading.put_back), names(&reading.delete), names(&reading.conflicts))
}

#[test]
fn the_newest_turn_comes_first_and_a_turn_that_has_no_checkpoints_is_left_out() {
    let git = StandIn::default().turn(1, reading("0", "1", &["a.rs"], &[], &[])).turn(3, reading("2", "3", &["c.rs"], &[], &[]));
    let found = git.read_many(&[1, 2, 3]);
    assert_eq!(found.iter().map(|(turn, _)| turn.n).collect::<Vec<_>>(), [3, 1], "turn 2 has none, and the newest is first");
    assert_eq!(plan(&found, 1), (vec!["a.rs"], vec![], vec![]), "a turn that no newer turn touched is as it was read");
}

#[test]
fn a_turn_that_cannot_be_read_is_told_with_what_was_said_of_it_and_is_not_among_those_that_were_read() {
    let git = StandIn::default().turn(1, reading("0", "1", &["a.rs"], &[], &[])).turn(3, reading("2", "3", &["c.rs"], &[], &[]));
    let told = git.told(&[1, 2, 3]);
    assert_eq!(told.read.iter().map(|(turn, _)| turn.n).collect::<Vec<_>>(), [3, 1]);
    assert_eq!(told.left.iter().map(|(turn, why)| (turn.n, why.as_str())).collect::<Vec<_>>(), [(2, GONE)], "turn 2 is not dropped without a word: it is left, and the reason is its own");
}

#[test]
fn where_no_turn_can_be_read_every_turn_is_left_newest_first_and_none_is_read() {
    let told = StandIn::default().told(&[1, 2, 3]);
    assert!(told.read.is_empty());
    assert_eq!(told.left.iter().map(|(turn, _)| turn.n).collect::<Vec<_>>(), [3, 2, 1]);
}

#[test]
fn where_every_turn_is_read_none_is_left() {
    let git = StandIn::default().turn(1, reading("0", "1", &["a.rs"], &[], &[])).turn(2, reading("1", "2", &["b.rs"], &[], &[]));
    let told = git.told(&[1, 2]);
    assert_eq!((told.read.len(), told.left.len()), (2, 0), "{:?}", told.left);
}

#[test]
fn the_words_for_the_turns_that_were_left_count_them() {
    assert_eq!(left_words(1), "The files of 1 turn stay as they are: its checkpoint cannot be read");
    assert_eq!(left_words(2), "The files of 2 turns stay as they are: their checkpoints cannot be read");
    assert_eq!(left_words(1200), "The files of 1,200 turns stay as they are: their checkpoints cannot be read", "a count is in thousands, as the others are");
}

#[test]
fn the_newest_turn_is_not_asked_of_git_again() {
    let git = StandIn::default().turn(1, reading("0", "1", &["a.rs"], &[], &[]));
    let found = git.read_many(&[1]);
    assert_eq!(plan(&found, 1), (vec!["a.rs"], vec![], vec![]));
    assert!(git.asked.borrow().is_empty(), "nothing is newer than it, so there is nothing to tell: {:?}", git.asked.borrow());
}

#[test]
fn a_file_that_the_newer_turn_puts_back_is_not_a_conflict_of_the_older_turn() {
    // Turn 1 made app.rs v1 of v0, turn 2 made it v2. On disk it is v2: the turn 1 alone sees a change after it ended, but turn 2 puts v1 back first.
    let git = StandIn::default().turn(1, reading("v0", "v1", &[], &[], &["app.rs"])).turn(2, reading("v1", "v2", &["app.rs"], &[], &[])).between("v0", "v1", vec![modified("app.rs")]);
    let found = git.read_many(&[1, 2]);
    assert_eq!(plan(&found, 2), (vec!["app.rs"], vec![], vec![]));
    assert_eq!(plan(&found, 1), (vec!["app.rs"], vec![], vec![]), "turn 1 has no conflict on what turn 2 puts back");
}

#[test]
fn a_file_that_a_turn_made_by_a_rename_and_the_next_turn_changed_is_taken_away_and_the_old_name_is_put_back() {
    // Turn 1: a.rs becomes b.rs and stay.rs changes. Turn 2 changes b.rs and stay.rs. No hand has touched anything since.
    let git = StandIn::default()
        .turn(1, reading("s0", "s1", &["a.rs"], &[], &["b.rs", "stay.rs"]))
        .turn(2, reading("s1", "s2", &["b.rs", "stay.rs"], &[], &[]))
        .between("s0", "s1", vec![renamed("a.rs", "b.rs"), modified("stay.rs")]);
    let found = git.read_many(&[1, 2]);
    assert_eq!(plan(&found, 2), (vec!["b.rs", "stay.rs"], vec![], vec![]));
    assert_eq!(plan(&found, 1), (vec!["a.rs", "stay.rs"], vec!["b.rs"], vec![]), "b.rs is what the rename made, so it goes; a.rs is what it took, so it comes back; nothing is a conflict");
}

#[test]
fn a_file_that_the_person_changed_after_the_newer_turn_stays_a_conflict_of_both_turns() {
    // The same two turns, and the person changed stay.rs after turn 2: turn 2 keeps it, so turn 1 cannot put its own version back over it.
    let git = StandIn::default()
        .turn(1, reading("s0", "s1", &["a.rs"], &[], &["b.rs", "stay.rs"]))
        .turn(2, reading("s1", "s2", &["b.rs"], &[], &["stay.rs"]))
        .between("s0", "s1", vec![renamed("a.rs", "b.rs"), modified("stay.rs")]);
    let found = git.read_many(&[1, 2]);
    assert_eq!(plan(&found, 2), (vec!["b.rs"], vec![], vec!["stay.rs"]));
    assert_eq!(plan(&found, 1), (vec!["a.rs"], vec!["b.rs"], vec!["stay.rs"]), "stay.rs is kept by both; the rename is undone, as nobody changed b.rs but turn 2");
}

#[test]
fn a_file_that_the_person_changed_between_a_turn_and_the_next_stays_a_conflict_of_the_first_when_the_next_renames_it() {
    // Turn 3 made x.rs, the person changed it, turn 4 renamed it to y.rs: when turn 3 is taken back, x.rs is not what turn 3 made.
    let git = StandIn::default()
        .turn(3, reading("t0", "t1", &[], &[], &["x.rs"]))
        .turn(4, reading("t1h", "t2", &["x.rs"], &["y.rs"], &[]))
        .between("t0", "t1", vec![added("x.rs")])
        .between("t1", "t1h", vec![modified("x.rs")])
        .between("t1h", "t2", vec![renamed("x.rs", "y.rs")]);
    let found = git.read_many(&[3, 4]);
    assert_eq!(plan(&found, 4), (vec!["x.rs"], vec!["y.rs"], vec![]), "turn 4 has no conflict after it");
    assert_eq!(plan(&found, 3), (vec![], vec![], vec!["x.rs"]), "turn 3 keeps x.rs as a conflict, since the person changed it before turn 4 renamed it");
    assert_eq!(git.asked.borrow().as_slice(), [("t0".to_string(), "t1".to_string()), ("t1".to_string(), "t1h".to_string())], "git is asked about turn 3, and about what came between");
}

#[test]
fn a_file_that_a_rename_took_away_and_the_next_turn_made_again_is_put_back_by_the_rename() {
    // Turn 5: p.rs becomes q.rs. Turn 6 makes a p.rs again, so on disk p.rs is turn 6's, and turn 5 ended without one.
    let git = StandIn::default()
        .turn(5, reading("p0", "p1", &[], &["q.rs"], &["p.rs"]))
        .turn(6, reading("p1", "p2", &[], &["p.rs"], &[]))
        .between("p0", "p1", vec![renamed("p.rs", "q.rs")]);
    let found = git.read_many(&[5, 6]);
    assert_eq!(plan(&found, 6), (vec![], vec!["p.rs"], vec![]));
    assert_eq!(plan(&found, 5), (vec!["p.rs"], vec!["q.rs"], vec![]), "p.rs is the name that the rename took away: turn 6 takes its own p.rs away first, and turn 5 puts its own back");
}

#[test]
fn when_git_cannot_tell_the_files_of_a_turn_the_reading_stays_as_it_was() {
    let git = StandIn::default().turn(1, reading("0", "1", &[], &[], &["a.rs"])).turn(2, reading("1", "2", &["a.rs"], &[], &[])).cannot_tell("0", "1");
    let found = git.read_many(&[1, 2]);
    assert_eq!(plan(&found, 1), (vec![], vec![], vec!["a.rs"]), "nothing is moved out of a conflict that cannot be shown to be none");
}

#[test]
fn when_git_cannot_tell_what_came_between_two_turns_the_file_is_kept_as_a_conflict() {
    // Turn 2 puts a.rs back, and turn 1 would too: if what came between them cannot be told, somebody may have changed it, and it is not put back.
    let git = StandIn::default()
        .turn(1, reading("0", "1", &["a.rs"], &[], &[]))
        .turn(2, reading("1", "2", &["a.rs"], &[], &[]))
        .between("0", "1", vec![modified("a.rs")])
        .cannot_tell("1", "1");
    let found = git.read_many(&[1, 2]);
    assert_eq!(plan(&found, 1), (vec![], vec![], vec!["a.rs"]), "kept, not put back");
}
