//! How the browser of the agents stands on this computer, as ONE answer. The card in Settings, the browser panel, `cursio browser`,
//! the browser tools of an agent and `cursio doctor` each ask `standing()` and say it in their own place, so that no place keeps a list
//! of browsers or a sentence of its own, and a person is told the same thing wherever they meet it.

use super::{PROGRAMS, candidates_in, win};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// Whether the browser of the agents can run on Windows. It can (`win.rs` starts a Chromium there on two inherited pipe handles), so a
/// Windows computer is told what is there like any other: the program folders, the PATH and the registry are looked at, and a program a
/// person named is run. While this is `false` a Windows computer says `NotOnThisSystemYet` whatever is installed or named.
pub const WINDOWS_BROWSER_PORTED: bool = true;

/// Where `Install Chrome` goes, in the card in Settings and in the panel: the page of Chrome, which offers the build for this computer.
pub const CHROME_PAGE: &str = "https://www.google.com/chrome/";

/// What is said when no browser was found.
const NOT_FOUND: &str = tr_const!("No Chromium browser was found on this computer");

/// What is said where the browser cannot run yet.
const NOT_ON_WINDOWS: &str = tr_const!("The Browser is not on Windows yet: it comes in a later build");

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
    /// How the browser stands, in ONE plain sentence: it is the line of the card in Settings, what the panel says, and the first words of what an
    /// agent is told, so that a person meets the same words wherever they look.
    pub fn sentence(&self) -> String {
        match self {
            Standing::Ready { name, path } => tr_f!("{name} is used: {}", place_of(path), name = name),
            Standing::NotFound => tr!(NOT_FOUND).to_string(),
            Standing::NotOnThisSystemYet => tr!(NOT_ON_WINDOWS).to_string(),
            Standing::Chosen { path } => tr_f!("The browser you chose is used: {}", place_of(path)),
            Standing::ChosenMissing { path } => tr_f!("The browser you chose is not there: {}", place_of(path)),
        }
    }

    /// What a command line or an agent's tool is told when there is no browser to run: the sentence of how the browser stands and, in the same line, what
    /// to do about it, so that an agent can pass it on to the person and never has a bare refusal to guess from. None where there is a browser.
    pub fn problem(&self) -> Option<String> {
        match self {
            Standing::Ready { .. } | Standing::Chosen { .. } => None,
            Standing::NotFound => Some(tr_f!(
                "{NOT_FOUND}. Install Google Chrome ({CHROME_PAGE}), Chromium, Brave or Edge, or choose one in Settings, Tools, Browser; CURSIO_BROWSER=/path/to/it also says which to run", NOT_FOUND = tr!(NOT_FOUND), CHROME_PAGE = CHROME_PAGE
            )),
            Standing::ChosenMissing { .. } => Some(tr_f!(
                "{}. Choose another in Settings, Tools, Browser, or take the choice out there so that Cursio finds one by itself",
                self.sentence()
            )),
            Standing::NotOnThisSystemYet => Some(self.sentence()),
        }
    }

    /// Whether a person has something to do about it: it works only where there is a program to run.
    pub fn needs_attention(&self) -> bool {
        !matches!(self, Standing::Ready { .. } | Standing::Chosen { .. })
    }

    /// The state as one word, for the scripted runs (`describe`).
    pub fn word(&self) -> &'static str {
        match self {
            Standing::Ready { .. } => "ready",
            Standing::NotFound => "not-found",
            Standing::NotOnThisSystemYet => "not-on-this-system-yet",
            Standing::Chosen { .. } => "chosen",
            Standing::ChosenMissing { .. } => "chosen-missing",
        }
    }

    /// The program to run, where there is one.
    pub fn program(&self) -> Option<PathBuf> {
        match self {
            Standing::Ready { path, .. } | Standing::Chosen { path } => Some(path.clone()),
            Standing::NotFound | Standing::NotOnThisSystemYet | Standing::ChosenMissing { .. } => None,
        }
    }
}

impl std::fmt::Display for Standing {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.sentence())
    }
}

/// A browser as a person reads its place: the app on a Mac (`/Applications/Google Chrome.app`), the program anywhere else.
pub fn place_of(program: &Path) -> String {
    let mut place = PathBuf::new();
    for part in program.components() {
        place.push(part);
        if part.as_os_str().to_str().is_some_and(|part| part.ends_with(".app")) {
            return place.display().to_string();
        }
    }
    program.display().to_string()
}

/// A browser that is installed here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// What a person calls it (`Google Chrome`).
    pub name: String,
    /// The program that runs it.
    pub path: PathBuf,
}

/// How the browser stands on this computer, from what it says (the config's `browser_path`, `CURSIO_BROWSER`, `HOME`, `PATH`, which system
/// this is).
pub fn standing() -> Standing {
    let home = crate::os_paths::home_var().map(PathBuf::from);
    let places = cfg!(windows).then(places_of_windows);
    standing_with(
        crate::config::Config::load().0.browser_path.as_deref(),
        std::env::var_os("CURSIO_BROWSER"),
        home.as_deref(),
        std::env::var_os("PATH").as_deref(),
        cfg!(target_os = "macos"),
        places.as_ref(),
    )
}

/// `standing` for the environment it is given, so that every answer can be tested without changing the environment of a process that
/// other tests are running in. `windows` says whether this is a Windows: a Windows that says nothing of its own folders and registry, so
/// that only its PATH is looked at and a test never reads the computer it runs on. Only the tests ask it, so the app's build has no use for it.
#[cfg(test)]
pub(super) fn standing_in(
    chosen: Option<&str>,
    named: Option<OsString>,
    home: Option<&Path>,
    path: Option<&OsStr>,
    mac: bool,
    windows: bool,
) -> Standing {
    standing_with(chosen, named, home, path, mac, windows.then(win::Places::default).as_ref())
}

/// `standing_in` for a Windows that has said where a browser may be (`windows`: its folders and its registry's words); `None` for any
/// other system.
fn standing_with(
    chosen: Option<&str>,
    named: Option<OsString>,
    home: Option<&Path>,
    path: Option<&OsStr>,
    mac: bool,
    windows: Option<&win::Places>,
) -> Standing {
    if windows.is_some() && !WINDOWS_BROWSER_PORTED {
        return Standing::NotOnThisSystemYet;
    }
    if let Some(person) = person_named(chosen, named, home) {
        return match program_of(&person, mac) {
            Some(path) => Standing::Chosen { path },
            None => Standing::ChosenMissing { path: person },
        };
    }
    match found_among(candidates_in(None, None, home, path, mac, windows)).into_iter().next() {
        Some(Found { name, path }) => Standing::Ready { name, path },
        None => Standing::NotFound,
    }
}

/// What a Windows says of where a browser is: asked of the computer itself (the folders by their variables, the registry). Only a
/// Windows asks it (`cfg!(windows)` at the caller); everywhere else the answer is never read.
fn places_of_windows() -> win::Places {
    #[cfg(windows)]
    {
        win::Places::here()
    }
    #[cfg(not(windows))]
    {
        win::Places::default()
    }
}

/// The browser that a person named, if one did: what the config's `browser_path` says (`~/` is their home), else what `CURSIO_BROWSER`
/// says. Blanks are no name. This is the one place that looks, so that a choice is the same to the standing and to the places that are
/// looked at.
pub(super) fn person_named(chosen: Option<&str>, named: Option<OsString>, home: Option<&Path>) -> Option<PathBuf> {
    if let Some(chosen) = chosen.map(str::trim).filter(|chosen| !chosen.is_empty()) {
        let in_home = crate::os_paths::tilde_below(chosen).zip(home).map(|(rest, home)| crate::os_paths::below(home, rest));
        return Some(in_home.unwrap_or_else(|| PathBuf::from(chosen)));
    }
    named.filter(|named| !named.is_empty()).map(PathBuf::from)
}

/// The program that runs the browser that a person named: the file itself, or, on a Mac, the program inside an app (the one that has
/// the app's name, else the only one there is). None for a folder that is no app, an app with no program, and a place that is not there.
pub(super) fn program_of(person: &Path, mac: bool) -> Option<PathBuf> {
    if person.is_file() {
        return Some(person.to_path_buf());
    }
    if !mac || !person.is_dir() {
        return None;
    }
    let inside = person.join("Contents").join("MacOS");
    let named = person.file_stem().map(|stem| inside.join(stem)).filter(|program| program.is_file());
    named.or_else(|| {
        let mut programs: Vec<PathBuf> = std::fs::read_dir(&inside).ok()?.flatten().map(|entry| entry.path()).filter(|path| path.is_file()).collect();
        if programs.len() == 1 { programs.pop() } else { None }
    })
}

/// Every browser that is installed at the usual places, in the order they are run, one for each name.
pub fn installed() -> Vec<Found> {
    let home = crate::os_paths::home_var().map(PathBuf::from);
    let places = cfg!(windows).then(places_of_windows);
    found_among(candidates_in(None, None, home.as_deref(), std::env::var_os("PATH").as_deref(), cfg!(target_os = "macos"), places.as_ref()))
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

/// The programs of Windows by their file without `.exe` (Chromium is `chromium.exe` there too and is in `PROGRAMS`), each with what a
/// person calls it.
const WINDOWS_PROGRAMS: &[(&str, &str)] = &[("chrome", "Google Chrome"), ("msedge", "Microsoft Edge"), ("brave", "Brave"), ("vivaldi", "Vivaldi")];

/// What a person calls the browser that is the program at `program`: the app's name on a Mac (`Google Chrome`), what the program of
/// another system is known by (`google-chrome` and Windows' `chrome.exe` are Google Chrome), else its file without `.exe`.
pub(super) fn name_of(program: &Path) -> String {
    let app = program.components().filter_map(|part| part.as_os_str().to_str()).find_map(|part| part.strip_suffix(".app"));
    if let Some(app) = app {
        return app.to_string();
    }
    let file = program.file_name().and_then(|file| file.to_str()).unwrap_or_default();
    let file = file.strip_suffix(".exe").unwrap_or(file);
    match PROGRAMS.iter().chain(WINDOWS_PROGRAMS).find(|(known, _)| *known == file) {
        Some((_, name)) => (*name).to_string(),
        None => file.to_string(),
    }
}

#[cfg(test)]
mod language_tests;
