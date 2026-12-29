//! Where a program is, as the thread that draws the window reads it: from memory, never from a disk (`os_exec::kept`).
//!
//! A window asks where its agents' programs are at every redraw and every tick (the Thread that ended, the list of agents, the palette, the pages of Settings). Asking the folders of the PATH for each of
//! those held the window for as long as the slowest folder took, and a folder on a share that is gone takes half a minute and more. So the window reads the answer that was kept: it is at most a moment old,
//! and the fresh one is asked on a thread of its own and swapped in when it comes (`os_exec::Kept`). A program whose answer has not come yet is `NotKnownYet`, which every reader treats as "as before":
//! never as missing, so that nothing says "not installed" for the moment that nobody has looked. What runs off the window's thread keeps asking the folders itself (`find`, `installed`).

use crate::os_exec::Kept;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What is kept of one program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    /// Nobody has answered yet, or the folders that could say did not answer: a reader goes on as before, and does not say the program is missing.
    NotKnownYet,
    /// Every folder that is looked in answered, and none has it.
    Missing,
    /// This file is it.
    At(PathBuf),
}

impl Seen {
    /// Whether the folders were asked and none has it. Not known yet is not missing.
    pub fn is_missing(&self) -> bool {
        *self == Seen::Missing
    }
}

/// What is asked about a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// A bare name, looked for in the folders of `search_dirs`.
    Name(String),
    /// A way (a name with a place in it): a file that can be run. Where `endings` is set, a way without the ending of a program that a PC needs is the program that one of the endings makes it
    /// (`os_exec::way_is_no_program`); where it is not, only the file itself is one.
    Way { way: String, endings: bool },
}

impl Wanted {
    /// Whether this is a file that runs, asked of the disk.
    fn way_runs(way: &str, endings: bool) -> bool {
        if endings { !crate::os_exec::way_is_no_program(way) } else { crate::os_fs::is_executable(Path::new(way)) }
    }

    fn way_parent(&self) -> Option<&Path> {
        match self {
            Wanted::Way { way, .. } => Path::new(way).parent(),
            Wanted::Name(_) => None,
        }
    }
}

/// Keep the native spelling. Distinct non-UTF-8 folders may display alike.
/// A shell or updater switch also invalidates a batch already in flight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Group {
    path: Option<std::ffi::OsString>,
    only: bool,
    selection: u64,
}

type Programs = Kept<Group, Wanted, Seen>;

fn group() -> Group {
    group_of(std::env::var_os("PATH").as_deref(), std::env::var_os("CURSIO_PATH_ONLY").is_some_and(|value| !value.is_empty()))
}

pub(super) fn group_of(path: Option<&std::ffi::OsStr>, only: bool) -> Group {
    Group { path: path.map(ToOwned::to_owned), only, selection: super::copies::generation() }
}

/// What each folder says of each thing that is asked: for a name, the program that the folder has of it (a folder is asked about every name at once, so that it is one question to it and not one for each
/// name); for a way, the way itself where its own folder is this one and the file runs there.
pub(super) fn look_in(dir: &Path, in_path: bool, words: &[Wanted]) -> Vec<Option<PathBuf>> {
    words
        .iter()
        .map(|word| match word {
            Wanted::Name(name) => in_path.then(|| crate::os_exec::program_in(dir, name)).flatten(),
            Wanted::Way { way, endings } => (Path::new(way).parent() == Some(dir) && Wanted::way_runs(way, *endings)).then(|| PathBuf::from(way)),
        })
        .collect()
}

/// The answers for `wanted` from the folders `dirs` (a name) and the folders of the ways, asked together for `within` in all (`os_exec::asked_of_dirs`), `look` being what each folder is asked. A name that
/// no answering folder has is missing only where every folder answered: where one did not, it may be the one that has it, and there is no answer (the table keeps what it had).
pub(super) fn asked_in(
    dirs: &[PathBuf],
    within: Duration,
    wanted: &[(Wanted, Option<Seen>)],
    look: impl Fn(&Path, bool, &[Wanted]) -> Vec<Option<PathBuf>> + Send + Sync + 'static,
) -> Vec<Option<Seen>> {
    let words: Vec<Wanted> = wanted.iter().map(|(word, _)| word.clone()).collect();
    let in_path: Vec<PathBuf> = dirs.iter().filter(|dir| dir.is_absolute()).cloned().collect();
    let mut folders = in_path.clone();
    for parent in words.iter().filter_map(Wanted::way_parent) {
        if !folders.iter().any(|folder| folder == parent) {
            folders.push(parent.to_path_buf());
        }
    }
    let asked = words.clone();
    let places = in_path.clone();
    let began = std::time::Instant::now();
    let looked = crate::os_exec::asked_of_dirs(&folders, within, move |dir| look(dir, places.iter().any(|place| place == dir), &asked));
    words
        .iter()
        .enumerate()
        .map(|(at, word)| match word {
            Wanted::Name(name) => {
                let (mut silent, mut have) = (false, Vec::new());
                let selected = super::copies::shell_folder(name);
                for (dir, answer) in in_path.iter().zip(&looked) {
                    match answer {
                        Some(found) => {
                            if let Some(Some(path)) = found.get(at) {
                                have.push(path.clone());
                            }
                        }
                        None => {
                            // A timeout cannot establish that the selected copy disappeared.
                            let previous = matches!(&wanted[at].1, Some(Seen::At(path)) if path.parent() == Some(dir));
                            if previous || selected.as_ref() == Some(dir) {
                                return None;
                            }
                            silent = true;
                        }
                    }
                }
                // The first of the folders that has it, or the copy that the person's shell runs where it is one of these (`copies`).
                match super::copies::prefer(name, &have, within.saturating_sub(began.elapsed())) {
                    Some(path) => Some(Seen::At(path)),
                    None => (!silent && have.is_empty()).then_some(Seen::Missing),
                }
            }
            Wanted::Way { .. } => {
                let parent = word.way_parent()?;
                let here = folders.iter().position(|folder| folder == parent)?;
                let found = looked[here].as_ref()?;
                Some(match found.get(at) {
                    Some(Some(path)) => Seen::At(path.clone()),
                    _ => Seen::Missing,
                })
            }
        })
        .collect()
}

/// The question of the table: where the folders that programs are looked for in are asked now (`search_dirs`, which names them again each time, so that what a login shell found since is in it).
#[cfg(not(any(test, test_support)))]
fn ask(wanted: &[(Wanted, Option<Seen>)]) -> Vec<Option<Seen>> {
    asked_in(&super::search_dirs(), crate::os_exec::dirs_within(), wanted, look_in)
}

/// The window is asked to repaint where an answer changed.
#[cfg(not(any(test, test_support)))]
static PROGRAMS: Programs = Kept::new(ask, crate::os_exec::tell_windows);

/// A test says its own: none is the answer at once, from the stand-ins that the thread of the test has (`programs_first`), as it always was.
#[cfg(any(test, test_support))]
fn table() -> Option<&'static Programs> {
    stand_in::TABLE.with(std::cell::Cell::get)
}

#[cfg(any(test, test_support))]
fn look_now(wanted: &Wanted) -> Seen {
    match wanted {
        Wanted::Name(name) => super::find(name, &super::search_dirs()).map_or(Seen::Missing, Seen::At),
        Wanted::Way { way, endings } => {
            if Wanted::way_runs(way, *endings) { Seen::At(PathBuf::from(way)) } else { Seen::Missing }
        }
    }
}

#[cfg(any(test, test_support))]
thread_local! {
    /// How many times this thread has asked where a program is (`kept`, `kept_find_or_first_within`, `first_look`): a test of a window at rest counts them (`rest_asks_window_tests`), since in the app
    /// each ask is a read from memory that starts the next look at the folders once the answer is a second old, and in a test, which keeps no table, it is a look at the folders itself.
    static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times this thread has asked where a program is (`READS`).
#[cfg(any(test, test_support))]
pub fn reads_here() -> usize {
    READS.with(std::cell::Cell::get)
}

#[cfg(any(test, test_support))]
fn counted() {
    READS.with(|reads| reads.set(reads.get() + 1));
}

fn kept(wanted: Wanted) -> Seen {
    #[cfg(any(test, test_support))]
    counted();
    #[cfg(any(test, test_support))]
    let Some(table) = table() else { return look_now(&wanted) };
    #[cfg(not(any(test, test_support)))]
    let table = &PROGRAMS;
    table.read(&group(), &wanted).unwrap_or(Seen::NotKnownYet)
}

/// Where the program called `name` is, as the window last heard of it: the first of the folders of `search_dirs` that has it. A name with a place in it is nobody's to look for (`find`) and is missing here.
pub fn kept_find(name: &str) -> Seen {
    if name.is_empty() || crate::os_exec::has_separator(name) {
        return Seen::Missing;
    }
    kept(Wanted::Name(name.to_string()))
}

/// Whether the program called `name` is known to be on this computer, as the window last heard of it (`kept_find`): for a place that is drawn, or that asks an agent by itself, and walks no folder.
/// A program that nobody has answered for yet, or whose folders that could say did not answer, is not known to be there: what is drawn for a program waits until it is.
pub fn kept_there(name: &str) -> bool {
    matches!(kept_find(name), Seen::At(_))
}

/// The folders that the programs of the agents were last heard to be in (`kept_find` of the program of each card), each once and in the order of the cards: from memory, never from a disk. A pane of
/// a PC has the ones that its PATH lacks behind it (`command_link::panes::path_on_windows`), so that the Terminal finds the program that a Thread of the same agent starts.
pub fn kept_agent_folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = Vec::new();
    for id in crate::vendors::all() {
        if let Seen::At(program) = kept_find(id.spec().tui_binary)
            && let Some(folder) = program.parent()
            && !folders.iter().any(|known| known == folder)
        {
            folders.push(folder.to_path_buf());
        }
    }
    folders
}

/// `kept_find` for a place that judges from the answer for good (a layout that is put back, with the agents that were in it): a program that nobody has asked about is asked for now, with the folders
/// asked together, and waited for for a moment at the most (`os_exec::Kept::read_or_first`), once, so that the first look is not "not yet" where the folders are well. One that is still not known
/// after that is `NotKnownYet`, which nobody takes for "not installed". What has an answer is read from memory.
pub fn kept_find_or_first(name: &str) -> Seen {
    kept_find_or_first_within(name, crate::os_exec::dirs_within())
}

/// `kept_find_or_first` where the wait for the first answer is `within`.
pub fn kept_find_or_first_within(name: &str, within: Duration) -> Seen {
    if name.is_empty() || crate::os_exec::has_separator(name) {
        return Seen::Missing;
    }
    let wanted = Wanted::Name(name.to_string());
    #[cfg(any(test, test_support))]
    counted();
    #[cfg(any(test, test_support))]
    let Some(table) = table() else { return look_now(&wanted) };
    #[cfg(not(any(test, test_support)))]
    let table = &PROGRAMS;
    table.read_or_first(&group(), std::slice::from_ref(&wanted), within).into_iter().next().flatten().unwrap_or(Seen::NotKnownYet)
}

/// Whether the file at `way` (a name with a place in it) can be run, as the window last heard of it. `endings` is as `os_exec::way_is_no_program` takes a way that a PC runs by an ending.
pub fn kept_way(way: &str, endings: bool) -> Seen {
    kept(Wanted::Way { way: way.to_string(), endings })
}

/// The window's first look at its programs, made before its first frame: `binaries` are asked for together, on a thread of their own, and waited for for a moment at the most
/// (`os_exec::dirs_within`); those that were found are the names it returns, as `installed` returned them. What had not come in by then is read as "not known yet" and comes in when it does.
pub fn first_look(binaries: &[&str]) -> HashSet<String> {
    #[cfg(any(test, test_support))]
    counted();
    #[cfg(any(test, test_support))]
    let Some(table) = table() else { return super::installed(binaries, &super::search_dirs()) };
    #[cfg(not(any(test, test_support)))]
    let table = &PROGRAMS;
    let names: Vec<Wanted> = binaries.iter().filter(|name| !name.is_empty() && !crate::os_exec::has_separator(name)).map(|name| Wanted::Name((*name).to_string())).collect();
    table.first(&group(), &names, crate::os_exec::dirs_within());
    binaries.iter().filter(|name| matches!(kept_find(name), Seen::At(_))).map(|name| (*name).to_string()).collect()
}

/// A window that is shown again asks for every answer afresh at the next read: what it was told while it was away may be out of date.
pub fn kept_ask_again() {
    #[cfg(any(test, test_support))]
    if let Some(table) = table() {
        table.ask_again();
    }
    #[cfg(not(any(test, test_support)))]
    PROGRAMS.ask_again();
}

#[cfg(any(test, test_support))]
pub mod stand_in {
    //! What a test of a window says of its folders: the folder that holds every question for a while, as a share that is gone does, and answers nothing.

    use super::*;
    use std::cell::Cell;

    thread_local! {
        pub(super) static TABLE: Cell<Option<&'static Programs>> = const { Cell::new(None) };
    }

    /// How long the stand-in folder holds a question before it says that no program is there.
    pub const HELD_FOR: Duration = Duration::from_secs(3);

    fn slow(wanted: &[(Wanted, Option<Seen>)]) -> Vec<Option<Seen>> {
        std::thread::sleep(HELD_FOR);
        wanted.iter().map(|_| Some(Seen::Missing)).collect()
    }

    /// While this is held, the thread of the test reads its programs from a table of its own whose folder holds each question for `HELD_FOR` and then says that no program is there.
    pub struct DeadFolder;

    impl DeadFolder {
        pub fn in_path() -> DeadFolder {
            let table: &'static Programs = Box::leak(Box::new(Kept::new(slow, || {})));
            TABLE.with(|held| held.set(Some(table)));
            DeadFolder
        }
    }

    impl Drop for DeadFolder {
        fn drop(&mut self) {
            TABLE.with(|held| held.set(None));
        }
    }
}
