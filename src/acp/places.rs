//! The places that the turns of a computer's Threads take, so that no more than the person's `max_working_threads` of them work at once.
//!
//! A Thread is a program of its own (`cursio acp`), and many run side by side: those of a window, of a window that was closed, and of a computer that a
//! window reaches by ssh (each counts for the computer it runs on, because each reads the folder of that computer). They share nothing but the disk, so the
//! count is kept there: one file for each place, and a turn that begins takes the first place whose file it can lock (`os_socket::try_lock`, which belongs to
//! the open file). The system lets go of the lock when the program ends, however it ends, so a Thread that was killed or a computer that was restarted leaves
//! no place taken, and there is no number that a crash could leave wrong. The engine asks for a place when a turn is to begin (`engine/room.rs`), and a Thread that is started with its
//! first message asks as its program begins (`Places::for_a_launch`), so that it is counted while its agent comes up and not only once its first turn is on its way.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

use crate::os_socket::{self, Lock};

/// The most places there are, whatever the settings file says: a number that is a slip of the finger does not make a thousand files. What the
/// stepper of the settings goes to is far less than this.
pub(crate) const MOST: u32 = 64;

/// A place that a turn holds. It is let go of when this is dropped.
pub(crate) struct Place {
    _file: File,
}

impl Drop for Place {
    fn drop(&mut self) {
        // A place that is let go of is free for the next try at once, so the lock is let go of by name and not by the close of the file. Windows lets go of
        // a lock when its file is closed too, but when it does depends on what it has to spare; and a lock of a Unix is the open file's, kept for as long as
        // any copy of it is open: a program that another thread of the process starts has one until its `exec`, so a place that was closed was still held for
        // those milliseconds, and the turn that asked next was told that every place was taken by a turn that had ended.
        os_socket::unlock(&self._file);
    }
}

/// What asking for a place in a folder came to.
pub(crate) enum Asked {
    /// A place is taken: the turn may begin.
    Free(Place),
    /// As many turns hold a place as the limit allows, or more: a limit that was lowered since leaves the turns that hold a place to finish, and a Send now
    /// lets a turn in beyond the limit. `working` is how many hold one.
    Full { working: u32 },
    /// The folder cannot keep places (it is not written to, or the disk does not know locks): the limit cannot be kept, and no turn is held for it.
    Unkept,
}

/// Opens the file of the place `at` in `dir`, made if it is not there and `make` says so.
fn open(dir: &Path, at: u32, make: bool) -> std::io::Result<File> {
    OpenOptions::new().create(make).truncate(false).write(true).open(dir.join(format!("place-{at}.lock")))
}

/// Takes a place for a turn, if fewer than `limit` turns hold one. `beyond` is the person's word that the turn goes whatever the limit says (Send now): it
/// takes a place and is counted by the turns that ask after it, for as long as it works.
pub(crate) fn take(dir: &Path, limit: u32, beyond: bool) -> Asked {
    if std::fs::create_dir_all(dir).is_err() {
        return Asked::Unkept;
    }
    let limit = limit.clamp(1, MOST);
    // The first place that is free. Places are made as they are needed, so the ones that are there are the most that ever worked at once.
    let mut mine = None;
    for at in 0..MOST {
        let Ok(file) = open(dir, at, true) else {
            return Asked::Unkept;
        };
        match os_socket::try_lock(&file) {
            Lock::Taken => {
                mine = Some((at, file));
                break;
            }
            Lock::Busy => {}
            Lock::Unknown => return Asked::Unkept,
        }
    }
    let Some((at, file)) = mine else {
        return Asked::Full { working: MOST };
    };
    // How many others hold a place, in all the places there are and not in the first few: the turns that a lowered limit left, and the ones that were let
    // in beyond it, are at work too. A place that nobody holds is let go of again at once.
    let mut working = 0;
    for other in (0..MOST).filter(|other| *other != at) {
        let Ok(held) = open(dir, other, false) else {
            break;
        };
        match os_socket::try_lock(&held) {
            Lock::Busy => working += 1,
            Lock::Taken => os_socket::unlock(&held),
            _ => {}
        }
    }
    if beyond || working < limit {
        return Asked::Free(Place { _file: file });
    }
    // Too many already: the place that was taken is let go of.
    drop(Place { _file: file });
    Asked::Full { working }
}

/// How many turns hold a place in `dir` now: none are held where the folder is not there. A place that nobody holds is locked for a moment, to be looked at, and let go of again; nothing is
/// taken. None where the system cannot say (a disk that does not know locks).
pub(crate) fn held_in(dir: &Path) -> Option<u32> {
    let mut working = 0;
    for at in 0..MOST {
        // Places are made in order as they are needed, so the first that is not there is the end of them.
        let Ok(file) = open(dir, at, false) else { break };
        match os_socket::try_lock(&file) {
            Lock::Busy => working += 1,
            Lock::Taken => os_socket::unlock(&file),
            Lock::Unknown => return None,
        }
    }
    Some(working)
}

/// `held_in` the places of this computer.
pub(crate) fn held_here() -> Option<u32> {
    held_in(&crate::config::data_dir().join("places"))
}

/// Too many Threads work: how many do, and how many the limit lets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Full {
    pub(crate) working: u32,
    pub(crate) limit: u32,
}

/// Where the places are, and how many turns the person allows at once. The limit is asked each time a turn is to begin, so that one that was set or lifted
/// in the settings holds for the next turn of every Thread that runs, and no Thread has to be told.
pub(crate) struct Places {
    dir: PathBuf,
    limit: Box<dyn Fn() -> Option<u32> + Send>,
}

impl Places {
    /// The places of this computer, with the limit that its settings file says (`Config::max_working_threads`).
    pub(crate) fn of_this_computer() -> Places {
        Places::new(crate::config::data_dir().join("places"), || crate::config::Config::load().0.max_working_threads())
    }

    /// The places in `dir`, as many turns as `limit` says each time it is asked; none says that nothing is limited.
    pub(crate) fn new(dir: PathBuf, limit: impl Fn() -> Option<u32> + Send + 'static) -> Places {
        Places { dir, limit: Box::new(limit) }
    }

    /// Asks for a place for a turn that is to begin. `beyond` is the person's word that it goes whatever the limit says (Send now). `Ok(None)` is a turn that
    /// needs no place: nothing is limited, or the folder cannot keep them.
    pub(crate) fn ask(&self, beyond: bool) -> Result<Option<Place>, Full> {
        let Some(limit) = (self.limit)() else {
            return Ok(None);
        };
        match take(&self.dir, limit, beyond) {
            Asked::Free(place) => Ok(Some(place)),
            Asked::Unkept => Ok(None),
            Asked::Full { working } => Err(Full { working, limit }),
        }
    }

    /// The place of a Thread that is started with its first message, asked for as its program begins (`cli::launch_place`). The message is the work, so the Thread is at work from
    /// then, though its first turn waits for the adapter to be put in place, the agent to start and a session to open, which takes seconds and where an adapter is fetched minutes: a
    /// computer that is asked in that time how many Threads work counts it, as it counts a Thread that is in its turn (`held_in`), and a start that is judged against the limit meanwhile
    /// finds the place held. The Thread takes no second one when its turn begins (`Engine::begins_in`). `None` is a Thread that holds nothing now: nothing is limited, the folder cannot keep
    /// places, or every place is held, which is no reason to stop the Thread; its first turn asks again where the engine begins and waits for room as any other does.
    pub(crate) fn for_a_launch(&self) -> Option<Place> {
        self.ask(false).ok().flatten()
    }
}

// A place that is let go of is free for the next turn at once, whoever forks meanwhile.
#[cfg(test)]
mod fork_tests;
#[cfg(test)]
mod held_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    /// `count` turns that hold a place, as `limit` lets them in, until the list is dropped (one dropped is one that stopped).
    fn held(dir: &Path, limit: u32, count: usize) -> Vec<Place> {
        (0..count)
            .map(|_| match take(dir, limit, false) {
                Asked::Free(place) => place,
                _ => panic!("a place was free"),
            })
            .collect()
    }

    fn working_of(asked: Asked) -> Option<u32> {
        match asked {
            Asked::Full { working } => Some(working),
            _ => None,
        }
    }

    #[test]
    fn a_place_is_taken_by_one_and_full_for_the_next_and_free_when_its_holder_lets_go() {
        let scratch = Scratch::new("places-take");
        let dir = scratch.create().to_path_buf();
        let mut two = held(&dir, 2, 2);
        assert_eq!(working_of(take(&dir, 2, false)), Some(2), "both places are held");
        // One of the two stops: one turn is let in, and the next finds both held again.
        drop(two.pop());
        let again = take(&dir, 2, false);
        assert!(matches!(again, Asked::Free(_)));
        assert_eq!(working_of(take(&dir, 2, false)), Some(2));
        drop(again);
        drop(two);
        assert!(matches!(take(&dir, 2, false), Asked::Free(_)), "with nothing held a place is free");
    }

    #[test]
    fn a_raised_limit_gives_a_place_at_once_and_a_lowered_one_counts_the_turns_that_hold_a_place_beyond_it() {
        let scratch = Scratch::new("places-limit");
        let dir = scratch.create().to_path_buf();
        let mut four = held(&dir, 4, 4);
        // Lowered to two: nothing is free, and the turns that were let in before are counted, not forgotten.
        assert_eq!(working_of(take(&dir, 2, false)), Some(4));
        assert_eq!(working_of(take(&dir, 1, false)), Some(4));
        // The first two stop: the other two still work, so two is still the number that work, and nothing is let in.
        drop(four.drain(..2).collect::<Vec<_>>());
        assert_eq!(working_of(take(&dir, 2, false)), Some(2), "a place that is free in the first two is no room while the others work");
        // Raised: there is room for one more.
        assert!(matches!(take(&dir, 3, false), Asked::Free(_)));
        drop(four);
    }

    #[test]
    fn a_turn_that_goes_beyond_the_limit_takes_a_place_that_the_others_count() {
        let scratch = Scratch::new("places-beyond");
        let dir = scratch.create().to_path_buf();
        let places = Places::new(dir.clone(), || Some(1));
        let first = places.ask(false).unwrap();
        assert!(first.is_some());
        assert_eq!(places.ask(false).err(), Some(Full { working: 1, limit: 1 }), "the one place is held");
        let beyond = places.ask(true).unwrap();
        assert!(beyond.is_some(), "the person's word goes over the limit");
        assert_eq!(places.ask(false).err(), Some(Full { working: 2, limit: 1 }), "and it is counted for as long as it works");
        // The turn that held the place of the limit stops: the one that went beyond is still at work, and still counts.
        drop(first);
        assert_eq!(places.ask(false).err(), Some(Full { working: 1, limit: 1 }));
        drop(beyond);
        assert!(places.ask(false).unwrap().is_some());
    }

    #[test]
    fn no_limit_asks_nothing_of_the_disk_and_a_folder_that_cannot_keep_places_holds_nobody() {
        let scratch = Scratch::new("places-off");
        let dir = scratch.create().join("never-made");
        let off = Places::new(dir.clone(), || None);
        assert!(off.ask(false).unwrap().is_none());
        assert!(!dir.exists(), "a limit that is off writes nothing");
        // A folder that cannot be made (its parent is a file) keeps no places: the limit is not kept, and a turn is never held for it.
        let file = scratch.create().join("a-file");
        std::fs::write(&file, "x").unwrap();
        let unkept = Places::new(file.join("places"), || Some(1));
        assert!(unkept.ask(false).unwrap().is_none());
        assert!(unkept.ask(false).unwrap().is_none());
    }

    #[test]
    fn a_launch_takes_one_place_that_the_others_count_and_none_where_every_place_is_held() {
        let scratch = Scratch::new("places-launch");
        let dir = scratch.create().to_path_buf();
        let places = Places::new(dir.clone(), || Some(2));
        let first = places.for_a_launch();
        assert!(first.is_some());
        assert_eq!(held_in(&dir), Some(1), "counted from the moment it is taken, as a turn is");
        let second = places.for_a_launch();
        assert!(second.is_some());
        assert_eq!(held_in(&dir), Some(2));
        // Every place is held: the launch takes none, which is no harm to the Thread, and it is not counted for one that it did not take.
        assert!(places.for_a_launch().is_none());
        assert_eq!(held_in(&dir), Some(2));
        assert_eq!(places.ask(false).err(), Some(Full { working: 2, limit: 2 }));
        // One of the two stops: the place is free for the next launch at once.
        drop(first);
        assert_eq!(held_in(&dir), Some(1));
        assert!(places.for_a_launch().is_some());
        drop(second);
        assert_eq!(held_in(&dir), Some(0));
    }

    #[test]
    fn a_launch_asks_nothing_of_a_disk_that_is_not_limited_or_cannot_keep_places() {
        let scratch = Scratch::new("places-launch-off");
        let dir = scratch.create().join("never-made");
        assert!(Places::new(dir.clone(), || None).for_a_launch().is_none());
        assert!(!dir.exists(), "a limit that is off writes nothing");
        let file = scratch.create().join("a-file");
        std::fs::write(&file, "x").unwrap();
        assert!(Places::new(file.join("places"), || Some(1)).for_a_launch().is_none(), "a folder that cannot keep places holds no launch");
    }
}
