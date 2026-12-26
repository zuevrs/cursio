//! The way back to the build before this one (`recovery`): offered on the card only where it is known to be safe, and carried out only on the person's own press of its button.
//!
//! What can be gone back to is the build that Cursio itself kept when it updated this install: on a Mac the app that `mac_install::replace` moved into `previous`, on Windows the folder that the pointer `previous`
//! names (`Install::previous`: where a cut between the two pointers left both on this build, the build that `previous` kept on its second line). It is offered only when all of this holds, and whatever cannot be told
//! is a no (`verdict`):
//! - the program of that build answers `--resume-formats` (one line of JSON, `server_swap::formats_line`) with a version that is older than this one and the layout of the saved tabs that it reads (`layout`; a build
//!   that does not say it never had a reason to be trusted with them, and is never gone back to);
//! - the saved tabs on disk can be read by it (`Layout`), and where a session server may still hold programs (`Held`) it speaks the language of the wire that this build speaks, which that server was started with;
//! - on a Unix its program is a file of this person's (or the system's) that no other account can write, as a server asks of the build that it turns into.
//!
//! Going back keeps this build and takes nothing away: on a Mac `mac_install::undo` exchanges the two apps and leaves this one in its stage, on Windows the pointer `current` is written first and `previous` after it,
//! so that an interruption between the two leaves the earlier build current, and no folder is touched. Nothing here reads or writes the settings, the layout, the history or the drafts: the build that starts reads
//! them as any start does.

use crate::mac_install::{self, Replaced};
use crate::win_install::{self, Install, says};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// What a build says to `--resume-formats`, as far as going back asks (`server_swap::formats_line`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct Formats {
    #[serde(default)]
    pub(crate) wire: u32,
    #[serde(default)]
    pub(crate) version: String,
    /// The layout of the saved tabs that the build reads and writes (`config::STATE_VERSION`, said as `state_version`): none for a build that does not say it.
    #[serde(default, rename = "state_version")]
    pub(crate) layout: Option<u32>,
}

impl Formats {
    /// What a program said, or why it cannot be read: a line that is not one JSON object says nothing.
    pub(crate) fn of_line(line: &str) -> Result<Formats, String> {
        let not_understood = || "it says what it reads in words that are not understood".to_string();
        // An object and nothing else: a list of values would be read field by field, and a short one would say nothing and be taken for a build that says it.
        let Ok(object @ serde_json::Value::Object(_)) = serde_json::from_str::<serde_json::Value>(line.trim()) else { return Err(not_understood()) };
        serde_json::from_value(object).map_err(|_| not_understood())
    }
}

/// What the saved tabs on disk say of their layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layout {
    /// There is no file: nothing is saved that a build could not read.
    Absent,
    /// The layout that the file was written in.
    Version(u32),
    /// There is a file that cannot be told: it is not read, not an object, or says a number that is none.
    Unreadable,
}

/// Whether a session server of this person's may still hold programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    /// There is no socket of a server: nothing runs that a build would have to speak to.
    Nothing,
    /// There is one, running or left behind: it is taken for a server that runs.
    Maybe,
}

/// What is known of this computer when the way back is looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Facts {
    /// What this build says of itself.
    pub(crate) ours: Formats,
    pub(crate) layout: Layout,
    pub(crate) held: Held,
}

impl Facts {
    /// What this computer says now.
    pub(crate) fn here() -> Facts {
        let ours = Formats::of_line(&crate::server::resume_formats_line()).unwrap_or_default();
        Facts { layout: layout_at(&crate::config::state_path(), ours.layout), held: held_by(&crate::config::socket_path()), ours }
    }
}

/// The layout of the file at `path`, for a build whose own layout is `current`.
pub(crate) fn layout_at(path: &Path, current: Option<u32>) -> Layout {
    match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Layout::Absent,
        Err(_) => return Layout::Unreadable,
        Ok(_) => {}
    }
    match crate::os_fs::read_text_up_to(path, crate::config::STATE_MOST_BYTES) {
        Some(text) => layout_of(&text, current),
        None => Layout::Unreadable,
    }
}

/// The layout that the text of the saved tabs says it is in: the number that it names, and a file that names none (or 0) is in the layout that the build that reads it writes, as `config` takes it.
pub(crate) fn layout_of(text: &str, current: Option<u32>) -> Layout {
    let Ok(serde_json::Value::Object(file)) = serde_json::from_str::<serde_json::Value>(text) else { return Layout::Unreadable };
    let named = match file.get("version") {
        None => None,
        Some(version) => match version.as_u64() {
            Some(number) => Some(number),
            None => return Layout::Unreadable,
        },
    };
    match named {
        Some(number) if number > 0 => u32::try_from(number).map_or(Layout::Unreadable, Layout::Version),
        _ => current.map_or(Layout::Unreadable, Layout::Version),
    }
}

/// A failed lookup can hide a running server. Only a missing socket rules it out.
pub(crate) fn held_by(socket: &Path) -> Held {
    match std::fs::symlink_metadata(socket) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Held::Nothing,
        _ => Held::Maybe,
    }
}

/// Whether the build that says `theirs` may be gone back to from the one that says `ours`, the saved tabs lying as `layout` and a server held as `held`: nothing where it may, and the reason where it may not.
/// Whatever cannot be told is a reason.
pub(crate) fn verdict(ours: &Formats, theirs: &Formats, layout: Layout, held: Held) -> Result<(), String> {
    if !crate::update_version::is_newer(&theirs.version, &ours.version) {
        return Err(format!("it is {:?}, which is not an earlier version than {:?}", theirs.version, ours.version));
    }
    let Some(reads) = theirs.layout else { return Err("it does not say which layout of the saved tabs it reads".to_string()) };
    match layout {
        Layout::Absent => {}
        Layout::Version(saved) if saved <= reads => {}
        Layout::Version(saved) => return Err(format!("the saved tabs are in layout {saved} and it reads {reads}")),
        Layout::Unreadable => return Err("the saved tabs cannot be told apart".to_string()),
    }
    if held == Held::Maybe && theirs.wire != ours.wire {
        return Err(format!("programs may run on a server that speaks version {} and it speaks {}", ours.wire, theirs.wire));
    }
    Ok(())
}

/// A build that may be gone back to, and where it is.
#[derive(Clone, Debug)]
pub(crate) struct Back {
    /// Its version, as the card names it.
    pub(crate) version: String,
    place: Place,
}

#[derive(Clone, Debug)]
enum Place {
    /// A Mac: the app that runs, the folder that Cursio keeps its files in, where the app that was replaced is kept, and the version of the build that runs.
    App { root: PathBuf, app: PathBuf, previous: PathBuf, here: String, program: PathBuf, identities: [(u64, u64); 3] },
    /// A Windows: the folders of the builds, the build that is current and runs, and the one that `previous` names.
    Folders { install: Install, here: String, before: String, pointers: win_install::beside::Pointers },
}

/// The same version can be in a different copy by the time the person presses the button.
/// Also pin the executable that answered the formats question. Its parent directories
/// must be inside the kept bundle even when a link would lead to the very same file.
fn app_identities(app: &Path, previous: &Path, program: &Path) -> Option<[(u64, u64); 3]> {
    use crate::mac_install::standing::identity_of;
    let contents = previous.join("Contents");
    for folder in [&contents, &contents.join("MacOS")] {
        if !std::fs::symlink_metadata(folder).ok()?.is_dir() {
            return None;
        }
    }
    Some([identity_of(app)?, identity_of(previous)?, identity_of(program)?])
}

/// Whether the program at `path` is one to run: a file that can be run, that no other account can write, and that this person owns (the owner of `beside`, a folder of theirs) or the system does. A Windows
/// has no such mode to read: its folders are under the person's own profile, which the other accounts are shut out of by the access list that they inherit.
#[cfg(unix)]
fn plain_program(path: &Path, beside: &Path) -> Result<(), String> {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let meta = std::fs::symlink_metadata(path).map_err(|error| crate::io_words::why(&error))?;
    if !meta.is_file() || meta.permissions().mode() & 0o111 == 0 {
        return Err("its program is not one that can be run".to_string());
    }
    if meta.mode() & 0o022 != 0 {
        return Err("its program can be written by other accounts".to_string());
    }
    let ours = std::fs::metadata(beside).map_err(|error| crate::io_words::why(&error))?.uid();
    if meta.uid() != ours && meta.uid() != 0 {
        return Err("its program belongs to another account".to_string());
    }
    Ok(())
}

#[cfg(windows)]
fn plain_program(path: &Path, _beside: &Path) -> Result<(), String> {
    if std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file()) { Ok(()) } else { Err("its program is not a file".to_string()) }
}

/// A Mac: the app that `mac_install::replace` kept in `previous` (for the folder `root`, under the app `app`, whose program is `running`), looked at as a build to go back to. `ask` gives what a program says to
/// `--resume-formats`.
pub(crate) fn find_app(root: &Path, app: &Path, running: &Path, facts: &Facts, ask: &dyn Fn(&Path) -> Result<String, String>) -> Result<Back, String> {
    let previous = mac_install::previous_of(root, app).ok_or_else(|| "the app has no name to keep an earlier one by".to_string())?;
    let kept = std::fs::symlink_metadata(&previous).map_err(|_| "no earlier app is kept".to_string())?;
    if !kept.is_dir() {
        return Err("what is kept as the earlier app is not a folder".to_string());
    }
    let name = running.file_name().ok_or_else(|| "the program that runs has no name".to_string())?;
    let program = previous.join("Contents").join("MacOS").join(name);
    let identify = || app_identities(app, &previous, &program).ok_or_else(|| "the copies cannot be identified".to_string());
    let identities = identify()?;
    plain_program(&program, root)?;
    let theirs = Formats::of_line(&ask(&program)?)?;
    if identify()? != identities {
        return Err("the earlier app changed during the check".to_string());
    }
    verdict(&facts.ours, &theirs, facts.layout, facts.held)?;
    Ok(Back { version: theirs.version, place: Place::App { root: root.to_path_buf(), app: app.to_path_buf(), previous, here: facts.ours.version.clone(), program, identities } })
}

/// A Windows: the build that `previous` names beside the folders of `install`, when the program `running` is the build that is current, looked at as a build to go back to.
pub(crate) fn find_folders(install: &Install, running: &Path, facts: &Facts, ask: &dyn Fn(&Path) -> Result<String, String>) -> Result<Back, String> {
    // Setup can change either pointer while the program answers. Remember both lines of a cut switch too.
    let pointers = win_install::beside::pointers(install);
    let here = win_install::version_that_runs(install.root(), running).ok_or_else(|| "this program is in none of the folders of the builds".to_string())?;
    if install.current().as_deref() != Some(here.as_str()) {
        return Err("this is not the build that is current".to_string());
    }
    let before = install.previous().filter(|before| *before != here).ok_or_else(|| "no earlier build is kept".to_string())?;
    let program = install.exe(&before).filter(|exe| exe.is_file()).ok_or_else(|| "the earlier build has no program".to_string())?;
    plain_program(&program, install.root())?;
    let theirs = Formats::of_line(&ask(&program)?)?;
    if theirs.version != before {
        return Err(format!("the program in the folder of {before} says it is {}", theirs.version));
    }
    verdict(&facts.ours, &theirs, facts.layout, facts.held)?;
    if win_install::beside::pointers(install) != pointers {
        return Err("the installed builds changed during the check".to_string());
    }
    Ok(Back { version: theirs.version, place: Place::Folders { install: install.clone(), here, before, pointers } })
}

/// The build that may be gone back to on this computer, if there is one. What kept it from being offered is told to the window's log.
pub(crate) fn find() -> Option<Back> {
    let found = look(&Facts::here(), &|program| says::formats_of(program));
    if let Err(why) = &found {
        crate::window_log::note(&format!("no way back to an earlier version is offered: {why}"));
    }
    found.ok()
}

/// `find` for the facts and the way of asking that a test gives.
fn look(facts: &Facts, ask: &dyn Fn(&Path) -> Result<String, String>) -> Result<Back, String> {
    let exe = std::env::current_exe().map_err(|error| crate::io_words::why(&error))?;
    if let Some(install) = win_install::beside::this_install() {
        return find_folders(&install, &exe, facts, ask);
    }
    match mac_install::here() {
        mac_install::Running::App(app) => find_app(&crate::config::data_dir(), app, &exe, facts, ask),
        _ => Err("this build does not run from a place that keeps an earlier one".to_string()),
    }
}

/// Goes back to `back`, on the person's press: the build is looked at once more first, since the card may have been up a while, and only that very build is gone back to. The words are what a card says
/// where it was not done; nothing was changed then. Where it was done, the process that asks ends next: the earlier build is opened for the person (a Mac opens it once this process has ended).
pub(crate) fn go(back: &Back) -> Result<(), String> {
    match find() {
        Some(again) if again.version == back.version => {}
        _ => return Err(tr!("the earlier version can no longer be checked").to_string()),
    }
    go_recorded(back, &|app| mac_install::open_again(&mac_install::Programs::system(), app), &win_install::beside::start, &crate::launch_record::path())
}

/// `go_with` where the record of the starts is the file at `record`: the build that is gone back to is no longer named there as one that works (`launch_record::unproven_at`), so that its own starts are counted and a
/// way out is offered when it does not get to a window either. A Windows changes the record just before the small program is started, so that the start finds it so, and puts it back where that start is not made. A
/// Mac changes it once the earlier app is in place and before it is opened, and keeps it so where it cannot be opened: the next open of Cursio is that app all the same.
pub(crate) fn go_recorded(
    back: &Back,
    reopen: &dyn Fn(&Path) -> Result<(), String>,
    start: &dyn Fn(&Install) -> Result<(), String>,
    record: &Path,
) -> Result<(), String> {
    let reopen_unproven = |app: &Path| {
        let _ = crate::launch_record::unproven_at(record);
        reopen(app)
    };
    go_with(back, &reopen_unproven, &|install| {
        let before = crate::launch_record::unproven_at(record);
        let started = start(install);
        if started.is_err()
            && let Some(before) = before
        {
            let _ = crate::launch_record::write_at(record, &before);
        }
        started
    })
}

/// `go` without the look, with the two ways of starting that a test gives its own: the one that opens the app of a Mac, and the one that starts the build that a Windows names current.
pub(crate) fn go_with(back: &Back, reopen: &dyn Fn(&Path) -> Result<(), String>, start: &dyn Fn(&Install) -> Result<(), String>) -> Result<(), String> {
    match &back.place {
        Place::App { root, app, previous, here, program, identities } => {
            if app_identities(app, previous, program) != Some(*identities) || plain_program(program, root).is_err() {
                return Err(tr!("the earlier version can no longer be checked").to_string());
            }
            back_app(root, app, previous, here, reopen)
        }
        Place::Folders { install, here, before, pointers } => {
            let _writer = install.writer().map_err(|error| crate::io_words::why(&error))?;
            if &win_install::beside::pointers(install) != pointers {
                return Err(tr_f!("the earlier version could not be made current: {why}", why = tr!("the earlier version can no longer be checked")));
            }
            back_folders(install, here, before, start)
        }
    }
}

/// A Mac: the place of the app is looked at once more, since the card may have been up a while and the person may have moved the app, put a copy of their own in its place or made a link of it, and what stands there
/// then is not the build that failed and is not Cursio's to exchange (`mac_install::still_stands`, the look that an update takes too). Then the two apps change places (the one that was kept comes back to the place of
/// the app, and this one is kept in its stage), and the earlier app is opened once this process has ended. Where the place is not the app's or the places cannot change, nothing has changed and the words say why
/// (`mac_install::undo`). Where the app cannot be opened for the person, it is in place all the same, and the next time that they open Cursio it is that one.
fn back_app(root: &Path, app: &Path, previous: &Path, here: &str, reopen: &dyn Fn(&Path) -> Result<(), String>) -> Result<(), String> {
    mac_install::still_stands(app, here)?;
    mac_install::undo(root, app, here, &Replaced { previous: previous.to_path_buf() })?;
    if let Err(words) = reopen(app) {
        crate::window_log::note(&format!("the earlier version is in place but was not opened: {words}"));
    }
    Ok(())
}

/// A Windows: `current` names the earlier build and `previous` this one (the folders stay as they are), and the small program that starts the build that `current` names is started. The pointer that decides what
/// starts is written first, so that an interruption between the two leaves the earlier build current; where the build cannot be started the two are put back as they were, in the order that keeps the way back.
fn back_folders(install: &Install, here: &str, before: &str, start: &dyn Fn(&Install) -> Result<(), String>) -> Result<(), String> {
    back_folders_with(install, here, before, start, &|path, bytes| crate::atomic_file::write(path, bytes, crate::atomic_file::Mode::Usual))
}

/// `back_folders` where the writes of the two pointers are the ones that are given: a test gives its own, which refuse a write as a pointer that a program holds does, so that a refusal can be made to come at each of them.
fn back_folders_with(
    install: &Install,
    here: &str,
    before: &str,
    start: &dyn Fn(&Install) -> Result<(), String>,
    write: &dyn Fn(&Path, &[u8]) -> std::io::Result<()>,
) -> Result<(), String> {
    let put = |name: &str, text: Option<String>| -> std::io::Result<()> {
        let text = text.ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "not the name of a build's folder"))?;
        write(&install.root().join(name), text.as_bytes())
    };
    let point = |name: &str, version: &str| put(name, win_install::pointer_text(version));
    point(win_install::CURRENT, before).map_err(|error| tr_f!("the earlier version could not be made current: {why}", why = crate::io_words::why(&error)))?;
    if let Err(error) = point(win_install::PREVIOUS, here) {
        crate::window_log::note(&format!("the earlier version is current, and the one before it could not be noted: {}", crate::io_words::why(&error)));
    }
    let switched = win_install::beside::pointers(install);
    if install.current().as_deref() != Some(before) {
        return Err(tr!("the earlier version can no longer be checked").to_string());
    }
    match start(install) {
        Ok(()) => Ok(()),
        Err(words) => {
            let failure = tr_f!("{words}. The earlier version was not started", words = words.trim_end_matches('.'));
            // A second window or Setup may have made a newer choice while the launcher was starting.
            if win_install::beside::pointers(install) != switched {
                return Err(failure);
            }
            // Put back in the order that no stop between two writes leaves a pointer naming one build twice or the earlier build forgotten: `previous` first, with the earlier build kept on its second line
            // (`way_back_text`, which `Install::previous` reads where `previous` and `current` name one build), then `current`, then `previous` on one line. A write that is refused (a program holds the
            // pointer) ends the put back where it stands: the ones after it would take the way back away, and the pointers that stand name both builds, whichever of them is current.
            let put_back = put(win_install::PREVIOUS, win_install::way_back_text(here, Some(before)))
                .and_then(|()| point(win_install::CURRENT, here))
                .and_then(|()| point(win_install::PREVIOUS, before));
            if let Err(error) = put_back {
                crate::window_log::note(&format!("the earlier version was not started, and the pointers could not all be put back as they were: {}", crate::io_words::why(&error)));
            }
            Err(failure)
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod windows_tests;
#[cfg(test)]
mod failed_unpack_tests;
#[cfg(test)]
mod cut_pointer_tests;
#[cfg(test)]
mod put_back_tests;
#[cfg(all(test, unix))]
mod mac_story_tests;
