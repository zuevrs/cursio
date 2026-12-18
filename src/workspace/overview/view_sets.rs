//! The views that a person keeps for the Board (`view_filter`): a name for a choice of projects, Computers, agents and lanes, so that the same reading of the Board is one action away the next
//! morning. A person saves the view that stands, renames a kept one, deletes it, and recalls it; a set is kept in a file of its own beside the layout of the Computer whose Board it is.
//!
//! What a set holds is what was chosen (a folder, a name of an agent, a lane), never a card: a project that was closed since, or an agent that is not on the Board any more, is
//! not there to choose, and a recall brings back what is there and says what it could not (`recall`), so that a kept view never hides a card for a thing that is gone and never
//! fails because of it. What is decided here is data in and data out, so that a test makes the sets up; the file is read hard and written whole.

use super::view_filter::{Facet, Known, Lane, View, project_names, said};
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The most views that are kept; a new name past it is not kept, and the list says so.
pub(super) const MOST: usize = 12;

/// The most values of one kind that a kept view holds.
const MOST_VALUES: usize = 64;

/// How long a file of views may be and still be read: what a hand or a crash made of it past this is not read, and is kept beside as it is (`atomic_file::keep_what_cannot_be_read`).
const MOST_BYTES: u64 = 256 * 1024;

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
