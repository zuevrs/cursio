//! A task that was started in a Worktree is read by what its start recorded. These tests go from a real start (the Worktree is made by the helper machinery in a scratch repository, and no agent is
//! started) to what the evidence sees of it, because a record that a test writes by hand holds the whole name of the commit whatever the start does.

use super::scene::{Open, git, write};
use super::*;
use crate::assistant_tasks::dispatch::Dispatched;
use crate::assistant_tasks::fakes::{Rig, commit_repo};
use crate::assistant_tasks::fixtures::edits;
use crate::gitops::Kind;
use std::path::Path;

const LIB: &str = "pub fn parse() {}\npub fn trim() {}\npub fn end() {}\n";

/// A project with `src/lib.rs` committed, and a task that changes files, started: the task as its record has it once its start has put it in a Worktree, and the commit the project stood on. None where git
/// is not here, and the test says it was skipped.
fn started_task(rig: &Rig) -> Option<(Operation, String)> {
    let root = &rig.world.root;
    if !commit_repo(root) {
        println!("SKIPPED: git is not here");
        return None;
    }
    // What is read of a Worktree goes through the program's own git, which reads the person's settings: names that they keep out of every repository must not hide a file of these tests.
    git(root, &["config", "core.excludesFile", crate::os_paths::null_device()]);
    write(root, "src/lib.rs", LIB);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "files"]);
    let head = git(root, &["rev-parse", "HEAD"]);
    let id = rig.waiting_as(&edits(&rig.world, "press-1"));
    assert!(matches!(rig.dispatcher("run-a").dispatch(&id, &rig.here()).unwrap(), Dispatched::Started { .. }));
    Some((rig.op(&id), head))
}

fn seen(task: &Operation, now: u64) -> Seen {
    match look(task, now, &Open::default(), &GitWitness::default()) {
        Look::Seen(seen) => *seen,
        Look::Unavailable(why) => panic!("nothing was seen: {}", why.words()),
    }
}

fn unavailable(task: &Operation) -> Why {
    match look(task, 40, &Open::default(), &GitWitness::default()) {
        Look::Seen(_) => panic!("the Worktree was read"),
        Look::Unavailable(why) => why,
    }
}

#[test]
fn the_files_that_a_helper_changes_in_the_worktree_its_start_made_are_seen_from_the_commit_that_start_recorded() {
    let rig = Rig::new("made-seen");
    let Some((task, head)) = started_task(&rig) else { return };
    let place = task.place.clone().expect("the Worktree is written in the task");
    assert_eq!(place.commit, head, "the whole name of the commit it began at, and not the start of it that the words of the start say");
    assert!(place.from.contains(&head[..9]), "{}", place.from);
    let worktree = Path::new(&place.path);

    let clean = seen(&task, 20);
    assert_eq!(clean.binding.base, head);
    assert!(clean.changes.files.is_empty() && clean.anchor.dirty.is_clean(), "a Worktree that was made and left alone has nothing to show");

    // The helper changes the second line of a file.
    write(worktree, "src/lib.rs", &LIB.replace("trim() {}", "trim() -> u8 { 1 }"));
    let edited = seen(&task, 21);
    let names: Vec<&str> = edited.changes.files.iter().map(|change| change.path.as_str()).collect();
    assert_eq!(names, ["src/lib.rs"]);
    let lib = edited.changes.at("src/lib.rs").expect("the file that was changed");
    assert_eq!((lib.kind, lib.held), (Kind::Modified, Held::Uncommitted));
    assert!(edited.patch.text.contains("@@ -2 +2 @@"), "the change begins at the second line: {}", edited.patch.text);
    assert_ne!(edited.anchor.state, clean.anchor.state);

    // It changes the file again, and then commits it: the same file, now with the commit that holds it.
    write(worktree, "src/lib.rs", &LIB.replace("trim() {}", "trim() -> u8 { 2 }"));
    let again = seen(&task, 22);
    assert_ne!(again.anchor.state, edited.anchor.state, "an edit moves what a result is tied to");
    git(worktree, &["add", "-A"]);
    git(worktree, &["commit", "-q", "-m", "trim"]);
    let committed = seen(&task, 23);
    assert_eq!(committed.changes.at("src/lib.rs").map(|change| (change.kind, change.held)), Some((Kind::Modified, Held::Committed)));
    assert_ne!(committed.anchor.revision, head);
}

#[test]
fn a_worktree_that_was_taken_away_is_gone_and_a_task_of_another_computer_is_not_read_from_here() {
    let rig = Rig::new("made-gone");
    let Some((task, _)) = started_task(&rig) else { return };
    let place = task.place.clone().expect("the Worktree is written in the task");
    assert!(matches!(look(&task, 30, &Open::default(), &GitWitness::default()), Look::Seen(_)));

    let mut elsewhere = task.clone();
    elsewhere.host = "box".into();
    assert_eq!(unavailable(&elsewhere), Why::Elsewhere { host: "box".into() });

    git(&rig.world.root, &["worktree", "remove", "--force", &place.path]);
    assert!(!Path::new(&place.path).exists());
    assert_eq!(unavailable(&task), Why::Gone);
}

#[test]
fn a_worktree_that_was_made_again_at_the_same_path_is_not_the_folder_that_a_result_was_first_looked_at_in() {
    let rig = Rig::new("made-again");
    let Some((task, head)) = started_task(&rig) else { return };
    let place = task.place.clone().expect("the Worktree is written in the task");
    let worktree = Path::new(&place.path);
    let Some(was) = WorktreeId::of(worktree) else { return println!("SKIPPED: this disk does not tell one folder from another") };
    let look_at = |task: &Operation, was: Option<WorktreeId>| assess(task, 60, &Open::default(), &GitWitness::default(), &Facts { folder: was, ..Facts::default() });
    write(worktree, "src/lib.rs", &LIB.replace("trim() {}", "trim() -> u8 { 1 }"));
    let first = look_at(&task, Some(was));
    assert!(!matches!(first.summary.standing, Standing::Unavailable { .. }), "the folder that was looked at in is read: {:?}", first.summary.standing);
    assert_eq!(first.details.files.rows.len(), 1);

    // The Worktree is taken away and another is made at its place, from the same commit, with a file of its own: the path is the one that the task was given, and the folder is not.
    git(&rig.world.root, &["worktree", "remove", "--force", &place.path]);
    git(&rig.world.root, &["worktree", "add", "-q", "-b", "task/made-again", &place.path, &head]);
    write(worktree, "src/other.rs", "pub fn other() {}\n");
    match WorktreeId::of(worktree) {
        Some(now) if now != was => {}
        _ => return println!("SKIPPED: this disk gave the folder that was made again the same number and time"),
    }
    let again = look_at(&task, Some(was));
    assert_eq!(again.summary.standing, Standing::Unavailable { why: Why::Gone }, "another folder at the same path is not the Worktree of the task");
    assert!(again.details.files.rows.is_empty() && again.stamp.is_none(), "nothing of what stands there is shown, and nothing of it is kept to tell a later look from");

    // Where the first look kept no folder nothing is claimed: a folder cannot be told from one that was never looked at.
    assert!(!matches!(look_at(&task, None).summary.standing, Standing::Unavailable { .. }));
}

#[test]
fn a_record_that_holds_only_the_start_of_the_name_of_a_commit_is_not_read_and_the_commit_is_never_guessed() {
    let rig = Rig::new("made-short");
    let Some((task, head)) = started_task(&rig) else { return };
    let place = task.place.clone().expect("the Worktree is written in the task");
    write(Path::new(&place.path), "src/lib.rs", &LIB.replace("trim() {}", "trim() -> u8 { 1 }"));
    assert_eq!(seen(&task, 50).changes.files.len(), 1, "with the whole name it is read");

    // A start of the name of a commit that is there, a name of the commit that is not a name of an object, and a name of a branch: git would take each of them, and none is taken for the commit.
    let words = [head[..9].to_string(), head[..head.len() - 1].to_string(), format!("{head}~0"), format!("{head}^{{commit}}"), "HEAD".to_string(), place.branch.clone(), "main".to_string(), String::new()];
    for word in words {
        let mut older = task.clone();
        older.place.as_mut().expect("a Worktree").commit = word.clone();
        assert_eq!(unavailable(&older), Why::NoBase, "{word:?}");
    }
}
