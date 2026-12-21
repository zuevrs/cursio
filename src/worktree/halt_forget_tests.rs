//! A Retry that found the Worktree that git left not as it was left, and made another one that went well, lets go of the record that kept the old making (`halt::forget_moved`), and of that record only.
//! Nothing but the one record is taken away: no Worktree, branch or file, and no record that is another making's, whatever it says of itself or whatever stands beside it. A Cancel that came keeps
//! the record, as a Retry that is refused does (it never gets here). A Retry that goes on from a card that holds only the record of an earlier attempt does the same for that record
//! (`halt::forget_kept`). The trees are laid out from files alone, as git lays them out (`held_roots_tests`), so that no git and no shell runs.

use super::halt::held::{Held, Kind};
use super::halt::{Leftover, forget_kept, forget_moved};
use super::held_roots_tests::{Tree, failed_setup, project_at, root_of, snapshot, text, trees};
use super::*;
use crate::testkit::odd::Odd;

const ELSEWHERE: &str = "3333333";

/// The making of the task `fix` in `tree` that git stopped on after it made the Worktree whole, as it is kept in git's folder for it, and the Worktree that a Retry would go on in.
fn stopped(tree: &Tree) -> (Held, Leftover) {
    let held = Held { kind: Kind::Git, problem: "the post-checkout hook exited with code 1".to_string(), steps: Vec::new(), ..failed_setup(tree) };
    held.store(&tree.admin).expect("git's folder takes the record");
    let left = held.leftover(&tree.admin, &project_at(&tree.main));
    (held, left)
}

/// Where a Retry that found the Worktree moved makes the next one: beside it, under the next name.
fn next_to(tree: &Tree) -> PathBuf {
    tree.folder.with_file_name("fix-2")
}

#[test]
fn the_record_of_a_making_that_went_well_in_another_worktree_is_let_go_of_and_nothing_else_is_taken_away() {
    let odd = Odd::new("forget-moved");
    let root = root_of(&odd);
    let (one, two) = trees(&root);
    let (_, left) = stopped(&one);
    let (theirs, _) = stopped(&two);
    // A person worked in the Worktree that was left, and a file of theirs is in it.
    fs::write(one.folder.join("mine.txt"), "mine\n").unwrap();
    let before = snapshot(&root);
    assert!(Held::read(&one.admin).is_some() && Held::read(&two.admin).is_some(), "the premise: each project keeps the record of its making");

    assert!(forget_moved(&left, &next_to(&one), &Stop::default()), "the record that kept the old making is taken away");
    assert!(Held::read(&one.admin).is_none(), "and it does not read any more");
    assert_eq!(Held::read(&two.admin), Some(theirs), "the record of the other project's making is kept as it was");
    let after = snapshot(&root);
    let gone: Vec<&String> = before.keys().filter(|name| !after.contains_key(*name)).collect();
    assert!(gone.len() == 1 && gone[0].contains("/worktrees/fix/"), "one file is gone, in git's folder for the Worktree: {gone:?}");
    assert!(after.iter().all(|(name, held)| before.get(name) == Some(held)), "nothing was added or written over, and the files of the Worktree are as they were");
    assert!(one.folder.join("mine.txt").is_file() && one.folder.join(".git").is_file(), "the Worktree is where it was, with what a person put in it");
}

#[test]
fn a_record_that_is_not_the_one_that_git_stopped_kept_for_this_worktree_is_another_making_and_stays() {
    let odd = Odd::new("forget-other");
    let root = root_of(&odd);
    let (one, two) = trees(&root);
    let (kept, left) = stopped(&one);
    let others = [
        // A step of its setup failed in the folder, and wrote its own record in the same folder of git's.
        ("a record of a step that failed", Held { kind: Kind::Setup, steps: failed_setup(&one).steps, ..kept.clone() }),
        ("a record of another branch", Held { branch: "cursio/other".to_string(), ..kept.clone() }),
        ("a record of another commit", Held { head: ELSEWHERE.to_string(), ..kept.clone() }),
        ("a record of another folder", Held { path: text(&two.folder), ..kept.clone() }),
    ];
    for (which, other) in others {
        other.store(&one.admin).expect("git's folder takes the record");
        let before = snapshot(&root);
        assert!(!forget_moved(&left, &next_to(&one), &Stop::default()), "{which} is not this making's");
        assert_eq!(snapshot(&root), before, "{which}: nothing was taken away or written");
        assert_eq!(Held::read(&one.admin), Some(other), "{which}: it reads as it did");
    }

    // Somebody went on in the Worktree: it bears the mark of a task, and what is kept in git's folder for it is theirs.
    kept.store(&one.admin).expect("git's folder takes the record");
    write_marker(&one.admin, &Marker { name: "fix".to_string(), ..Marker::default() }).expect("the mark is written");
    let before = snapshot(&root);
    assert!(!forget_moved(&left, &next_to(&one), &Stop::default()), "a Worktree that was marked as a task is somebody's");
    assert_eq!((snapshot(&root), Held::read(&one.admin)), (before, Some(kept)), "and nothing of it is touched");
}

#[test]
fn a_cancel_that_came_keeps_the_record_and_so_does_a_worktree_made_in_the_same_folder_and_a_folder_that_holds_none() {
    let odd = Odd::new("forget-kept");
    let root = root_of(&odd);
    let (one, _two) = trees(&root);
    let (kept, left) = stopped(&one);
    let before = snapshot(&root);

    // A Cancel that came is the last word: what was kept is kept, though the Worktree was made.
    let cancelled = Stop::default();
    cancelled.ask();
    assert!(!forget_moved(&left, &next_to(&one), &cancelled), "the person let go, and the record is as it was kept");
    // The Worktree that was made is the folder of the making: nothing else was made, and the making is not done.
    assert!(!forget_moved(&left, &one.folder, &Stop::default()), "the same folder is not another Worktree");
    assert_eq!((snapshot(&root), Held::read(&one.admin)), (before, Some(kept)), "nothing was taken away or written");

    // Where nothing is kept, nothing is made one.
    Held::forget(&one.admin);
    let bare = snapshot(&root);
    assert!(!forget_moved(&left, &next_to(&one), &Stop::default()), "there is no record to let go of");
    assert_eq!(snapshot(&root), bare, "and nothing was written");
}

#[test]
fn a_record_that_a_card_carried_is_let_go_of_once_a_worktree_went_well_and_of_that_record_only() {
    let odd = Odd::new("forget-carried");
    let root = root_of(&odd);
    let (one, two) = trees(&root);
    let (kept, _) = stopped(&one);
    let (theirs, _) = stopped(&two);
    fs::write(one.folder.join("mine.txt"), "mine\n").unwrap();

    // A step of another making's setup failed in the folder, and wrote its own record in the same folder of git's: it is not the one that git's stop kept.
    let step = Held { kind: Kind::Setup, steps: failed_setup(&one).steps, ..kept.clone() };
    step.store(&one.admin).expect("git's folder takes the record");
    let before = snapshot(&root);
    assert!(!forget_kept(&one.admin, &next_to(&one), &Stop::default()), "a record of a step that failed is another making's");
    assert_eq!((snapshot(&root), Held::read(&one.admin)), (before, Some(step)), "and nothing of it is touched");

    // A Cancel that came is the last word, and the Worktree that was made in the folder of the record is not another one.
    kept.store(&one.admin).expect("git's folder takes the record");
    let before = snapshot(&root);
    let cancelled = Stop::default();
    cancelled.ask();
    assert!(!forget_kept(&one.admin, &next_to(&one), &cancelled), "the person let go, and the record is as it was kept");
    assert!(!forget_kept(&one.admin, &one.folder, &Stop::default()), "the same folder is not another Worktree");
    assert_eq!((snapshot(&root), Held::read(&one.admin)), (before.clone(), Some(kept.clone())), "nothing was taken away or written");

    // A Worktree went well elsewhere: the record that kept the earlier attempt is let go of, and nothing else is taken away.
    assert!(forget_kept(&one.admin, &next_to(&one), &Stop::default()), "the record that kept the earlier attempt is taken away");
    assert!(Held::read(&one.admin).is_none(), "and it does not read any more");
    assert_eq!(Held::read(&two.admin), Some(theirs), "the record of the other project's making is kept as it was");
    let after = snapshot(&root);
    let gone: Vec<&String> = before.keys().filter(|name| !after.contains_key(*name)).collect();
    assert!(gone.len() == 1 && gone[0].contains("/worktrees/fix/"), "one file is gone, in git's folder for the Worktree: {gone:?}");
    assert!(after.iter().all(|(name, held)| before.get(name) == Some(held)), "nothing was added or written over, and the files of the Worktree are as they were");
    assert!(one.folder.join("mine.txt").is_file() && one.folder.join(".git").is_file(), "the Worktree is where it was, with what a person put in it");
    assert!(!forget_kept(&one.admin, &next_to(&one), &Stop::default()), "where nothing is kept, nothing is let go of");

    // Somebody went on in the Worktree: it bears the mark of a task, and what is kept in git's folder for it is theirs.
    kept.store(&one.admin).expect("git's folder takes the record");
    write_marker(&one.admin, &Marker { name: "fix".to_string(), ..Marker::default() }).expect("the mark is written");
    let before = snapshot(&root);
    assert!(!forget_kept(&one.admin, &next_to(&one), &Stop::default()), "a Worktree that was marked as a task is somebody's");
    assert_eq!((snapshot(&root), Held::read(&one.admin)), (before, Some(kept)), "and nothing of it is touched");
}
