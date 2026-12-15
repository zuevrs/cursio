//! Stand-in programs that a test puts first among the folders that programs are looked for in (`agents::search_dirs`), for that test alone. A page that
//! tells which agents are here reads them from the computer that runs the test, so it drew another page where an agent was and where none was (a card of
//! Claude Code is here when `npx` is, and a computer with no Node has none). A test that is about the page, and not about the computer, says its own.
//!
//! The PATH of the process is not touched: it is the process's and every test that runs beside this one reads it, and a program that is found from it
//! would be found by all of them. What is put first here is kept by the thread of the test, which is the thread that the window of a test is drawn on.
//! The programs do nothing (they end at once with no output) and are never an agent; they are there to be found.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

thread_local! {
    /// The folders of the stand-ins that this thread has put first, the latest first.
    static FIRST: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    /// How many times this thread has asked for the folders that programs are looked for in (`put_first` is where each of those asks passes).
    static ASKED: Cell<usize> = const { Cell::new(0) };
    /// How many of the holds of `alone` this thread has now.
    static ALONE: Cell<usize> = const { Cell::new(0) };
}

/// How many times the lookups of this thread have asked for the folders that programs are looked for in (`agents::search_dirs` and `search_dirs_within`). On a computer that is not a test's
/// each ask is a walk of every folder of the PATH, which a folder on a share that is gone holds for half a minute: a test of a thread that must not wait for one reads this before and after,
/// and the asks of other threads do not count.
pub fn asked_by_this_thread() -> usize {
    ASKED.with(Cell::get)
}

/// The stand-ins of one test: while it is held they are found first, and when it is dropped they are no longer found.
pub struct First {
    folder: PathBuf,
}

impl First {
    /// The folder that holds the stand-ins.
    pub fn folder(&self) -> &Path {
        &self.folder
    }
}

impl Drop for First {
    fn drop(&mut self) {
        FIRST.with(|first| first.borrow_mut().retain(|folder| *folder != self.folder));
    }
}

/// A folder of its own with a program of each of these names (`npx`), found before the programs of the computer by the lookups of the test's thread.
pub fn with(names: &[&str]) -> First {
    let folder = crate::testkit::scratch::fresh("programs-first");
    for name in names {
        stand_in(&folder, name);
    }
    FIRST.with(|first| first.borrow_mut().insert(0, folder.clone()));
    First { folder }
}

/// A program called `name` that can be run and does nothing: a Unix runs a script of one line, and a Windows a batch file, which is what its lookup takes
/// for a program (`os_exec::program_names`: a file with no ending is not one there).
fn stand_in(folder: &Path, name: &str) {
    #[cfg(unix)]
    crate::testkit::stage::executable(&folder.join(name), "#!/bin/sh\nexit 0\n");
    #[cfg(windows)]
    std::fs::write(folder.join(format!("{name}.cmd")), "@exit /b 0\r\n").unwrap();
}

/// A test of a window that looks for programs in a folder of its own and in no other: while it is held, `agents::search_dirs` is that folder (and the stand-ins that the test puts first)
/// and nothing of the computer. A window asks where the programs of its agents are when it draws, and where a window has no table that is kept (a test has none) each ask is a
/// look in every folder of the PATH for the name with each of the endings of `PATHEXT`: on a Windows PC that is twelve opens of a file for each folder and each name, and the two tests that
/// never ended made ten to forty thousand calls to the file system each second (`lit_rows_walk`, `files_door_one_row_tests`). A test that is about the
/// window and not about the computer's programs holds this, so that no draw of it reads a disk for them, and that the computer has `claude` on its PATH is not what it draws.
pub struct Alone {
    first: First,
}

impl Alone {
    /// The folder that it looks in, with nothing in it unless the test puts stand-ins there.
    pub fn folder(&self) -> &Path {
        self.first.folder()
    }
}

impl Drop for Alone {
    fn drop(&mut self) {
        ALONE.with(|held| held.set(held.get().saturating_sub(1)));
    }
}

/// See `Alone`.
pub fn alone() -> Alone {
    let first = with(&[]);
    ALONE.with(|held| held.set(held.get() + 1));
    Alone { first }
}

/// The folders that a lookup of this thread is to be made in where the thread holds `alone`: the stand-ins and no other. None where it does not, and the lookup is as it always was.
pub fn only_these() -> Option<Vec<PathBuf>> {
    ALONE.with(|held| held.get() > 0).then(|| FIRST.with(|first| first.borrow().clone()))
}

/// How many times this thread has asked where a program is of the table that a window keeps (`agents::kept_programs`): a test of a window at rest reads this before and after a quiet while,
/// since the app answers each ask from memory and a test, which keeps no table, answers it with a look at the folders.
pub fn kept_asks_by_this_thread() -> usize {
    crate::agents::kept_programs::reads_here()
}

/// `dirs` with the folders that this thread has put first before them. What `agents::search_dirs` hands out in a test.
pub fn put_first(dirs: Vec<PathBuf>) -> Vec<PathBuf> {
    ASKED.with(|asked| asked.set(asked.get() + 1));
    FIRST.with(|first| {
        let mut all = first.borrow().clone();
        all.extend(dirs);
        all
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_a_test_put_first_is_found_by_the_lookup_of_its_thread_until_it_lets_go() {
        let name = "programs-first-only-here";
        assert!(crate::agents::find(name, &crate::agents::search_dirs()).is_none(), "no computer has it");
        let first = with(&[name]);
        let found = crate::agents::find(name, &crate::agents::search_dirs()).expect("it is found");
        assert!(found.starts_with(first.folder()), "{found:?}");
        assert!(crate::agents::installed(&[name], &crate::agents::search_dirs()).contains(name));
        let seen_by_another_thread = std::thread::spawn(move || crate::agents::find(name, &crate::agents::search_dirs())).join().unwrap();
        assert!(seen_by_another_thread.is_none(), "a test beside this one does not find it");
        drop(first);
        assert!(crate::agents::find(name, &crate::agents::search_dirs()).is_none(), "and when it lets go it is not found any more");
    }

    #[test]
    fn a_test_that_looks_alone_is_given_its_own_folder_and_none_of_the_computers_until_it_lets_go() {
        let alone = alone();
        let own = vec![alone.folder().to_path_buf()];
        assert_eq!(crate::agents::search_dirs(), own, "its own folder, and no other");
        assert_eq!(crate::agents::search_dirs_within(), own, "the same for what the thread that draws asks");
        let name = "programs-first-alone-and-first";
        let first = with(&[name]);
        assert_eq!(crate::agents::search_dirs(), [first.folder().to_path_buf(), alone.folder().to_path_buf()], "what it puts first is before its own folder, and still no folder of the computer's");
        assert!(crate::agents::find(name, &crate::agents::search_dirs()).is_some_and(|found| found.starts_with(first.folder())));
        drop(first);
        assert!(crate::agents::find(name, &crate::agents::search_dirs()).is_none());
        drop(alone);
        let after = crate::agents::search_dirs();
        assert!(!after.is_empty() && !after.contains(&own[0]), "and when it lets go the folders of the computer are looked in again, and its own is not one of them: {after:?}");
    }

    #[test]
    fn two_holds_of_alone_end_with_the_last_and_the_thread_beside_is_not_held_by_either() {
        let (one, two) = (alone(), alone());
        assert_eq!(only_these(), Some(vec![two.folder().to_path_buf(), one.folder().to_path_buf()]));
        drop(one);
        assert!(only_these().is_some(), "the second still holds");
        let beside = std::thread::spawn(only_these).join().unwrap();
        assert_eq!(beside, None, "a test beside this one looks in the folders of the computer");
        drop(two);
        assert_eq!(only_these(), None);
    }

    #[test]
    fn what_is_put_first_is_before_the_program_that_the_computer_has_and_the_latest_is_before_the_earlier() {
        let (one, two) = (with(&["programs-first-twice"]), with(&["programs-first-twice"]));
        let found = crate::agents::find("programs-first-twice", &crate::agents::search_dirs()).unwrap();
        assert!(found.starts_with(two.folder()) && !found.starts_with(one.folder()), "{found:?}");
        let dirs = put_first(vec![PathBuf::from("/computer")]);
        assert_eq!(dirs, [two.folder().to_path_buf(), one.folder().to_path_buf(), PathBuf::from("/computer")]);
    }
}
