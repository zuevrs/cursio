//! How many times the end of a warm turn asks git, in the store of a folder that is no repository (the shadow store). The test of five thousand files in
//! `tests.rs` pins that turn by the clock, which is true of a quiet machine and not of one where a start of git is a quarter of a second to several seconds (a
//! program that looks at each program that starts): a turn that asks git ten times is not slower there for the folder, it is slower for the starts. What the turn asks
//! is counted instead, and a count is the same on every machine: it must be no more than it is, and it must not grow with the folder (a git for each file, or for
//! each hundred of them, is what a folder of five thousand files would be made late by).

use super::*;
use std::cell::RefCell;

thread_local! {
    /// What git was asked on this thread (each test has a thread of its own): the arguments of each start, in order.
    static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// What `Git::command` tells for each git that it makes ready to start.
pub(super) fn note(args: &[&str]) {
    ASKED.with(|asked| asked.borrow_mut().push(args.join(" ")));
}

/// What git was asked while `work` ran, and what `work` came to.
fn counted<T>(work: impl FnOnce() -> T) -> (Vec<String>, T) {
    ASKED.with(|asked| asked.borrow_mut().clear());
    let done = work();
    (ASKED.with(|asked| std::mem::take(&mut *asked.borrow_mut())), done)
}

/// The most that the end of a warm turn asks git. It is what it asks today: whether the folder is a repository, the checkpoints of the scope, two lists of the files (the
/// ones that the store keeps and now ignores, and the files of the folder), the add, the tree, the commit and the ref. A change that asks fewer lowers this number.
const MOST_ASKS: usize = 8;

/// A folder of `files` small files, in a folder of its own that goes when the test is done. It is no repository. None where there is no git.
struct Folder {
    base: PathBuf,
    dir: PathBuf,
}

impl Folder {
    fn of(name: &str, files: usize) -> Option<Folder> {
        static MADE: AtomicU32 = AtomicU32::new(0);
        if crate::disk::git().is_none() {
            println!("SKIPPED: git is not here");
            return None;
        }
        let base = std::env::temp_dir().join(format!("cursio-warm-calls-{name}-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("work")).unwrap();
        let base = crate::os_fs::canonical(&base).unwrap();
        let dir = base.join("work");
        for n in 0..files {
            let path = dir.join(format!("d{:02}/f{n:03}.txt", n % 10));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, format!("file {n}\n")).unwrap();
        }
        Some(Folder { base, dir })
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// What the end of a turn asks git when the start of it was kept (the first start makes the store; the end is the warm one) and the agent changed three
/// files and made one: each ask, as its arguments.
fn asked_at_the_end(folder: &Folder) -> Vec<String> {
    // The code gives each git a minute. A PC that looks at each file git reads or writes (an antivirus), with the other tests of the module asking git beside this one, needs
    // more for the first add of a folder: the test would then fail for the PC and not for the turn, and the number of the asks is what it is about, so it waits ten minutes.
    let limits = Limits { timeout: Duration::from_secs(600), ..Limits::default() };
    on_turn_start_with("s", &folder.dir, &limits).unwrap().unwrap();
    for n in 0..3 {
        std::fs::write(folder.dir.join(format!("d{n:02}/f{n:03}.txt")), "edited by the agent\n").unwrap();
    }
    std::fs::write(folder.dir.join("made_by_the_agent.txt"), "new\n").unwrap();
    let (asked, end) = counted(|| on_turn_end_with("s", &folder.dir, &limits));
    end.unwrap().unwrap();
    asked
}

/// The command that an ask is of: the first word of its arguments, but for the `-c name=value` pairs that may come before it.
fn command_of(ask: &str) -> &str {
    let mut rest = ask;
    while let Some(after) = rest.strip_prefix("-c ") {
        rest = after.split_once(' ').map_or("", |(_, tail)| tail);
    }
    rest.split(' ').next().unwrap_or("")
}

/// How many of the asks are of `command` (`add`, `write-tree`).
fn asks_of(asked: &[String], command: &str) -> usize {
    asked.iter().filter(|ask| command_of(ask) == command).count()
}

/// The files of the big folder: five thousand, as in the test of the clock. On Windows fifty: the first turn there adds every file at once, and a PC that looks at each file it
/// reads or writes (an antivirus) needs forty seconds for five thousand alone and minutes for them when other tests ask git beside it. Fifty still shows a git for each file,
/// and the ceiling of the asks shows any one more.
const BIG: usize = if cfg!(windows) { 50 } else { 5_000 };

#[test]
fn the_end_of_a_warm_turn_asks_git_no_more_than_it_does_and_as_often_for_a_big_folder_as_for_a_small_one() {
    let (Some(small), Some(big)) = (Folder::of("eight", 8), Folder::of("big", BIG)) else { return };
    let (few, many) = (asked_at_the_end(&small), asked_at_the_end(&big));
    println!("the end of a warm turn asked git {} times for 8 files and {} times for {BIG}: {many:?}", few.len(), many.len());
    assert!(many.len() <= MOST_ASKS, "the end of a warm turn asks git {} times, and no more than {MOST_ASKS} is meant: {many:?}", many.len());
    assert_eq!(many.len(), few.len(), "the asks do not grow with the files: {few:?} for eight, {many:?} for {BIG}");
    for asked in [&few, &many] {
        assert_eq!(asks_of(asked, "add"), 1, "one add for the whole folder, and none for each file: {asked:?}");
        assert_eq!(asks_of(asked, "write-tree"), 1, "one tree: {asked:?}");
        assert_eq!(asks_of(asked, "commit-tree"), 1, "one commit: {asked:?}");
    }
}
