//! The views that a person keeps for the Board (`view_filter`): a name for a choice of projects, Computers, agents and lanes, so that the same reading of the Board is one action away the next
//! morning. A person saves the view that stands, renames a kept one, deletes it, and recalls it; a set is kept in a file of its own beside the layout of the Computer whose Board it is.
//!
//! What a set holds is what was chosen (a folder, a name of an agent, a lane), never a card: a project that was closed since, or an agent that is not on the Board any more, is
//! not there to choose, and a recall brings back what is there and says what it could not (`recall`), so that a kept view never hides a card for a thing that is gone and never
//! fails because of it. What is decided here is data in and data out, so that a test makes the sets up; the file is read hard and written whole.
//!
//! Every window of the Board that is open has read the file once, and any of them may keep, rename or delete a view while another does the same. So a change is never the list that a window
//! holds written over the file: it is said by the name of the view (`Change`) and made in the file as it is at that moment, under a lock, with the list of the window made again from what
//! the file has after (`change_file`). A view that one window kept is not taken away by another, and a view that one window deleted is not brought back by another.

use super::view_filter::{Facet, Known, Lane, View, project_names, said};
use crate::atomic_file;
use crate::os_socket::{self, Lock};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The most views that are kept; a new name past it is not kept, and the list says so.
pub(super) const MOST: usize = 12;

/// The most values of one kind that a kept view holds.
const MOST_VALUES: usize = 64;

/// How long a file of views may be and still be read: what a hand or a crash made of it past this is not read, and is kept beside as it is (`atomic_file::keep_what_cannot_be_read`).
const MOST_BYTES: u64 = 256 * 1024;

/// How long a change waits for the change of another window to end. A change reads and writes a file of a few lines, so this is long for it; a file that is held for longer is not changed.
const TURN_WAIT: Duration = Duration::from_millis(400);

/// One kept view: its name and its choices, each by the text that `view_filter::Facts` holds (a folder is its path, an agent its name, a lane its key).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Saved {
    pub(super) name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) projects: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) computers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) agents: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) lanes: Vec<String>,
}

impl Saved {
    /// `view` kept under `name` (which is as the caller cleaned it).
    pub(super) fn of(name: &str, view: &View) -> Saved {
        Saved {
            name: name.to_string(),
            projects: view.projects.clone(),
            computers: view.computers.clone(),
            agents: view.agents.clone(),
            lanes: view.lanes.iter().map(|lane| lane.key().to_string()).collect(),
        }
    }

    /// The choices of the set, whatever the Board has: a lane that this version does not know is let go of.
    pub(super) fn view(&self) -> View {
        View {
            projects: self.projects.clone(),
            computers: self.computers.clone(),
            agents: self.agents.clone(),
            lanes: self.lanes.iter().filter_map(|key| Lane::from_key(key)).collect(),
        }
    }

    /// How many choices the set holds.
    pub(super) fn count(&self) -> usize {
        self.view().count()
    }
}

/// The views that are kept, in the order they were made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Views {
    #[serde(default)]
    pub(super) sets: Vec<Saved>,
}

/// Whether two names are one view: the list does not tell `Review` from `review`, nor a name from the same letters written the other way (`fold::lower`, as the sections of the list at the side).
fn same(a: &str, b: &str) -> bool {
    crate::fold::lower(a) == crate::fold::lower(b)
}

/// What a name that was typed becomes: one line of the most letters a section's name has (`list_memory::clean`). None for a name that has nothing left.
pub(super) fn clean(typed: &str) -> Option<String> {
    crate::list_memory::clean(typed)
}

/// What a recall of a kept view brings back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Recalled {
    /// The view to show: the choices of the set that the Board has something for.
    pub(super) view: View,
    /// The choices that the Board has nothing for now, as the Board says them (a project is its folder's name, and the last two parts of its path where a project of the Board ends the same): a
    /// project that was closed, an agent or a Computer that is not on the Board.
    pub(super) gone: Vec<String>,
}

/// The set against the Board as it is: what it can still choose, and what it cannot. A project is chosen by its whole folder, so a folder of the same name somewhere else is another project and
/// is not brought back for it; what is said of a project that is gone counts the projects that the Board has, so that the words never point at the one that is there.
pub(super) fn recall(set: &Saved, known: &Known) -> Recalled {
    let wanted = set.view();
    let gone = wanted.gone(known);
    let mut keys: Vec<String> = known.projects.iter().map(|value| value.key.clone()).collect();
    let on_board = keys.len();
    keys.extend(gone.iter().filter(|(facet, _)| matches!(facet, Facet::Project)).map(|(_, key)| key.clone()));
    let mut names = project_names(&keys).into_iter().skip(on_board);
    let gone = gone
        .into_iter()
        .map(|(facet, key)| match facet {
            Facet::Project => names.next().unwrap_or(key),
            _ => said(facet, &key),
        })
        .collect();
    Recalled { view: wanted.effective(known), gone }
}

impl Views {
    /// The name a view is given until the person says another: `base`, then `base 2`, `base 3` ... the first that no view has.
    pub(super) fn fresh_name(&self, base: &str) -> String {
        let mut name = base.to_string();
        let mut n = 2;
        while self.sets.iter().any(|have| same(&have.name, &name)) {
            name = format!("{base} {n}");
            n += 1;
        }
        name
    }

    /// Where the view called `typed` is, when there is one.
    pub(super) fn find(&self, typed: &str) -> Option<usize> {
        let wanted = clean(typed)?;
        self.sets.iter().position(|have| same(&have.name, &wanted))
    }

    /// Keeps `view` under `typed`: a name that is taken keeps the view in its place of that one (saving again under a name is how a view is changed), a new name goes to the end. The place it
    /// is kept at. None for a name that has nothing in it, a view that chooses nothing, and a new name when `MOST` views are kept already.
    pub(super) fn save(&mut self, typed: &str, view: &View) -> Option<usize> {
        let name = clean(typed)?;
        if view.is_empty() {
            return None;
        }
        match self.find(&name) {
            Some(at) => {
                // The name stays as it was written: only the choices are new.
                self.sets[at] = Saved::of(&self.sets[at].name.clone(), view);
                Some(at)
            }
            None if self.sets.len() >= MOST => None,
            None => {
                self.sets.push(Saved::of(&name, view));
                Some(self.sets.len() - 1)
            }
        }
    }

    /// The view at `at` is called `typed` from now on, with its choices as they are. The name it has now; None when there is no such view, the name has nothing in it, or another view has it
    /// (a view may change only the case of its own letters).
    pub(super) fn rename(&mut self, at: usize, typed: &str) -> Option<String> {
        let name = clean(typed)?;
        if at >= self.sets.len() || self.sets.iter().enumerate().any(|(other, have)| other != at && same(&have.name, &name)) {
            return None;
        }
        self.sets[at].name = name.clone();
        Some(name)
    }

    /// The view at `at` is let go of. What it held, when there was one.
    pub(super) fn delete(&mut self, at: usize) -> Option<Saved> {
        (at < self.sets.len()).then(|| self.sets.remove(at))
    }

    /// Makes `change` in these views by the rules of `save`, `rename` and `delete`. The view that a change is about is found by its name, which another window cannot move as it can move a place.
    pub(super) fn apply(&mut self, change: &Change) -> Done {
        match change {
            Change::Keep { name, view } => match self.save(name, view) {
                Some(at) => Done::Made(Some(at)),
                // As the window said it before there was a file: a list that is full is told first, whatever else is wrong with the name.
                None if self.sets.len() >= MOST && self.find(name).is_none() => Done::Full,
                None => Done::Refused,
            },
            Change::Rename { from, to } => match self.find(from) {
                None => Done::Gone,
                Some(at) => self.rename(at, to).map_or(Done::Refused, |_| Done::Made(Some(at))),
            },
            Change::Delete { name } => match self.find(name) {
                None => Done::Gone,
                Some(at) => {
                    self.delete(at);
                    Done::Made(None)
                }
            },
        }
    }

    /// Makes `change` where the views are kept, and these views are what is kept after it. With a file the change is made in what the file has now, and the file is written (`change_file`): a window
    /// that wrote the list it read when it opened would take away what another window kept since, and bring back what another let go of. Without a file (a window that keeps nothing), or where the
    /// file cannot be changed (it cannot be read, another change holds it for too long, the disk takes nothing), the change is made in these views alone, as it was when a window was the only one.
    pub(super) fn change(&mut self, file: Option<&Path>, change: &Change) -> Done {
        if let Some(file) = file {
            match change_file(file, change) {
                Ok((views, done)) => {
                    *self = views;
                    return done;
                }
                Err(why) => eprintln!("cursio: the saved views of the Board were not written to {}: {why:?}", file.display()),
            }
        }
        self.apply(change)
    }

    /// What a file may hold and the window will believe: names as `clean` leaves them, each name once (the first), at most `MOST` views, and at most `MOST_VALUES` values of a kind, each cut
    /// at a whole cluster.
    fn sane(mut self) -> Views {
        let mut kept: Vec<Saved> = Vec::new();
        for mut set in self.sets.drain(..) {
            let Some(name) = clean(&set.name) else { continue };
            if kept.iter().any(|have| same(&have.name, &name)) || kept.len() >= MOST {
                continue;
            }
            set.name = name;
            for list in [&mut set.projects, &mut set.computers, &mut set.agents, &mut set.lanes] {
                let mut seen: Vec<String> = Vec::new();
                list.retain(|value| {
                    let fresh = !value.trim().is_empty() && !seen.contains(value);
                    if fresh {
                        seen.push(value.clone());
                    }
                    fresh
                });
                list.truncate(MOST_VALUES);
                for value in list.iter_mut() {
                    *value = crate::graphemes::head(value, 1024).to_string();
                }
            }
            kept.push(set);
        }
        Views { sets: kept }
    }

    /// What the file at `path` has: nothing there is no views, and a file that cannot be read is kept beside as `.bad` before it is written over, and is no views either.
    pub(super) fn load(path: &Path) -> Views {
        // A file past the room that views need is not read at all (the look for what cannot be read holds the whole of it in memory).
        if std::fs::metadata(path).is_ok_and(|meta| meta.len() > MOST_BYTES) {
            return Views::default();
        }
        atomic_file::keep_what_cannot_be_read::<Views>(path);
        std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice::<Views>(&bytes).ok()).unwrap_or_default().sane()
    }

    /// Writes them whole. A view is kept where the person pressed a line, on the thread of the window, and the write does not wait for the disk: a view that a power cut took away is one that
    /// was not kept, and the person keeps it again. Whether it was written.
    pub(super) fn save_to(&self, path: &Path) -> bool {
        serde_json::to_vec(self).ok().is_some_and(|bytes| atomic_file::write_quick(path, &bytes, atomic_file::PRIVATE).is_ok())
    }
}

/// What a window did to the kept views, said by the names of the views and not by their places in the list that the window holds: another window may have changed the file since this one read it, and the
/// view that was at a place may be at another by now, or not be kept at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Change {
    /// `view` is kept under `name` (`Views::save`).
    Keep { name: String, view: View },
    /// The view called `from` is called `to` from now on (`Views::rename`).
    Rename { from: String, to: String },
    /// The view called `name` is let go of.
    Delete { name: String },
}

/// What a change came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Done {
    /// It was made: the place of the view that was kept or renamed, and none for one that was let go of.
    Made(Option<usize>),
    /// The view that the change is about is not kept any more (another window let go of it, or called it by another name): nothing is changed, and nothing is brought back.
    Gone,
    /// A name that no view has, and `MOST` views are kept already.
    Full,
    /// A name that has nothing in it or that another view has, or a view that chooses nothing.
    Refused,
}

/// Why a change was not written to the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NotKept {
    /// The file is there and cannot be read, or is not views and could not be kept beside before a write took its place: it stays as it is.
    Unreadable,
    /// The change of another window went on for longer than `TURN_WAIT`.
    Busy,
    /// The file could not be written.
    Unwritten,
}

/// Makes `change` in the file at `path` as it is NOW, and writes the file whole. The file is read under a lock that every change of it takes, so that two windows (of one Cursio or of two) that change it at the
/// same moment do it one after the other, and neither writes over what the other kept. A change that comes to nothing (`Gone`, `Full`, `Refused`) writes nothing. The views that the file has after, and what the
/// change came to; where it could not be made the file is as it was.
pub(super) fn change_file(path: &Path, change: &Change) -> Result<(Views, Done), NotKept> {
    let _turn = Turn::take(path)?;
    let mut views = current(path).ok_or(NotKept::Unreadable)?;
    let done = views.apply(change);
    if matches!(done, Done::Made(_)) && !views.save_to(path) {
        return Err(NotKept::Unwritten);
    }
    Ok((views, done))
}

/// The views that the file at `path` has, for a change that is about to be written over it. None when the file is there and cannot be read: it is not written over. A file that is not there is no views. One that is
/// not views (a hand or a crash made it) or is past the room that views need is kept beside as `.bad` first, as `load` keeps one, and is no views either: the change is made on nothing, and the copy is what was
/// there; where that copy cannot be kept the file is not written over either.
fn current(path: &Path) -> Option<Views> {
    use std::io::ErrorKind::NotFound;
    match std::fs::metadata(path) {
        Err(error) if error.kind() == NotFound => return Some(Views::default()),
        Err(_) => return None,
        Ok(meta) if meta.len() <= MOST_BYTES => match std::fs::read(path) {
            Ok(bytes) => {
                if let Ok(views) = serde_json::from_slice::<Views>(&bytes) {
                    return Some(views.sane());
                }
                if bytes.iter().all(u8::is_ascii_whitespace) {
                    return Some(Views::default());
                }
            }
            Err(error) if error.kind() == NotFound => return Some(Views::default()),
            Err(_) => return None,
        },
        Ok(_) => {}
    }
    atomic_file::set_aside(path, atomic_file::Aside::Copy).ok().map(|_| Views::default())
}

/// The turn to change the file: `NAME.lock` beside it, locked for as long as this value lives (`flock` on Unix, `LockFileEx` on Windows). The lock belongs to the open file, so the system lets go of it when the
/// process ends, however it ends.
struct Turn(Option<std::fs::File>);

impl Turn {
    /// The turn is waited for, up to `TURN_WAIT`. Where there is no folder yet (no file to meet in), where the lock file cannot be made and where the place does not know locks (some network disks), the change goes on
    /// without a turn, as it did before windows met in a file; a turn that another holds for the whole wait is `Busy`.
    fn take(path: &Path) -> Result<Turn, NotKept> {
        #[cfg(unix)]
        use crate::os_fs::OpenOptionsExt as _;
        let Some(name) = path.file_name().filter(|_| path.parent().is_some_and(Path::is_dir)) else { return Ok(Turn(None)) };
        let mut lock = name.to_os_string();
        lock.push(".lock");
        let mut options = std::fs::OpenOptions::new();
        options.create(true).truncate(false).write(true);
        // The lock file holds nothing, so no one gains by reading it; the mode is for the Unix account of a shared machine.
        #[cfg(unix)]
        options.mode(0o600);
        let Ok(file) = options.open(path.with_file_name(lock)) else { return Ok(Turn(None)) };
        let started = Instant::now();
        loop {
            match os_socket::try_lock(&file) {
                Lock::Taken => return Ok(Turn(Some(file))),
                Lock::Unknown => return Ok(Turn(None)),
                Lock::Busy if started.elapsed() >= TURN_WAIT => return Err(NotKept::Busy),
                Lock::Busy => std::thread::sleep(Duration::from_millis(2)),
            }
        }
    }
}

impl Drop for Turn {
    /// The turn is let go of by name and not by closing the file: a lock that is let go of by closing stays until every copy of the descriptor is closed (a program that another thread starts has one for a moment),
    /// and the next change would be told `Busy` by a lock that nobody holds.
    fn drop(&mut self) {
        if let Some(file) = &self.0 {
            os_socket::unlock(file);
        }
    }
}

/// The file that keeps the views of the Board of a Computer (none for this Mac), beside its layout: `board_views.json`, or `board_views-NAME-HASH.json` for another. A window of a test has none unless
/// the test gives it one (`kept_for_test`): the folder of the data is one for every window of the process, and a view that was kept in it would come back in the Board of the next test.
pub(super) fn file_of(machine: Option<&str>) -> Option<PathBuf> {
    #[cfg(test)]
    {
        let _ = machine;
        kept_for_test::file()
    }
    #[cfg(not(test))]
    {
        let layout = crate::config::state_path_for(machine);
        let name = layout.file_name()?.to_str()?;
        Some(layout.with_file_name(name.replacen("state", "board_views", 1)))
    }
}

/// Whether a test has given its windows a file of views: a window of a test keeps nothing of its own, and keeps its views in that file all the same.
#[cfg(test)]
pub(super) fn given_by_a_test() -> bool {
    kept_for_test::file().is_some()
}

/// Outside a test no file is given to a window: it keeps its views as it keeps its layout.
#[cfg(not(test))]
pub(super) fn given_by_a_test() -> bool {
    false
}

/// The file of views that the windows of ONE test share, so that a test can keep a view in one window and bring it back in another, and read what the file holds. A test that does not ask has none,
/// and the thread of the test is the only one that sees it, so that tests that run side by side do not meet.
#[cfg(test)]
pub(super) mod kept_for_test {
    use std::cell::RefCell;
    use std::path::PathBuf;

    thread_local! {
        static FILE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    }

    /// The file that this test keeps views in, when it has one.
    pub(in crate::workspace::overview) fn file() -> Option<PathBuf> {
        FILE.with(|file| file.borrow().clone())
    }

    /// Gives the windows of the test a file for as long as it is held.
    pub(in crate::workspace::overview) struct Kept;

    impl Kept {
        pub(in crate::workspace::overview) fn at(file: PathBuf) -> Kept {
            FILE.with(|slot| *slot.borrow_mut() = Some(file));
            Kept
        }
    }

    impl Drop for Kept {
        fn drop(&mut self) {
            FILE.with(|slot| *slot.borrow_mut() = None);
        }
    }
}

#[cfg(test)]
#[path = "view_sets_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "view_sets_merge_tests.rs"]
mod merge_tests;
