//! The command on the person's own PATH at the first run (`build115_new_tab_starts_calm`, t6): the first time a Cursio that stands in `/Applications` or
//! `~/Applications` runs, it makes the link that Settings, Terminal, Command line and the palette make when they are asked (`command_link::install`),
//! with no sheet and no question, and once. What it did is kept in one small file in Cursio's data folder, so that the row of Settings can say it
//! ("Cursio put this link there when it first ran") and a person who removes the link is never given one again by Cursio itself.
//!
//! The rules of the link stay the rules of `command_link`: only the program of an app in Applications is linked (never one on a disk image or in a
//! build folder), a folder that does not exist is not made, one that cannot be written is skipped and no password is asked, and a `cursio` that is not
//! Cursio's own link is never replaced, moved or removed. What is added is only WHEN: at the first run, and not again. A run that has nothing to do
//! because the app is not in Applications, or because the shell could not be asked in time, leaves no mark, so that the first run in Applications
//! (or the next start, where the shell answers) is still the first. A run that looked and found nothing it may do (a `cursio` of somebody else's, no
//! folder that is open to it, a link that goes to another copy) leaves the mark `left` and does nothing of its own again; the row of Settings is
//! where the person sees it and decides.

use super::{Disk, Done, Know, State, install, state};
use crate::atomic_file;
use std::path::{Path, PathBuf};

/// What was done about the command, as the file keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    /// Cursio made the link by itself, at the first run.
    Linked,
    /// The link is the person's: it was there and right at the first run, or a press of Install or Repair in Settings or the palette made it.
    Asked,
    /// The person pressed Remove: Cursio makes no link by itself any more.
    Removed,
    /// The first run looked and had nothing it may do.
    Left,
}

impl Marker {
    /// The one word the file holds.
    pub fn word(self) -> &'static str {
        match self {
            Marker::Linked => "linked",
            Marker::Asked => "asked",
            Marker::Removed => "removed",
            Marker::Left => "left",
        }
    }

    fn from_word(word: &str) -> Option<Marker> {
        [Marker::Linked, Marker::Asked, Marker::Removed, Marker::Left].into_iter().find(|marker| marker.word() == word)
    }
}

/// The file, in the data folder.
pub fn file(data: &Path) -> PathBuf {
    data.join("command-link")
}

/// What the file says: none when there is no file, or it says a word that is not one of ours (a file that was changed by hand is read as not there,
/// and then written whole at the next act).
pub fn read(data: &Path) -> Option<Marker> {
    std::fs::read_to_string(file(data)).ok().and_then(|text| Marker::from_word(text.trim()))
}

/// Keeps what was done, whole or not at all and through a link (`atomic_file`). A disk that will not take it is not a thing to tell: the worst that
/// follows is that the first run is tried again at the next start.
pub fn write(data: &Path, marker: Marker) {
    let _ = atomic_file::write(&file(data), format!("{}\n", marker.word()).as_bytes(), atomic_file::Mode::Usual);
}

/// What the first run did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FirstRun {
    /// It was not due (a mark is there already), or it could not be told yet (this Cursio is not in Applications, or the shell did not answer): nothing
    /// was done and no mark was left.
    NotDue,
    /// The link was made at this path.
    Linked(PathBuf),
    /// It looked and had nothing to do (the mark `asked` or `left` was left).
    Looked,
}

/// The first run, on the Mac that `disk` and `know` stand for, with the mark kept in `data`.
pub fn at_first_run(know: &Know, disk: &dyn Disk, data: &Path) -> FirstRun {
    if read(data).is_some() {
        return FirstRun::NotDue;
    }
    match state(know, disk) {
        State::NotInApplications | State::Unknown => FirstRun::NotDue,
        State::Missing { place: Some(_) } => match install(know, disk) {
            Ok(Done::Linked(at)) => {
                write(data, Marker::Linked);
                FirstRun::Linked(at)
            }
            // The folder was open a moment ago and is not now: it is tried again at the next start.
            _ => FirstRun::NotDue,
        },
        // A link that goes to this app is there already: it is the person's, and a Remove is theirs to press.
        State::Linked { .. } => {
            write(data, Marker::Asked);
            FirstRun::Looked
        }
        // A link that goes to another copy, a `cursio` of somebody else's, and no folder that is open: left as they are, and the row says so.
        State::Stale { .. } | State::Elsewhere { .. } | State::Missing { place: None } => {
            write(data, Marker::Left);
            FirstRun::Looked
        }
    }
}
