//! What `read_many` asks of git while it reads turns that changed the same files: what differs between two checkpoints is asked once, and not again for each file
//! the two turns have in common. The window reads the turns on the thread that draws it, and one ask of git is a program that is started.

use super::*;
use crate::checkpoint::{ChangeKind, FileChange, Kind};
use std::cell::RefCell;

fn checkpoint(n: u32, kind: Kind, tree: &str) -> Checkpoint {
    Checkpoint { scope: "chat-s1".into(), n, label: format!("{n}"), kind, turn: Some(n), commit: format!("c{n}"), tree: tree.into(), at: 0, head: None, left_out: vec![], notes: vec![] }
}

fn changed(path: &str) -> FileChange {
    FileChange { path: path.into(), from: None, kind: ChangeKind::Modified, old: None, new: None, utf8: true }
}

fn turn(n: u32) -> Turn {
    Turn { root: PathBuf::from("/p"), scope: "chat-s1".into(), n }
}

/// How turn `n` reads when all of `files` go back by it: its start is the tree `s<n>` and its end `e<n>`.
fn reading(turn: &Turn, files: &[String]) -> Result<Reading, String> {
    let n = turn.n;
    Ok(Reading { start: checkpoint(n * 2 - 1, Kind::Start, &format!("s{n}")), end: checkpoint(n * 2, Kind::End, &format!("e{n}")), put_back: files.to_vec(), delete: vec![], conflicts: vec![], left: 0, who: Authorship::default() })
}

/// Two turns that changed the same forty files, the first ending where the second began unless `between` says what differs there (None: git cannot say):
/// what they read as, and how often git was asked what differs between the end of the first and the start of the second.
fn two_turns(between: Option<Vec<&str>>) -> (Vec<(Turn, Reading)>, usize) {
    let files: Vec<String> = (0..40).map(|n| format!("src/file_{n}.rs")).collect();
    let asked = RefCell::new(0usize);
    let diff = |_: &Path, a: &str, b: &str| -> Result<Vec<FileChange>, String> {
        match (a, b) {
            ("s1", "e1") | ("s2", "e2") => Ok(files.iter().map(|path| changed(path)).collect()),
            ("e1", "s2") => {
                *asked.borrow_mut() += 1;
                between.as_ref().map(|paths| paths.iter().map(|path| changed(path)).collect()).ok_or_else(|| "git cannot say".to_string())
            }
            other => panic!("nothing else is asked: {other:?}"),
        }
    };
    let got = read_many_with(&[turn(1), turn(2)], |one| reading(one, &files), diff).read;
    let asks = *asked.borrow();
    (got, asks)
}

#[test]
fn what_differs_between_two_turns_is_asked_once_and_not_for_each_file_they_share() {
    let (got, asks) = two_turns(Some(vec![]));
    assert_eq!(got.iter().map(|(turn, _)| turn.n).collect::<Vec<_>>(), [2, 1], "the newest is read first");
    let first = &got[1].1;
    assert_eq!(first.put_back.len(), 40, "nothing changed between the turns: every file goes back");
    assert!(first.conflicts.is_empty(), "{:?}", first.conflicts);
    assert_eq!(asks, 1, "git is asked what differs between the end of one turn and the start of the next once, not once for each of 40 files");
}

#[test]
fn a_file_that_differs_between_two_turns_stays_a_conflict_and_the_others_go_back() {
    let (got, asks) = two_turns(Some(vec!["src/file_3.rs"]));
    let first = &got[1].1;
    assert_eq!(first.conflicts, ["src/file_3.rs"]);
    assert_eq!(first.put_back.len(), 39);
    assert!(!first.put_back.iter().any(|path| path == "src/file_3.rs"));
    assert_eq!(asks, 1);
}

#[test]
fn where_git_cannot_say_what_differs_every_shared_file_is_a_conflict() {
    let (got, asks) = two_turns(None);
    let first = &got[1].1;
    assert_eq!(first.conflicts.len(), 40);
    assert!(first.put_back.is_empty(), "{:?}", first.put_back);
    assert_eq!(asks, 1);
}
