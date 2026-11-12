//! How the browser of the agents stands on this computer, as ONE answer. The card in Settings, the browser panel, `cursio browser`,
//! the browser tools of an agent and `cursio doctor` each ask `standing()` and say it in their own place, so that no place keeps a list
//! of browsers or a sentence of its own, and a person is told the same thing wherever they meet it.

use super::{PROGRAMS, candidates_in};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// Whether the browser of the agents can run on Windows. It cannot yet: starting it there is refused, so while this is `false` a Windows
/// computer says `NotOnThisSystemYet` whatever is installed or named. The port turns it on, and the answer is then read from what is there.
pub const WINDOWS_BROWSER_PORTED: bool = false;

/// How the browser stands: what a person is told, and whether there is a program to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// A Chromium that Cursio found by itself, under the name a person calls it.
    Ready { name: String, path: PathBuf },
    /// None was found, and none was named.
    NotFound,
    /// This system cannot run the browser of the agents yet (Windows, until the port).
    NotOnThisSystemYet,
    /// A program that a person named is there.
    Chosen { path: PathBuf },
    /// A program that a person named is not there. Nothing else is looked for in its place: they meant that one.
    ChosenMissing { path: PathBuf },
}

impl Standing {
    /// The program to run, where there is one.
    pub fn program(&self) -> Option<PathBuf> {
        match self {
            Standing::Ready { path, .. } | Standing::Chosen { path } => Some(path.clone()),
            Standing::NotFound | Standing::NotOnThisSystemYet | Standing::ChosenMissing { .. } => None,
        }
    }
}

/// A browser that is installed here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// What a person calls it (`Google Chrome`).
    pub name: String,
    /// The program that runs it.
    pub path: PathBuf,
}

/// How the browser stands on this computer, from what it says (`CURSIO_BROWSER`, `HOME`, `PATH`, which system this is).
pub fn standing() -> Standing {
    let home = crate::os_paths::home_var().map(PathBuf::from);
    standing_in(
        std::env::var_os("CURSIO_BROWSER"),
        home.as_deref(),
        std::env::var_os("PATH").as_deref(),
        cfg!(target_os = "macos"),
        cfg!(windows),
    )
}

/// `standing` for the environment it is given, so that every answer can be tested without changing the environment of a process that
/// other tests are running in.
pub(super) fn standing_in(named: Option<OsString>, home: Option<&Path>, path: Option<&OsStr>, mac: bool, windows: bool) -> Standing {
    if windows && !WINDOWS_BROWSER_PORTED {
        return Standing::NotOnThisSystemYet;
    }
    if let Some(named) = named.filter(|named| !named.is_empty()) {
        let named = PathBuf::from(named);
        return if named.is_file() { Standing::Chosen { path: named } } else { Standing::ChosenMissing { path: named } };
    }
    match found_among(candidates_in(None, home, path, mac)).into_iter().next() {
        Some(Found { name, path }) => Standing::Ready { name, path },
        None => Standing::NotFound,
    }
}

/// Every browser that is installed at the usual places, in the order they are run, one for each name.
pub fn installed() -> Vec<Found> {
    let home = crate::os_paths::home_var().map(PathBuf::from);
    found_among(candidates_in(None, home.as_deref(), std::env::var_os("PATH").as_deref(), cfg!(target_os = "macos")))
}

/// The programs among `places` that are there, one for each name, in the order of the places: the first place that has a browser is
/// the one that is told.
pub(super) fn found_among(places: impl IntoIterator<Item = PathBuf>) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    for path in places {
        if !path.is_file() {
            continue;
        }
        let name = name_of(&path);
        if found.iter().all(|one| one.name != name) {
            found.push(Found { name, path });
        }
    }
    found
}

/// What a person calls the browser that is the program at `program`: the app's name on a Mac (`Google Chrome`), what the program of
/// another system is known by (`google-chrome` is Google Chrome), else its file without `.exe`.
pub(super) fn name_of(program: &Path) -> String {
    let app = program.components().filter_map(|part| part.as_os_str().to_str()).find_map(|part| part.strip_suffix(".app"));
    if let Some(app) = app {
        return app.to_string();
    }
    let file = program.file_name().and_then(|file| file.to_str()).unwrap_or_default();
    let file = file.strip_suffix(".exe").unwrap_or(file);
    match PROGRAMS.iter().find(|(known, _)| *known == file) {
        Some((_, name)) => (*name).to_string(),
        None => file.to_string(),
    }
}
