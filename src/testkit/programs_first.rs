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
    fn what_is_put_first_is_before_the_program_that_the_computer_has_and_the_latest_is_before_the_earlier() {
        let (one, two) = (with(&["programs-first-twice"]), with(&["programs-first-twice"]));
        let found = crate::agents::find("programs-first-twice", &crate::agents::search_dirs()).unwrap();
        assert!(found.starts_with(two.folder()) && !found.starts_with(one.folder()), "{found:?}");
        let dirs = put_first(vec![PathBuf::from("/computer")]);
        assert_eq!(dirs, [two.folder().to_path_buf(), one.folder().to_path_buf(), PathBuf::from("/computer")]);
    }
}
