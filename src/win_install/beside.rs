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
use super::{Applied, CURRENT, Install, STUB, version_that_runs};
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
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(io_words::why(&error)),
    }
}

/// Takes away the folder of a build that did not pass its check, so that the next try opens the zip again and does not meet the same folder. The build that is current or
/// was before it is never taken away, and a program that runs cannot be (its folder is then left as it was, as `Install::apply` leaves one).
fn discard(install: &Install, version: &str) {
    if install.current().as_deref() == Some(version) || install.previous().as_deref() == Some(version) {
        return;
    }
    let Some(exe) = install.exe(version) else { return };
    if std::fs::remove_file(&exe).is_ok()
        && let Some(folder) = exe.parent()
    {
        let _ = std::fs::remove_dir_all(folder);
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

/// Makes the build of `version` current: `previous` names the one that was, and the builds that the planner of a Computer's update takes away are removed, but not one
/// that runs. The pointer is written whole, so that it names the old build or the new one and never half of either. It is not written at all where the small program that starts the
/// build is not beside the builds: the restart that follows is that program's start, the pointer decides what every later start is (a double-click, the Start menu, a link), and a card that says the
/// restart could not be made, over a pointer that already names the new build, leaves a person on a build that nothing was said of.
pub fn switch(install: &Install, version: &str) -> Result<Applied, String> {
    if !install.stub().is_file() {
        return Err(no_small_program());
    }
    let plan = install.plan(version)?;
    install.apply(&plan).map_err(|error| io_words::why(&error))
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
