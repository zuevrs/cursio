//! The tree of the files is made, opened down to a path and read again on the thread that draws the window, and a folder on a mount that never answers must not hold that thread (`stuck_disk`). The stand-in for
//! such a folder is a question that is out for it and does not come back: the tree does not ask the folder a second time while that is so, and says what a tree says of a folder that is waited for. The folder
//! is a real one that the test could read at once, so a tree that read it all the same (as it did) is the one that fails.

use super::*;
use crate::testkit::scratch;
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn names(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| match row {
            Row::Item { entry, depth, open } => format!("{}{}{}", "  ".repeat(*depth), entry.name, if entry.dir { if *open { "/-" } else { "/" } } else { "" }),
            Row::More { count, depth } => format!("{}+{count}", "  ".repeat(*depth)),
            Row::Waiting { depth } => format!("{}...", "  ".repeat(*depth)),
            Row::Shut { depth, .. } => format!("{}(shut)", "  ".repeat(*depth)),
        })
        .collect()
}

/// Puts a question out for `dir` that does not come back until the sender is used or dropped, as one asked of a folder on a mount that is gone.
fn hold_out(dir: &Path) -> mpsc::Sender<()> {
    let (release, held) = mpsc::channel::<()>();
    assert_eq!(crate::stuck_disk::within(dir, crate::testkit::slack_for(Duration::from_millis(20)), move || held.recv().is_ok()), None, "the question stands out");
    release
}

/// Waits, for at most five seconds, until the folder has been let go by the question that was out for it.
fn until_it_has_come_back(dir: &Path) {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while crate::stuck_disk::within(dir, crate::testkit::slack_for(Duration::from_millis(200)), || ()).is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_tree_of_a_folder_that_does_not_answer_is_made_at_once_and_waits_for_it() {
    let dir = scratch::fresh("stuck-tree-new");
    std::fs::write(dir.join("a.txt"), "x").unwrap();
    let release = hold_out(&dir);
    let tree = Tree::new(dir.clone());
    assert!(tree.is_waiting(), "the folder is open and not read: its line says that it is waited for");
    assert_eq!(names(&tree.rows()), ["..."]);
    drop(release);
}

#[test]
fn the_folder_that_did_not_answer_is_listed_by_the_next_reading_when_it_has_come_back() {
    let dir = scratch::fresh("stuck-tree-back");
    std::fs::write(dir.join("a.txt"), "x").unwrap();
    let release = hold_out(&dir);
    let mut tree = Tree::new(dir.clone());
    assert!(!tree.refresh(), "while it is out nothing is read and nothing has changed");
    assert!(tree.is_waiting());
    release.send(()).unwrap();
    until_it_has_come_back(&dir);
    assert!(tree.refresh(), "the folder answered: its listing is news");
    assert_eq!(names(&tree.rows()), ["a.txt"]);
    assert!(!tree.is_waiting());
}

#[test]
fn a_path_below_a_folder_that_does_not_answer_opens_nothing_and_asks_nothing_of_the_folders_under_it() {
    let dir = scratch::fresh("stuck-tree-reveal");
    let below = dir.join("src").join("deep");
    std::fs::create_dir_all(&below).unwrap();
    let mut tree = Tree::new(dir.clone());
    let release = hold_out(&dir.join("src"));
    tree.reveal(&below);
    assert!(tree.is_open(&dir.join("src")), "the folder on the way is open, and waited for");
    assert!(!tree.is_open(&below), "the folder under it is not asked of while it does not answer");
    assert_eq!(names(&tree.rows()), ["src/-", "  ..."]);
    drop(release);
}

#[test]
fn a_folder_that_does_not_answer_is_not_dropped_from_the_open_ones_by_a_reading() {
    let dir = scratch::fresh("stuck-tree-open");
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    let mut tree = Tree::new(dir.clone());
    tree.reveal(&src);
    assert!(tree.is_open(&src));
    let release = hold_out(&src);
    tree.refresh();
    assert!(tree.is_open(&src), "a folder that did not answer is not known to be gone");
    drop(release);
}

/// The arguments that `open` is given for a path, as words.
fn open_words(path: &Path, how: Open) -> Vec<String> {
    open_arguments(path, how).iter().map(|part| part.to_string_lossy().into_owned()).collect()
}

#[test]
fn the_editors_of_a_folder_of_apps_are_asked_on_a_thread_of_their_own_and_none_is_offered_for_one_that_does_not_answer() {
    let dir = scratch::fresh("stuck-editors");
    std::fs::create_dir_all(dir.join("Zed.app")).unwrap();
    let zed = Editor { name: "Zed", app: "Zed" };
    assert_eq!(editors_asked(std::slice::from_ref(&dir)), Some(vec![zed]), "a folder that answers says which editors it has");
    let release = hold_out(&dir);
    assert_eq!(editors_asked(std::slice::from_ref(&dir)), None, "a folder that does not answer is not known to have none, and nothing waits for it");
    release.send(()).unwrap();
    until_it_has_come_back(&dir);
    assert_eq!(editors_asked(std::slice::from_ref(&dir)), Some(vec![zed]), "it is asked again, and answers");
}

#[test]
fn a_path_that_does_not_answer_is_taken_for_one_that_runs_and_is_never_handed_to_the_mac_to_open_as_it_chooses() {
    let dir = scratch::fresh("stuck-runs");
    let notes = dir.join("notes.txt");
    std::fs::write(&notes, "x").unwrap();
    let said = notes.to_string_lossy().into_owned();
    assert!(!runs_when_opened(&notes), "a note that is there is no program");
    assert_eq!(open_words(&notes, Open::Default), std::slice::from_ref(&said), "and is opened as the Mac opens it");
    let release = hold_out(&notes);
    assert!(runs_when_opened(&notes), "a path that does not answer is not known to be safe to open: it is taken for one that runs");
    assert_eq!(open_words(&notes, Open::Default), ["-t".to_string(), said.clone()], "so it is opened as text, which starts nothing");
    release.send(()).unwrap();
    until_it_has_come_back(&notes);
    assert!(!runs_when_opened(&notes), "it is judged by what it is once it has answered");
}

#[test]
fn a_folder_that_does_not_answer_is_shown_in_finder_and_not_opened() {
    let dir = scratch::fresh("stuck-show");
    let folder = dir.join("sub");
    std::fs::create_dir_all(&folder).unwrap();
    let said = folder.to_string_lossy().into_owned();
    assert_eq!(open_words(&folder, Open::Show), std::slice::from_ref(&said), "a folder that is there is opened");
    let release = hold_out(&folder);
    assert_eq!(open_words(&folder, Open::Show), ["-R".to_string(), said], "one that does not answer is shown, selected, and nothing waits for it");
    release.send(()).unwrap();
    until_it_has_come_back(&folder);
}
