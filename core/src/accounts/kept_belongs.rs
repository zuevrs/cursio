//! Whether a folder is in a project that has an account of its own, as the thread that draws the window reads it: from memory, never from the project's disk (`os_exec::kept`).
//!
//! The timers of the window ask which account a Thread works on at every tick (the look at a held adapter, the plan of a Thread that goes on by itself), and the answer for a project reads the project's
//! repository for its copies (`projects::belongs_to`), which holds whoever asks for as long as a disk that is gone takes. So the window reads what was answered last, and the fresh answer is asked on a thread of
//! its own and swapped in when it comes. A project that has not answered counts as not holding the folder, as it did when the read was bounded to a moment (`project_account_within`): the account in use is the
//! answer until the disk's own comes in.

use crate::os_exec::Kept;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A project's folder, and the folder that is asked about.
type Pair = (PathBuf, PathBuf);

/// What the table asks, for each pair that is due: whether the folder belongs to the project, asked of the project's disk for `within` at the most, and none for a project that did not answer in time (what
/// is kept for it stays).
pub(super) fn ask_with(wanted: &[(Pair, Option<bool>)], within: Duration, belongs: fn(&Path, &Path) -> bool) -> Vec<Option<bool>> {
    wanted
        .iter()
        .map(|((project, folder), _)| {
            let folder = folder.clone();
            crate::os_exec::asked_of_dirs(std::slice::from_ref(project), within, move |project| belongs(project, &folder)).into_iter().next().flatten()
        })
        .collect()
}

#[cfg(not(any(test, test_support)))]
fn ask(wanted: &[(Pair, Option<bool>)]) -> Vec<Option<bool>> {
    ask_with(wanted, crate::os_exec::dirs_within(), crate::projects::belongs_to)
}

/// The window is asked to repaint where an answer changed.
#[cfg(not(any(test, test_support)))]
static BELONGS: Kept<(), Pair, bool> = Kept::new(ask, crate::os_exec::tell_windows);

/// Whether `folder` is in each of `projects` or in a copy of it, as the window last heard of it. The pairs that nobody has asked about are asked now, together, and waited for for a moment at the most in all,
/// once (`Kept::read_or_first`); one that is not known after that is no (the account in use is the one it works on), and the answer comes in when the project's disk gives it.
pub(super) fn kept_belongs(projects: &[PathBuf], folder: &Path) -> Vec<bool> {
    #[cfg(any(test, test_support))]
    let Some((table, within)) = stand_in::TABLE.with(std::cell::Cell::get) else {
        return projects.iter().map(|project| crate::projects::belongs_to(project, folder)).collect();
    };
    #[cfg(not(any(test, test_support)))]
    let (table, within) = (&BELONGS, crate::os_exec::dirs_within());
    let pairs: Vec<Pair> = projects.iter().map(|project| (project.clone(), folder.to_path_buf())).collect();
    table.read_or_first(&(), &pairs, within).into_iter().map(|held| held.unwrap_or(false)).collect()
}

#[cfg(any(test, test_support))]
pub mod stand_in {
    //! What a test says of the disk of a project: the one that holds each question for a while, as a disk that is gone does, and then says that the folder is in it.

    use super::*;
    use std::cell::Cell;

    /// The table that a test reads from and how long its first look waits.
    type Stand = (&'static Kept<(), Pair, bool>, Duration);

    thread_local! {
        pub(super) static TABLE: Cell<Option<Stand>> = const { Cell::new(None) };
    }

    /// How long the stand-in disk holds a question before it answers.
    pub const HELD_FOR: Duration = Duration::from_secs(3);

    fn slow(wanted: &[(Pair, Option<bool>)]) -> Vec<Option<bool>> {
        std::thread::sleep(HELD_FOR);
        wanted.iter().map(|_| Some(true)).collect()
    }

    /// While this is held, the thread of the test reads whether a folder is in a project from a table of its own, whose disk holds each question for `HELD_FOR` and then says yes. The first look at
    /// a pair waits for a tenth of a second, a moment that is far less than the disk holds it for.
    pub struct DeadDisk;

    impl DeadDisk {
        pub fn of_the_projects() -> DeadDisk {
            let table: &'static Kept<(), Pair, bool> = Box::leak(Box::new(Kept::new(slow, || {})));
            TABLE.with(|held| held.set(Some((table, Duration::from_millis(100)))));
            DeadDisk
        }
    }

    impl Drop for DeadDisk {
        fn drop(&mut self) {
            TABLE.with(|held| held.set(None));
        }
    }
}
