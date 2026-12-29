//! A git that does not answer while a held making is looked at or a Retry is pressed (`halt::moved`, `halt::drift`, `halt::retry`, `halt::resume`, `held::checked_in`). That says nothing of the folder, so it
//! is told as what it is and never as a Worktree that moved: nothing is run, made, written or taken away, the record of the making stands as it was kept, and the same look asked again once git
//! answers finds the Worktree as it was kept. The git of these tests is a stand-in (`TEST_GIT`) that is told to fail, as a git that is busy, locked out or not there does, so that no git and no shell is
//! started and the trees are laid out from files alone (`held_roots_tests`). Where git does answer and says that the folder is not listed, or that it is on another commit, what is told is what it was.

use super::halt::held::{self, Held, Kind};
use super::halt::{Drift, Stage, Stand, drift, moved, resume, retry, same_place, stand_as};
use super::held_roots_tests::{RAN, Tree, as_git_writes, failed_setup, project_at, root_of, snapshot, trees};
use super::*;
use crate::testkit::odd::Odd;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const BRANCH: &str = "cursio/fix";
const HEAD: &str = "2222222222222222222222222222222222222222";
const ELSEWHERE: &str = "3333333333333333333333333333333333333333";

/// What the git of a test says of one project and the Worktree of its task, and which of its answers end with `fatal`.
struct Fake {
    main: PathBuf,
    folder: PathBuf,
    /// `worktree list` answers (false: it ends with `fatal`).
    lists: Cell<bool>,
    /// The list that it gives holds the Worktree of the task beside the project (false: only the project).
    holds: Cell<bool>,
    /// The commit that the folder of the Worktree says it is on (none: the question ends with `fatal`).
    head: RefCell<Option<String>>,
    /// Where git's folder is, as `rev-parse --git-common-dir` says it (false: the question ends with `fatal`).
    common: Cell<bool>,
}

impl Fake {
    fn of(tree: &Tree) -> Rc<Fake> {
        Rc::new(Fake { main: tree.main.clone(), folder: tree.folder.clone(), lists: Cell::new(true), holds: Cell::new(true), head: RefCell::new(Some(HEAD.to_string())), common: Cell::new(true) })
    }
}

/// What git says to the questions that a look and a Retry ask. Every other question ends with `fatal`, so that a place that asks git something that the test did not think of fails here and is not
/// answered by a git that was started.
fn git_says(fake: &Rc<Fake>) -> impl Fn(&Path, &[&str]) -> Said + 'static {
    let fake = fake.clone();
    move |dir, args| {
        let said = |out: String| Said { ok: true, out, err: String::new() };
        let failed = || Said { ok: false, out: String::new(), err: format!("fatal: the git of this test does not answer {args:?}") };
        let in_main = same_place(dir, &fake.main);
        match args {
            ["rev-parse", "--git-common-dir"] if in_main && fake.common.get() => said(".git".to_string()),
            ["rev-parse", "HEAD"] if !in_main => match fake.head.borrow().clone() {
                Some(head) => said(head),
                None => failed(),
            },
            ["worktree", "list", "--porcelain", "-z"] if in_main && fake.lists.get() => {
                let mut out = format!("worktree {}\0HEAD {}\0branch refs/heads/main\0\0", as_git_writes(&fake.main), HEAD);
                if fake.holds.get() {
                    out.push_str(&format!("worktree {}\0HEAD {}\0branch refs/heads/{}\0\0", as_git_writes(&fake.folder), HEAD, BRANCH));
                }
                said(out)
            }
            _ => failed(),
        }
    }
}

/// Git, as the test says it, for as long as this lives: nothing asked on this thread starts a git.
struct NoGit;

impl NoGit {
    fn says(fake: &Rc<Fake>) -> NoGit {
        TEST_GIT.with(|slot| *slot.borrow_mut() = Some(Rc::new(git_says(fake))));
        NoGit
    }
}

impl Drop for NoGit {
    fn drop(&mut self) {
        TEST_GIT.with(|slot| *slot.borrow_mut() = None);
    }
}

/// The making of the task `fix` that git stopped on after it had made the Worktree whole, as the record keeps it.
fn stopped_by_git(tree: &Tree) -> Held {
    Held { kind: Kind::Git, head: HEAD.to_string(), problem: "the post-checkout hook exited with code 1".to_string(), steps: Vec::new(), ..failed_setup(tree) }
}

#[test]
fn a_git_that_does_not_answer_is_told_as_that_and_never_as_a_worktree_that_moved() {
    let odd = Odd::new("silent-look");
    let root = root_of(&odd);
    let (one, _two) = trees(&root);
    let fake = Fake::of(&one);
    let _git = NoGit::says(&fake);
    let held = Held { head: HEAD.to_string(), ..failed_setup(&one) };
    held.store(&one.admin).expect("git's folder takes the record");
    let seal = held.seal_of(&one.admin, RAN);
    let before = snapshot(&root);
    assert_eq!(moved(&seal), None, "the premise: where git answers, the Worktree stands as it was kept");

    // The list does not answer: nothing is known of the project. A list that does answer and does not hold the folder says that the project is not the Worktree's, as it always did.
    fake.lists.set(false);
    assert_eq!(moved(&seal), Some(Drift::Silent), "git did not answer, and that is no word on the project");
    fake.lists.set(true);
    fake.holds.set(false);
    assert_eq!(moved(&seal), Some(Drift::Project), "git answered, and lists no such folder for the project");
    fake.holds.set(true);

    // The commit of the folder does not answer: that is no other commit than the one that was kept. A commit that git does say, and that is another, is another.
    *fake.head.borrow_mut() = None;
    assert_eq!(moved(&seal), Some(Drift::Silent), "git did not say the commit, and that is no other commit");
    *fake.head.borrow_mut() = Some(ELSEWHERE.to_string());
    assert_eq!(moved(&seal), Some(Drift::Revision), "git said another commit");
    *fake.head.borrow_mut() = Some(HEAD.to_string());

    // Asked again once git answers, the Worktree stands as it was kept, and none of it ran, wrote or took away anything.
    assert_eq!(moved(&seal), None);
    assert_eq!(snapshot(&root), before);
}

#[test]
fn a_folder_is_told_as_one_that_git_does_not_list_only_where_git_answered_and_does_not_list_it() {
    let odd = Odd::new("silent-stand");
    let root = root_of(&odd);
    let (one, _two) = trees(&root);
    let fake = Fake::of(&one);
    let _git = NoGit::says(&fake);
    let before = snapshot(&root);
    let stands = || stand_as(&one.main, &one.folder, BRANCH, &one.admin);
    assert!(matches!(stands(), Stand::Whole { .. }), "the premise: where git answers and lists the folder, it stands");

    // Git answers and lists no such folder: that is what it says of it. Git does not answer: that is no word on the folder, which is left as it is and looked at again.
    fake.holds.set(false);
    assert!(matches!(stands(), Stand::Partial { .. }), "git answered, and lists no such folder");
    fake.holds.set(true);
    fake.lists.set(false);
    assert!(matches!(stands(), Stand::Silent { .. }), "git did not answer, and that says nothing of the folder");
    assert_eq!(stand_as(&one.main, &one.folder.join("gone"), BRANCH, &one.admin), Stand::Nothing, "a folder that is not there is not there, whatever git says");
    fake.lists.set(true);
    assert!(matches!(stands(), Stand::Whole { .. }), "asked again once git answers, the folder stands");
    assert_eq!(snapshot(&root), before, "looking made, wrote and took away nothing");
}

#[test]
fn a_retry_of_a_step_runs_nothing_while_git_does_not_answer_and_is_free_to_run_that_step_once_it_does() {
    let odd = Odd::new("silent-retry");
    let root = root_of(&odd);
    let (one, _two) = trees(&root);
    let fake = Fake::of(&one);
    let _git = NoGit::says(&fake);
    // The project says the setup that failed, as a project does: a Retry runs the line that failed only where the file still says it.
    fs::create_dir_all(one.main.join(".cursio")).unwrap();
    fs::write(one.main.join(SETTINGS), format!("setup = \"{}\"\n", RAN)).unwrap();
    let held = Held { head: HEAD.to_string(), ..failed_setup(&one) };
    held.store(&one.admin).expect("git's folder takes the record");
    let seal = held.seal_of(&one.admin, RAN);
    let before = snapshot(&root);

    fake.lists.set(false);
    assert_eq!(drift(&seal, Stage::Setup, None), Some(Drift::Silent));
    assert_eq!(retry(&seal, Stage::Setup, None, &Stop::default()).err(), Some(Drift::Silent), "the step is not run where git cannot say that the folder is the one it failed in");
    assert!(!one.folder.join("ran.txt").exists(), "nothing ran");
    assert_eq!(snapshot(&root), before, "and nothing was made, written or taken away, the record of the step included");

    // Git answers again: nothing is in the way of the one step that failed, and the record says it as it did.
    fake.lists.set(true);
    assert_eq!(drift(&seal, Stage::Setup, None), None);
    assert_eq!(Held::read(&one.admin), Some(held), "the record stands as it was kept");
}

#[test]
fn a_making_found_again_while_the_list_does_not_answer_is_still_found_and_told_as_silent_and_found_whole_once_it_does() {
    let odd = Odd::new("silent-found");
    let root = root_of(&odd);
    let (one, _two) = trees(&root);
    let fake = Fake::of(&one);
    let _git = NoGit::says(&fake);
    let held = stopped_by_git(&one);
    held.store(&one.admin).expect("git's folder takes the record");
    let words = vec!["fix the build".to_string()];
    let before = snapshot(&root);

    fake.lists.set(false);
    let found = held::checked_in(&one.main, &words, None);
    assert_eq!(found.len(), 1, "the record is found: it is kept in git's folder, which git said where it is");
    assert_eq!(found[0].moved, Some(Drift::Silent), "what stands of its Worktree is not known yet, and it is not told as moved");
    assert_eq!(found[0].found.held, held, "it is the record that was kept, with what git said when it stopped");
    assert_eq!(snapshot(&root), before, "looking at it made, wrote and took away nothing");

    fake.lists.set(true);
    let found = held::checked_in(&one.main, &words, None);
    assert_eq!((found.len(), found[0].moved), (1, None), "asked again once git answers, the Worktree stands as it was left");
    assert_eq!(snapshot(&root), before);
}

#[test]
fn a_retry_for_a_making_found_again_neither_goes_on_nor_says_it_moved_where_git_does_not_answer_and_says_it_where_git_does() {
    let odd = Odd::new("silent-resume");
    let root = root_of(&odd);
    let (one, _two) = trees(&root);
    let fake = Fake::of(&one);
    let _git = NoGit::says(&fake);
    let held = stopped_by_git(&one);
    held.store(&one.admin).expect("git's folder takes the record");
    let strict = held.leftover(&one.admin, &project_at(&one.main));
    let stop = Stop::default();
    let before = snapshot(&root);

    // Git does not answer: the Retry is told so, with the same Worktree, and nothing is made in its place, marked or removed.
    fake.lists.set(false);
    let said = resume(&strict, &stop).expect("a git that does not answer is an answer, and no absence").err().expect("nothing was gone on in");
    assert!(said.silent.as_deref().is_some_and(|words| words.contains("does not answer")), "git's own complaint is kept: {said:?}");
    assert_eq!(said.left.as_ref().map(|left| left.admin().to_path_buf()), Some(one.admin.clone()), "it is the same Worktree, still the one to go on in");
    assert_eq!(snapshot(&root), before, "nothing was made, written or taken away");
    assert_eq!(Held::read(&one.admin), Some(held.clone()), "and the record stands as it was kept");

    // Git answers and does not list the folder: now it is a Worktree that is not as it was left, and the Retry says that and makes nothing in its place, as it always did.
    fake.lists.set(true);
    fake.holds.set(false);
    let said = resume(&strict, &stop).expect("the Retry for a record that was found again always answers").err().expect("nothing was made");
    assert!(said.silent.is_none() && said.left.is_none() && !said.why.is_empty(), "{said:?}");
    assert_eq!(snapshot(&root), before);
}
