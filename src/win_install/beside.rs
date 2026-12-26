//! The update that a window makes of itself on Windows (build238, item 4): the new build comes in beside the one that runs, answers for itself, and is made current only when the
//! person says so. The steps are small and each can be run on its own, so that the window can say where it has got to and a test can run them in a folder of its own:
//!
//! 1. `put_beside` opens the zip of the release into a folder of its own (`Install::stage_zip`), or finds the folder that an earlier try left whole.
//! 2. `check` asks the new program who it is (`says`): the version it names must be the one that was meant, and the language it speaks is compared with the one that is spoken now, so
//!    that the card can say first when the panes cannot stay.
//! 3. `switch` points `current` at the new folder (and `previous` at the one that was current), by the planner that a Computer's update uses.
//! 4. `start` starts the small program that stands beside the folders of the builds; it starts the build that `current` names, which is the new one.
//!
//! Nothing here ends a window or a session server, and nothing writes to the folder of a build that runs: the launcher and the small program at the root of the install are never
//! written by an update from a window (they are not in what `put_beside` opens), so a release that has to change them says to run the setup again.

use super::says::{self, Language, Said};
use super::{Applied, CURRENT, Install, PREVIOUS, STUB, version_that_runs, way_back_text};
use crate::io_words;
use std::path::Path;
use std::process::{Command, Stdio};

/// The install that the program at `exe` belongs to, when it is one that can take a build beside it: `exe` is `<root>\<build>\cursio.exe`, and the small program and the pointer stand in
/// `<root>`. A program that is run from a build folder (`target\release`) or from anywhere else has none, and its window says nothing of updating itself.
pub fn install_around(exe: &Path) -> Option<Install> {
    let root = exe.parent()?.parent()?;
    version_that_runs(root, exe)?;
    (root.join(STUB).is_file() && root.join(CURRENT).is_file()).then(|| Install::at(root))
}

/// The install of the program that runs now, on Windows (`install_around` of its own file); no other system has one.
pub fn this_install() -> Option<Install> {
    if !cfg!(windows) {
        return None;
    }
    install_around(&std::env::current_exe().ok()?)
}

/// A build that is beside the others and has answered: what the card needs to know before it asks the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub version: String,
    /// Whether the panes that run now can stay when this build is started, or have to end first.
    pub language: Language,
}

/// Puts the build of `version` beside the others by opening `zip` into the folder of its own. A build that is there already is not written over (it may be running, and
/// a Windows would refuse at best): it is the one an earlier try opened, and `check` will say whether it is the one that was meant.
pub fn put_beside(install: &Install, version: &str, zip: &Path) -> Result<(), String> {
    match install.stage_zip(version, zip) {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && install.exe(version).is_some_and(|exe| exe.is_file()) => Ok(()),
        Err(error) => Err(io_words::why(&error)),
    }
}

/// Takes away the folder of a build that did not pass its check, so that the next try opens the zip again and does not meet the same folder. The build that is current or
/// was before it is never taken away, and a program that runs cannot be (its folder is then left as it was, as `Install::apply` leaves one).
fn discard(install: &Install, version: &str) {
    let Ok(_writer) = install.writer() else { return };
    if [install.current(), install.previous()].into_iter().flatten().any(|name| name.eq_ignore_ascii_case(version)) {
        return;
    }
    if super::is_version(version) {
        install.take_away(version);
    }
}

/// Asks the program in the folder of `version` who it is (`ask`: `says::ask`, or a test's own answer), and compares the language it speaks with `ours`. A build that is not
/// there, that cannot say, or that names another version than the one that was meant is no build to start: it is taken away, and the words say why.
pub fn check(install: &Install, version: &str, ours: u32, ask: impl FnOnce(&Path) -> Result<Said, String>) -> Result<Checked, String> {
    let exe = install.exe(version).filter(|exe| exe.is_file()).ok_or_else(|| tr_f!("the new build {version} is not in its folder", version = version))?;
    let said = ask(&exe).and_then(|said| {
        if said.version == version { Ok(said) } else { Err(tr_f!("the program in the folder of {version} says it is {said}", version = version, said = said.version)) }
    });
    match said {
        Ok(said) => Ok(Checked { version: version.to_string(), language: says::compare(said.wire, ours) }),
        Err(words) => {
            discard(install, version);
            Err(words)
        }
    }
}

#[cfg(test)]
pub fn switch(install: &Install, version: &str) -> Result<Applied, String> {
    switch_for_restart(install, version).map(|(_, applied)| applied)
}

/// Makes the build of `version` current: `previous` names the one that was, and the builds that the planner of a Computer's update takes away are removed, but not one
/// that runs. The pointer is written whole, so that it names the old build or the new one and never half of either. It is not written at all where the small program that starts the
/// build is not beside the builds: the restart that follows is that program's start, the pointer decides what every later start is (a double-click, the Start menu, a link), and a card that says the
/// restart could not be made, over a pointer that already names the new build, leaves a person on a build that nothing was said of.
pub fn switch_for_restart(install: &Install, version: &str) -> Result<(Pointers, Applied), String> {
    if !install.stub().is_file() {
        return Err(no_small_program());
    }
    let writer = install.writer().map_err(|error| io_words::why(&error))?;
    let was = pointers(install);
    let plan = install.plan(version)?;
    let applied = install.apply_locked(&plan, &writer).map_err(|error| io_words::why(&error))?;
    Ok((was, applied))
}

/// What the two pointers said before `switch`: the bytes that were in them (none where a pointer was not there) and the builds that they read as (`Install::current`, and
/// `Install::previous`, which reads the way back that a cut kept on a second line), so that `give_back` can write them as they were.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pointers {
    current: Option<Vec<u8>>,
    previous: Option<Vec<u8>>,
    ran: Option<String>,
    way_back: Option<String>,
}

/// The two pointers of `install` as they stand now: asked for before `switch`, to be given back (`give_back`) where the restart that the switch was for does not go
/// on.
pub fn pointers(install: &Install) -> Pointers {
    let read = |name: &str| std::fs::read(install.root().join(name)).ok();
    Pointers { current: read(CURRENT), previous: read(PREVIOUS), ran: install.current(), way_back: install.previous() }
}

/// Gives the pointers back as `was` had them, where the restart that `switch` made `version` current for does not go on (the last look before anything is ended or started
/// refused it): the next start, by a double-click, the Start menu or a link, is then the build that ran, with the way back that it had, and not a build that was never started.
/// A pointer that something else has moved since (a setup, the update of a second window) is a newer change, and is left as it is.
///
/// The order keeps the build that ran named at every step, as `Install::apply` does: `previous` first, naming it and keeping the build before it on a second line
/// (`way_back_text`, which `Install::previous` reads where `current` names the build that `previous` names), then `current`, then `previous` as it was. A write that a program
/// refuses ends it where it stands, with `current` whole, and says why. A `previous` that cannot be written as it was, at the end, is left as the first write made it: it names the
/// build that runs and keeps the way back that it had, which reads the same. The folders of the builds are not touched (what the switch took away is not brought back).
pub fn give_back(install: &Install, was: &Pointers, version: &str) -> Result<(), String> {
    let _writer = install.writer().map_err(|error| io_words::why(&error))?;
    if install.current().as_deref() != Some(version) || install.previous().is_some_and(|name| Some(name) != was.ran) {
        return Ok(());
    }
    let (Some(ran), Some(current)) = (was.ran.as_deref(), was.current.as_deref()) else { return Ok(()) };
    if !install.exe(ran).is_some_and(|exe| exe.is_file()) {
        return Err(tr_f!("the new build {version} is not in its folder", version = ran));
    }
    let Some(kept) = way_back_text(ran, was.way_back.as_deref()) else { return Ok(()) };
    let words = |error: &std::io::Error| tr_f!("the earlier version could not be made current: {why}", why = io_words::why(error));
    let write = |name: &str, bytes: &[u8]| crate::atomic_file::write(&install.root().join(name), bytes, crate::atomic_file::Mode::Usual).map_err(|error| words(&error));
    write(PREVIOUS, kept.as_bytes())?;
    write(CURRENT, current)?;
    let _ = match &was.previous {
        Some(bytes) => write(PREVIOUS, bytes),
        None => std::fs::remove_file(install.root().join(PREVIOUS)).map_err(|error| words(&error)),
    };
    Ok(())
}

/// A failed handoff leaves the window running. Show both failures if the pointer is locked too.
pub fn failed_restart(install: &Install, was: &Pointers, version: &str, reason: String) -> String {
    match give_back(install, was, version) {
        Ok(()) => reason,
        Err(stuck) => format!("{reason}\n{stuck}"),
    }
}

/// The sentence for a small program that is not beside the builds: it is the one file that an update from a window does not bring, and the setup brings it again.
fn no_small_program() -> String {
    tr_f!("{stub} is not beside the builds, so run the setup again", stub = STUB)
}

/// The command that starts the window of the build that is current: the small program that stands beside the folders of the builds, run from there with no word.
pub fn start_command(install: &Install) -> Command {
    let mut command = crate::os_exec::command(install.stub());
    command.current_dir(install.root()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command
}

/// Starts it, and does not wait for it: it starts the window and ends. A small program that is not there is said in words: it is the one file that an update from a window does
/// not bring, and the setup brings it again.
pub fn start(install: &Install) -> Result<(), String> {
    if !install.stub().is_file() {
        return Err(no_small_program());
    }
    start_command(install).spawn().map(drop).map_err(|error| io_words::not_started(STUB, &error))
}

#[cfg(test)]
mod late_refusal_tests;
