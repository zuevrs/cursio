//! What a held adapter would be started against now, as the timer of the window reads it: from memory, never from a disk (`os_exec::kept`).
//!
//! The look at the held adapters (`warm_watch::look_after_warm_adapters`) asks about once a second what each holder would be started against (`warm_watch::stamp_of`): the program of the agent and of its
//! adapter and the files of its sign-in are each looked at with a `stat`, in folders and in a home that may be on a share that is gone, where one `stat` is held for half a minute and more. So the timer
//! reads the number that was kept, which is at most a moment old, and the fresh one is asked on a thread of its own, one question at a time, and swapped in when it comes. A number that has not come
//! yet is none, and what reads it takes that as "no change": a holder is let go of when its number is not the one it was started with, and nobody having looked is no change.

use super::warm_watch::stamp_of;
use crate::os_exec::Kept;
use crate::sessions::Product;
use std::path::{Path, PathBuf};

/// What a number is asked of: the agent, the words of its program, the tools that a Thread is given, and the folder.
type Key = (Product, Vec<String>, String, PathBuf);

/// What the table asks, for each key that is due: the number now. It runs on the thread of the table, which may wait for a disk as long as it likes: the window never does.
#[cfg(not(test))]
fn ask(wanted: &[(Key, Option<u64>)]) -> Vec<Option<u64>> {
    wanted.iter().map(|((product, agent, tools, folder), _)| Some(stamp_of(*product, agent, tools, folder))).collect()
}

/// No window is told of a swap: the timer that reads these asks again by itself.
#[cfg(not(test))]
fn nobody() {}

#[cfg(not(test))]
static STAMPS: Kept<(), Key, u64> = Kept::new(ask, nobody);

/// The number that `stamp_of` gave last for this agent, this program, these tools and this folder, as the window last heard of it; none until the first question has come back. It never waits for a
/// disk: where the number is old or missing, a thread is started to ask for a fresh one (unless one is asking). A test that says nothing of a dead disk is given the number at once, as it always was.
pub(super) fn kept_stamp(product: Product, agent: &[String], tools: &str, folder: &Path) -> Option<u64> {
    #[cfg(test)]
    let Some(table) = stand_in::TABLE.with(std::cell::Cell::get) else { return Some(stamp_of(product, agent, tools, folder)) };
    #[cfg(not(test))]
    let table = &STAMPS;
    table.read(&(), &(product, agent.to_vec(), tools.to_string(), folder.to_path_buf()))
}

#[cfg(test)]
pub(crate) mod stand_in {
    //! What a test of a window says of the disk that the numbers are asked of: the one that holds each question for a while, as a share that is gone does, and then says a number.

    use super::*;
    use std::cell::Cell;
    use std::time::Duration;

    thread_local! {
        pub(super) static TABLE: Cell<Option<&'static Kept<(), Key, u64>>> = const { Cell::new(None) };
    }

    /// How long the stand-in disk holds a question before it answers.
    pub(crate) const HELD_FOR: Duration = Duration::from_secs(3);

    /// The number that the stand-in disk says in the end, for every key.
    pub(crate) const SAID: u64 = 1;

    fn slow(wanted: &[(Key, Option<u64>)]) -> Vec<Option<u64>> {
        std::thread::sleep(HELD_FOR);
        wanted.iter().map(|_| Some(SAID)).collect()
    }

    fn nobody() {}

    /// While this is held, the thread of the test reads the numbers from a table of its own whose disk holds each question for `HELD_FOR` and then says `SAID`.
    pub(crate) struct DeadDisk;

    impl DeadDisk {
        pub(crate) fn under_the_adapters() -> DeadDisk {
            let table: &'static Kept<(), Key, u64> = Box::leak(Box::new(Kept::new(slow, nobody)));
            TABLE.with(|held| held.set(Some(table)));
            DeadDisk
        }
    }

    impl Drop for DeadDisk {
        fn drop(&mut self) {
            TABLE.with(|held| held.set(None));
        }
    }
}
