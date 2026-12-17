//! What the tests of the evidence stand on, again and again: a task that was started in a Worktree, a repository to be that Worktree, and stand-ins for the doors. No agent is started, no model is
//! asked and no account is read: the Worktree is a scratch repository that git itself made.

use super::*;
use crate::assistant_tasks::fakes::commit_repo;
use crate::assistant_tasks::fixtures::{draft, empty_book};
use crate::assistant_tasks::limits::Limits;
use crate::assistant_tasks::record::{Access, Child};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// A task that changes files and has been started: a Worktree at `path` made from `commit`, and a Thread of its own. Its folder is the project's, so what the Worktree holds is the task's.
pub(super) fn started(press: &str, path: &Path, commit: &str) -> Operation {
    let mut book = empty_book();
    let id = book.propose(draft(press), &Limits::default(), 5).unwrap().id;
    let mut task = book.get(&id).unwrap().clone();
    task.access = Access::Edit;
    let here = path.display().to_string();
    task.place = Some(Place { name: format!("wt-{press}"), branch: format!("task/{press}"), path: here.clone(), cwd: here, from: "main".into(), commit: commit.into() });
    task.child = Some(Child { native: format!("thread-{press}"), started: 6 });
    task
}

/// Runs git in `root` with none of the settings of whoever runs the tests, and says what it printed.
pub(super) fn git(root: &Path, args: &[&str]) -> String {
    let program = crate::disk::git().expect("git is here");
    let mut command = std::process::Command::new(program);
    command.current_dir(root).args(["-c", "user.name=test", "-c", "user.email=test@example.com"]).args(args);
    crate::testkit::git::hermetic(&mut command);
    let out = command.output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Writes a file of the Worktree, with the folders that lead to it.
pub(super) fn write(root: &Path, name: &str, text: &str) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A repository to be a Worktree: `README.md`, `src/lib.rs` and `tests/one.rs`, committed, and the commit they are in.
pub(super) struct Tree {
    pub root: PathBuf,
    pub base: String,
}

/// A new repository, or none where git is not here (the test then says it was skipped).
pub(super) fn tree(tag: &str) -> Option<Tree> {
    let root = crate::testkit::scratch::fresh(&format!("evidence-{tag}"));
    if !commit_repo(&root) {
        println!("SKIPPED: git is not here");
        return None;
    }
    // What is read of this repository goes through the program's own git, which reads the person's settings: names that they keep out of every repository must not hide a file of these tests.
    git(&root, &["config", "core.excludesFile", crate::os_paths::null_device()]);
    write(&root, "src/lib.rs", "pub fn one() -> u32 {\n    1\n}\n");
    write(&root, "tests/one.rs", "#[test]\nfn one() {\n    assert_eq!(1, 1);\n}\n");
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "files"]);
    let base = git(&root, &["rev-parse", "HEAD"]);
    Some(Tree { root, base })
}

/// A door of the allowances that says yes, and counts how often it was asked.
#[derive(Default)]
pub(super) struct Open {
    pub asked: AtomicUsize,
}

impl Reach for Open {
    fn still(&self, _task: &Operation) -> Result<(), String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// A door of the allowances that says what it was told to say, and counts how often it was asked.
pub(super) struct Switch {
    pub allowed: AtomicBool,
    pub asked: AtomicUsize,
}

impl Switch {
    pub fn new(allowed: bool) -> Switch {
        Switch { allowed: AtomicBool::new(allowed), asked: AtomicUsize::new(0) }
    }
}

impl Reach for Switch {
    fn still(&self, _task: &Operation) -> Result<(), String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if self.allowed.load(Ordering::SeqCst) { Ok(()) } else { Err("the folder is not one that was allowed".to_string()) }
    }
}

/// A witness that gives what it was given and counts how often it was asked: what a test of the rules stands on where no repository is wanted.
pub(super) struct Canned {
    pub gives: Result<Found, Why>,
    pub asked: AtomicUsize,
}

impl Canned {
    pub fn new(gives: Result<Found, Why>) -> Canned {
        Canned { gives, asked: AtomicUsize::new(0) }
    }
}

impl Witness for Canned {
    fn look(&self, _place: &Place) -> Result<Found, Why> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.gives.clone()
    }
}
