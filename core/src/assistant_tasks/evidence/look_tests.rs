//! What is seen of a task's Worktree: its files, what each is, whether it is committed, where the Worktree stood, and what the doors say before the disk is asked.

use super::scene::{Canned, Open, Switch, git, started, tree, write};
use super::*;
use crate::assistant_tasks::record::{Kind as ReportKind, Link as ThreadLink, Report};
use crate::gitops::Kind;
use crate::gitops::look::{Looked, Part};
use std::sync::atomic::Ordering;

fn seen(task: &Operation, now: u64) -> Seen {
    match look(task, now, &Open::default(), &GitWitness::default()) {
        Look::Seen(seen) => *seen,
        Look::Unavailable(why) => panic!("nothing was seen: {}", why.words()),
    }
}

fn paths(changes: &Changes) -> Vec<&str> {
    changes.files.iter().map(|change| change.path.as_str()).collect()
}

#[test]
fn the_files_of_a_task_are_seen_as_what_they_are_and_tied_to_the_task() {
    let Some(tree) = tree("files") else { return };
    let task = started("p1", &tree.root, &tree.base);
    // A commit that the task made, a change in the folder on top of it, a file that git does not know yet and one that was taken away.
    write(&tree.root, "src/lib.rs", "pub fn one() -> u32 {\n    1\n}\npub fn two() -> u32 {\n    2\n}\n");
    write(&tree.root, "src/new.rs", "pub fn new() {}\n");
    git(&tree.root, &["add", "-A"]);
    git(&tree.root, &["commit", "-q", "-m", "work"]);
    write(&tree.root, "src/lib.rs", "pub fn one() -> u32 {\n    1\n}\npub fn two() -> u32 {\n    3\n}\n");
    write(&tree.root, "notes.txt", "scratch\n");
    std::fs::remove_file(tree.root.join("README.md")).unwrap();

    let seen = seen(&task, 50);
    assert_eq!(seen.binding, Binding::of(&task));
    assert_eq!((seen.binding.thread.as_str(), seen.binding.base.as_str(), seen.at), ("thread-p1", tree.base.as_str(), 50));
    assert_eq!(seen.anchor.revision, git(&tree.root, &["rev-parse", "HEAD"]));
    assert_eq!(paths(&seen.changes), ["README.md", "notes.txt", "src/lib.rs", "src/new.rs"]);

    let lib = seen.changes.at("src/lib.rs").unwrap();
    assert_eq!((lib.kind, lib.held, lib.added, lib.removed), (Kind::Modified, Held::Both, Some(3), Some(0)), "a commit holds some of it and the folder holds more");
    let new = seen.changes.at("src/new.rs").unwrap();
    assert_eq!((new.kind, new.held, new.added), (Kind::Added, Held::Committed, Some(1)));
    let gone = seen.changes.at("README.md").unwrap();
    assert_eq!((gone.kind, gone.held, gone.removed), (Kind::Deleted, Held::Uncommitted, Some(1)));
    let fresh = seen.changes.at("notes.txt").unwrap();
    assert_eq!((fresh.kind, fresh.held, fresh.form, fresh.added), (Kind::Added, Held::Untracked, Form::Text, Some(1)), "the bounded addition was read in full");
    assert!(seen.changes.at("tests/one.rs").is_none(), "what the task left alone is not its change");

    let totals = &seen.changes.totals;
    assert_eq!((totals.files, totals.added, totals.removed, totals.deleted, totals.uncommitted, totals.untracked), (4, 5, 1, 1, 3, 1));
    assert_eq!(seen.anchor.dirty, Dirty { edited: 2, fresh: 1, partly: false });
    assert!(!seen.changes.partly && seen.patch.whole);
    assert_eq!(seen.anchor.state.len(), 64);
    assert!(seen.patch.text.contains("diff --git a/src/lib.rs b/src/lib.rs"));
}

#[test]
fn a_rename_a_binary_file_and_a_link_are_told_as_what_they_are() {
    let Some(tree) = tree("forms") else { return };
    let task = started("p2", &tree.root, &tree.base);
    std::fs::write(tree.root.join("bin.dat"), [0u8, 159, 146, 150, 0]).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("src/lib.rs", tree.root.join("link")).unwrap();
    git(&tree.root, &["add", "-A"]);
    git(&tree.root, &["commit", "-q", "-m", "more"]);
    git(&tree.root, &["mv", "src/lib.rs", "src/core.rs"]);

    let seen = seen(&task, 1);
    let renamed = seen.changes.at("src/core.rs").unwrap();
    assert_eq!((renamed.kind, renamed.was.as_deref(), renamed.held, renamed.added, renamed.removed), (Kind::Renamed, Some("src/lib.rs"), Held::Uncommitted, Some(0), Some(0)));
    assert!(seen.changes.at("src/lib.rs").is_none(), "a rename is one entry, and the old name is not a change of its own");
    let binary = seen.changes.at("bin.dat").unwrap();
    assert_eq!((binary.form, binary.added, binary.removed, binary.held), (Form::Binary, None, None, Held::Committed), "a file that is not text has no lines");
    #[cfg(unix)]
    {
        let link = seen.changes.at("link").unwrap();
        assert_eq!((link.form, link.added), (Form::Link, None), "what a link points at is not read");
    }
    assert_eq!((seen.changes.totals.binary, seen.changes.totals.renamed), (1, 1));
}

#[test]
fn the_fingerprint_stays_while_nothing_moves_and_changes_with_a_file_and_with_the_commit() {
    let Some(tree) = tree("state") else { return };
    let task = started("p3", &tree.root, &tree.base);
    let clean = seen(&task, 1);
    assert!(clean.changes.files.is_empty() && clean.anchor.dirty.is_clean(), "a Worktree that was made and left alone has nothing to show");
    assert_eq!(clean.anchor.revision, tree.base);

    write(&tree.root, "src/lib.rs", "pub fn one() -> u32 {\n    2\n}\n");
    let first = seen(&task, 2);
    let again = seen(&task, 3);
    assert_eq!(first.anchor, again.anchor, "the same files give the same anchor");
    assert_ne!(first.anchor.state, clean.anchor.state);
    assert!(first.anchor.touched > 0 && !first.anchor.dirty.is_clean());

    write(&tree.root, "src/lib.rs", "pub fn one() -> u32 {\n    2\n}\n// more\n");
    let edited = seen(&task, 4);
    assert_ne!(edited.anchor.state, first.anchor.state, "an edit moves it");

    git(&tree.root, &["add", "-A"]);
    git(&tree.root, &["commit", "-q", "-m", "work"]);
    let committed = seen(&task, 5);
    assert_ne!(committed.anchor.revision, edited.anchor.revision);
    assert_ne!(committed.anchor.state, edited.anchor.state, "a commit moves it, though the files are the same");
    assert!(committed.anchor.dirty.is_clean());
    assert_eq!(committed.changes.at("src/lib.rs").map(|change| change.held), Some(Held::Committed));
}

#[test]
fn nothing_is_read_for_a_task_of_another_computer_or_with_no_worktree() {
    let Some(tree) = tree("never") else { return };
    let witness = Canned::new(Err(Why::Gone));
    let open = Open::default();

    let mut elsewhere = started("p4", &tree.root, &tree.base);
    elsewhere.host = "box".into();
    assert_eq!(look(&elsewhere, 1, &open, &witness), Look::Unavailable(Why::Elsewhere { host: "box".into() }));

    let mut reads = started("p5", &tree.root, &tree.base);
    reads.place = None;
    assert_eq!(look(&reads, 1, &open, &witness), Look::Unavailable(Why::NoWorktree), "what a person changes in the project is not a task that only reads");
    // MENDED TO THE NEW FACT: this said `(0, 0)`, that the allowances are not asked for a task with no Worktree. They are asked first now, for a task that only reads too: what its Thread ran and said is shown
    // for the folder of its Project, and not once the assistant may not be used there (`a_task_that_only_reads_is_withheld_when_the_assistant_may_not_be_used_in_its_folder`, `assess_tests`).
    // The disk is still not asked: what a person changes in the project is not the work of a task that only reads.
    assert_eq!((witness.asked.load(Ordering::SeqCst), open.asked.load(Ordering::SeqCst)), (0, 1), "the disk was not asked, and the allowances were");
}

#[test]
fn an_allowance_that_was_taken_back_stops_the_read_before_the_disk_is_asked() {
    let Some(tree) = tree("revoked") else { return };
    let task = started("p6", &tree.root, &tree.base);
    let door = Switch::new(true);
    let witness = GitWitness::default();
    assert!(matches!(look(&task, 1, &door, &witness), Look::Seen(_)));

    door.allowed.store(false, Ordering::SeqCst);
    let canned = Canned::new(Err(Why::Gone));
    let Look::Unavailable(Why::Revoked { words }) = look(&task, 2, &door, &canned) else { panic!("it was read") };
    assert!(words.contains("allowed"), "{words}");
    assert_eq!(canned.asked.load(Ordering::SeqCst), 0, "a Worktree that the assistant may not be used for is never read");
    assert_eq!(door.asked.load(Ordering::SeqCst), 2, "the door is asked each time and never answered from before");
}

#[test]
fn the_defaults_read_nothing_and_say_why() {
    let Some(tree) = tree("defaults") else { return };
    let task = started("p7", &tree.root, &tree.base);
    let Look::Unavailable(Why::Revoked { words }) = look(&task, 1, &NoReach, &GitWitness::default()) else { panic!("no door was put in place and it was read") };
    assert!(words.contains("nothing says"), "{words}");
    assert_eq!(look(&task, 1, &Open::default(), &NoWitness), Look::Unavailable(Why::NoWitness));
}

#[test]
fn a_worktree_that_is_gone_or_has_no_recorded_base_or_a_base_that_is_not_there_says_so() {
    let Some(tree) = tree("gone") else { return };
    let open = Open::default();
    let witness = GitWitness::default();

    let mut no_base = started("p8", &tree.root, "");
    assert_eq!(look(&no_base, 1, &open, &witness), Look::Unavailable(Why::NoBase));
    no_base.place.as_mut().unwrap().commit = "not-a-commit".into();
    assert_eq!(look(&no_base, 1, &open, &witness), Look::Unavailable(Why::NoBase), "a name that is no object name is never given to git");

    let missing = started("p9", &tree.root, &"deadbeef".repeat(5));
    let Look::Unavailable(Why::Unreadable { words }) = look(&missing, 1, &open, &witness) else { panic!("a commit that is not there was read") };
    assert!(!words.is_empty() && !words.contains('\n'));

    let task = started("p10", &tree.root, &tree.base);
    std::fs::remove_dir_all(&tree.root).unwrap();
    assert_eq!(look(&task, 1, &open, &witness), Look::Unavailable(Why::Gone));
}

#[test]
fn a_folder_that_came_into_being_after_the_result_was_reported_is_not_the_worktree_of_the_task() {
    let Some(tree) = tree("replaced") else { return };
    if std::fs::metadata(&tree.root).and_then(|meta| meta.created()).is_err() {
        return println!("SKIPPED: this disk does not say when a folder was made");
    }
    let witness = Canned::new(Err(Why::NoBase));
    let open = Open::default();
    let reported = |at: u64| Report { kind: ReportKind::Result, cut: false, text: "Done.".into(), at, link: ThreadLink { host: String::new(), agent: "codex".into(), thread: "thread-p11".into() } };

    // The task reported after its folder was made, as every task does: the folder is its Worktree, and the disk is asked.
    let mut task = started("p11", &tree.root, &tree.base);
    task.report = Some(reported(u64::MAX));
    assert_eq!(look(&task, 1, &open, &witness), Look::Unavailable(Why::NoBase));
    assert_eq!(witness.asked.load(Ordering::SeqCst), 1, "a folder that is older than the result is read");

    // The task reported long before this folder was made: its own Worktree was taken away and its name was given to another task. What stands in the folder is that task's work, and the disk is not asked.
    task.report = Some(reported(5));
    assert_eq!(look(&task, 2, &open, &witness), Look::Unavailable(Why::Gone), "a folder that is younger than the result is no Worktree of the task");
    assert_eq!(witness.asked.load(Ordering::SeqCst), 1, "what stands in it was not read");

    // A task that has not reported has no moment to tell its folder by: nothing is claimed.
    task.report = None;
    assert_eq!(look(&task, 3, &open, &witness), Look::Unavailable(Why::NoBase));
    assert_eq!(witness.asked.load(Ordering::SeqCst), 2);
}

fn part(text: &[u8], cut: bool) -> Part {
    Part { bytes: text.to_vec(), cut, read: true }
}

fn looked(against: &[u8]) -> Looked {
    Looked {
        head: "a".repeat(40),
        against: part(against, false),
        counts: part(b"", false),
        uncommitted: part(b"", false),
        committed: part(b"", false),
        fresh: part(b"", false),
        patch: part(b"", false),
        ran_out: false,
    }
}

const RECORDS: &[u8] = b":100644 100644 aaa bbb M\0a.rs\0:100644 100644 aaa bbb R90\0b.rs\0c.rs\0";

#[test]
fn a_list_that_was_cut_keeps_only_the_records_that_are_whole() {
    let first = b":100644 100644 aaa bbb M\0a.rs\0".len();
    for end in 0..=RECORDS.len() {
        let listed = changes::parse_raw(&RECORDS[..end]);
        let names: Vec<(&str, Option<&str>)> = listed.entries.iter().map(|entry| (entry.path.as_str(), entry.was.as_deref())).collect();
        let expected: &[(&str, Option<&str>)] = if end == RECORDS.len() {
            &[("a.rs", None), ("c.rs", Some("b.rs"))]
        } else if end >= first {
            &[("a.rs", None)]
        } else {
            &[]
        };
        assert_eq!(names, expected, "cut after {end} bytes");
        assert_eq!(listed.partly, ![0, first, RECORDS.len()].contains(&end), "cut after {end} bytes: only a cut inside a record says so");
    }
}

#[test]
fn what_names_no_file_of_the_worktree_is_left_out_and_counted() {
    let list = b":100644 100644 aaa bbb M\0src/a.rs\0:000000 100644 aaa bbb A\0../out.rs\0:100644 000000 aaa bbb D\0/abs.rs\0\
:100644 100644 aaa bbb M\0c:/win.rs\0:100644 100644 aaa bbb M\0dir/./x\0:100644 100644 aaa bbb M\0dir//x\0:100644 100644 aaa bbb M\0ok/b.rs\0";
    let listed = changes::parse_raw(list);
    let names: Vec<&str> = listed.entries.iter().map(|entry| entry.path.as_str()).collect();
    assert_eq!((names, listed.odd, listed.partly), (vec!["src/a.rs", "ok/b.rs"], 5, false));
    for good in ["a", "a/b.rs", "a b/c d.rs", "..a/b", "a../b"] {
        assert!(changes::within(good), "{good}");
    }
    for bad in ["", "/a", "\\a", "../a", "a/../b", "a/./b", "a//b", "C:/a", "a/"] {
        assert!(!changes::within(bad), "{bad:?}");
    }
}

#[test]
fn a_worktree_with_more_files_than_the_bound_names_the_bound_and_says_it_is_a_part() {
    let mut list = Vec::new();
    for number in 0..(changes::MOST_FILES + 40) {
        list.extend_from_slice(format!(":100644 100644 aaa bbb M\0f{number:05}.rs\0").as_bytes());
    }
    let seen = changes::read(&looked(&list));
    assert_eq!((seen.files.len(), seen.totals.files, seen.partly), (changes::MOST_FILES, changes::MOST_FILES, true));
    assert_eq!(seen.files[0].path, "f00000.rs");
    assert!(seen.files.windows(2).all(|pair| pair[0].path < pair[1].path), "they are in the order of their names");
}

#[test]
fn lists_that_were_cut_or_not_read_leave_what_is_committed_unsaid_and_the_count_partial() {
    let mut cut = looked(b":100644 100644 aaa bbb M\0a.rs\0");
    cut.uncommitted = part(b":100644 100644 aaa bbb M\0a.rs\0", true);
    let changes = changes::read(&cut);
    assert_eq!((changes.files[0].held, changes.partly), (Held::Unknown, true), "it is not said that a change is committed when the lists that tell were cut");
    assert!(changes::dirty_of(&cut).partly);

    let mut unread = looked(b":100644 100644 aaa bbb M\0a.rs\0");
    unread.fresh = Part::default();
    unread.counts = Part::default();
    let changes = changes::read(&unread);
    assert_eq!((changes.files[0].added, changes.partly), (None, true), "a count that git did not give is not a count of nothing");
    assert!(changes::dirty_of(&unread).partly && !changes::dirty_of(&unread).is_clean());

    let mut slow = looked(b"");
    slow.ran_out = true;
    assert!(changes::read(&slow).partly, "a look that ran out of time says it is a part");
}

#[test]
fn a_binding_says_what_differs_and_only_the_threads_own_name_is_the_threads() {
    let Some(tree) = tree("binding") else { return };
    let task = started("p11", &tree.root, &tree.base);
    let bound = Binding::of(&task);
    assert_eq!(bound.differs(&bound.clone()), None);
    let other = |change: &dyn Fn(&mut Binding)| {
        let mut other = bound.clone();
        change(&mut other);
        bound.differs(&other)
    };
    assert_eq!(other(&|other| other.task = Binding::of(&started("p12", &tree.root, &tree.base)).task), Some(Mismatch::Task));
    assert_eq!(other(&|other| other.thread = "thread-other".into()), Some(Mismatch::Thread));
    assert_eq!(other(&|other| other.worktree = "elsewhere".into()), Some(Mismatch::Worktree));
    assert_eq!(other(&|other| other.branch = "task/other".into()), Some(Mismatch::Worktree));
    assert_eq!(other(&|other| other.path = "/elsewhere".into()), Some(Mismatch::Worktree));
    assert_eq!(other(&|other| other.base = "f".repeat(40)), Some(Mismatch::Base));
    assert!(bound.owns_thread("thread-p11") && !bound.owns_thread("thread-p12") && !bound.owns_thread(""));
    let mut unstarted = task.clone();
    unstarted.child = None;
    assert!(!Binding::of(&unstarted).owns_thread(""), "a task that has not started has no Thread that says anything");
}

#[test]
fn the_assistants_of_a_person_are_the_door_and_a_project_that_was_taken_back_is_not_read() {
    let world = crate::assistant_tasks::fixtures::world("evidence-reach");
    let Some(tree) = tree("reach") else { return };
    let project = world.people.clear(&world.owner, "", &world.root).unwrap().project;
    let mut task = started("p13", &tree.root, &tree.base);
    task.owner = world.owner.clone();
    // The task was made in the Project of the folder (the door asks it by the Project of the task, as the search of tasks does).
    task.project = project.clone();
    task.folder = world.root.display().to_string();
    let witness = Canned::new(Err(Why::Gone));

    assert_eq!(look(&task, 1, &world.people, &witness), Look::Unavailable(Why::Gone), "the folder is one that was allowed, so the witness was asked");
    let seen = world.people.read().get(&world.owner).unwrap().revision;
    world.people.revoke_project(&world.owner, seen, &project).unwrap();
    let Look::Unavailable(Why::Revoked { words }) = look(&task, 2, &world.people, &witness) else { panic!("a project that was taken back was read") };
    assert!(words.contains("allow"), "{words}");
    assert_eq!(witness.asked.load(Ordering::SeqCst), 1, "only the first look reached the disk");

    task.folder = tree.root.display().to_string();
    assert!(matches!(look(&task, 3, &world.people, &witness), Look::Unavailable(Why::Revoked { .. })), "a folder that was never allowed is not read either");
}

#[test]
fn a_project_that_was_taken_back_and_allowed_again_does_not_give_back_the_files_of_a_task_made_before() {
    let world = crate::assistant_tasks::fixtures::world("evidence-reallowed");
    let Some(tree) = tree("reallowed") else { return };
    let project = world.people.clear(&world.owner, "", &world.root).unwrap().project;
    let task_in = |press: &str, made: u64| {
        let mut task = started(press, &tree.root, &tree.base);
        task.owner = world.owner.clone();
        task.project = project.clone();
        task.folder = world.root.display().to_string();
        task.made = made;
        task
    };
    let witness = Canned::new(Err(Why::Gone));
    let old = task_in("p15", 5);
    assert_eq!(look(&old, 1, &world.people, &witness), Look::Unavailable(Why::Gone), "while the first allowance stands the files are asked for");

    // The Project is taken back and allowed again. The clock of the assistants stands at 1000: the new allowance is newer than a task made at 5 and not newer than one made at 1000.
    let seen = world.people.read().get(&world.owner).unwrap().revision;
    world.people.revoke_project(&world.owner, seen, &project).unwrap();
    let seen = world.people.read().get(&world.owner).unwrap().revision;
    world.people.allow_folder(&world.owner, seen, &world.root).unwrap();
    let Look::Unavailable(Why::Revoked { words }) = look(&old, 2, &world.people, &witness) else { panic!("the files of a task that an earlier allowance covered were read") };
    assert!(words.contains("again"), "{words}");
    assert_eq!(witness.asked.load(Ordering::SeqCst), 1, "the disk was not asked for them");
    let new = task_in("p16", 1_000);
    assert_eq!(look(&new, 3, &world.people, &witness), Look::Unavailable(Why::Gone), "a task of the new allowance is read as before: the witness was asked");
    assert_eq!(witness.asked.load(Ordering::SeqCst), 2);

    // Another Project that covers the folder is not the Project that the task was made in.
    let mut elsewhere = task_in("p17", 1_000);
    elsewhere.project = crate::assistants::id::ProjectId::of("", &tree.root);
    assert!(matches!(look(&elsewhere, 4, &world.people, &witness), Look::Unavailable(Why::Revoked { .. })), "a task of a Project that the assistant is not allowed in is not read");
    assert_eq!(witness.asked.load(Ordering::SeqCst), 2);
}

#[test]
fn what_is_seen_serialises_for_what_is_kept_and_reads_back_as_it_was() {
    let Some(tree) = tree("keep") else { return };
    let task = started("p14", &tree.root, &tree.base);
    write(&tree.root, "src/lib.rs", "pub fn one() -> u32 {\n    2\n}\n");
    let seen = seen(&task, 9);
    let stamp = seen.stamp();
    let text = serde_json::to_string(&stamp).unwrap();
    assert_eq!(serde_json::from_str::<Stamp>(&text).unwrap(), stamp);
    assert!(!text.contains("src/lib.rs") && !text.contains("pub fn"), "a stamp holds no file name and no text of a file: {text}");
    let changes = serde_json::to_string(&seen.changes).unwrap();
    assert_eq!(serde_json::from_str::<Changes>(&changes).unwrap(), seen.changes);
}

/// What git gives as the name of the content of a file that has another time than the index holds: none.
const NO_NAME: &str = "0000000000000000000000000000000000000000";

fn listed_by_time(names: &[&str]) -> Vec<u8> {
    names.iter().flat_map(|name| format!(":100644 100644 aaa {NO_NAME} M\0{name}\0").into_bytes()).collect()
}

#[test]
fn separate_git_reads_must_describe_the_same_files() {
    let Some(tree) = tree("review-drift") else { return };
    let read = || crate::gitops::look::read(&tree.root, &tree.base, Default::default()).unwrap();
    write(&tree.root, "src/lib.rs", "changed\n");
    let mut during = read();
    assert!(!changes::read(&during).partly);
    git(&tree.root, &["restore", "src/lib.rs"]);
    write(&tree.root, "tests/one.rs", "different\n");
    let stable = read();
    during.patch = stable.patch;
    assert!(changes::read(&during).partly);
    let next = read();
    assert!(!changes::read(&next).partly);
    assert_eq!(paths(&changes::read(&next)), ["tests/one.rs"]);
    std::fs::remove_dir_all(tree.root).unwrap();
}

#[test]
fn a_file_that_git_lists_for_its_time_alone_is_no_change_unless_the_patch_has_a_header_for_it() {
    let raw = listed_by_time(&["a.rs", "b.rs"]);
    let patch = b"diff --git a/b.rs b/b.rs\n--- a/b.rs\n+++ b/b.rs\n@@ -1 +1 @@\n-x\n+y\n";
    let mut seen = looked(&raw);
    seen.uncommitted = part(&raw, false);
    seen.patch = part(patch, false);
    let changes = changes::read(&seen);
    assert_eq!(paths(&changes), ["b.rs"], "a.rs has another time and holds what it did");
    assert_eq!(changes::dirty_of(&seen).edited, 1);

    seen.patch = part(patch, true);
    assert_eq!(paths(&changes::read(&seen)), ["a.rs", "b.rs"], "a patch that was cut says nothing of the files that it does not reach");
    assert_eq!(changes::dirty_of(&seen).edited, 2);
    seen.patch = Part::default();
    assert_eq!(paths(&changes::read(&seen)), ["a.rs", "b.rs"], "nor does one that was not read");
}

#[test]
fn only_a_file_of_one_mode_with_no_name_for_its_content_can_be_one_that_has_only_another_time() {
    let raw = format!(
        ":100644 100755 aaa {NO_NAME} M\0mode.sh\0:000000 000000 {NO_NAME} {NO_NAME} U\0conflict.rs\0:100644 100644 aaa bbb M\0named.rs\0:100644 100644 aaa {NO_NAME} M\0quote\"d.rs\0:100644 100644 aaa {NO_NAME} T\0type.rs\0"
    )
    .into_bytes();
    let mut seen = looked(&raw);
    seen.patch = part(b"", false);
    assert_eq!(paths(&changes::read(&seen)), ["conflict.rs", "mode.sh", "named.rs", "quote\"d.rs", "type.rs"], "none of them is left out for its time alone");
}

#[test]
fn a_file_that_the_commits_changed_is_not_judged_by_a_patch_that_is_against_the_first_commit() {
    let raw = listed_by_time(&["a.rs", "b.rs"]);
    let mut seen = looked(b"");
    seen.uncommitted = part(&raw, false);
    seen.committed = part(b":100644 100644 aaa bbb M\0a.rs\0", false);
    seen.patch = part(b"", false);
    assert_eq!(changes::dirty_of(&seen).edited, 1, "b.rs has only another time; a.rs may differ from HEAD, and a patch against the first commit cannot say");
}
