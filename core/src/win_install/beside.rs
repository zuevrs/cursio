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

pub(super) mod recovery;
mod trial;
pub use trial::{Startup, healthy, startup};

use super::says::{self, Language, Said};
use super::{Applied, CURRENT, EXE, Install, PREVIOUS, STUB, Writer, version_that_runs, way_back_text};
use crate::io_words;
use crate::update_check::lineage::Origin;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;

/// The install that the program at `exe` belongs to, when it is one that can take a build beside it: `exe` is `<root>\<build>\cursio.exe`, and the small program and the pointer stand in
/// `<root>`. A program that is run from a build folder (`target\release`) or from anywhere else has none, and its window says nothing of updating itself.
pub fn install_around(exe: &Path) -> Option<Install> {
    let root = exe.parent()?.parent()?;
    let version = version_that_runs(root, exe)?;
    let mut install = Install::at(root);
    let program = install.local_program(&version)?;
    let origin = Origin::read(root, &program)?;
    install.running = Some((version, origin));
    [STUB, CURRENT].into_iter().all(|name| super::plain_file(&root.join(name))).then_some(install)
}

impl Install {
    // Called with the writer held. A cut after switching may already point at
    // the requested build, but only with this window's build as its way back.
    pub(super) fn check_running(&self, target: &str) -> std::io::Result<()> {
        let Some((source, origin)) = &self.running else { return Ok(()) };
        recovery::recover(self)?;
        let active = self.current().ok_or(std::io::ErrorKind::NotFound)?;
        let retry = active.eq_ignore_ascii_case(target) && self.previous().is_some_and(|back| back.eq_ignore_ascii_case(source));
        if (active.eq_ignore_ascii_case(source) || retry)
            && self.local_program(source).is_some_and(|exe| origin.matches(self.root(), &exe))
        {
            return Ok(());
        }
        Err(std::io::Error::other(tr!("This installation changed. Reopen Cursio from its current folder before updating.")))
    }
}

/// The install of the program that runs now, on Windows (`install_around` of its own file); no other system has one.
pub fn this_install() -> Option<Install> {
    if !cfg!(windows) {
        return None;
    }
    let install = install_around(&std::env::current_exe().ok()?)?;
    // A held pointer can be retried by check_running after startup.
    let _ = recovery::before_open(&install);
    Some(install)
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
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && install.local_program(version).is_some() => Ok(()),
        Err(error) => Err(io_words::why(&error)),
    }
}

/// Takes away the folder of a build that did not pass its check, so that the next try opens the zip again and does not meet the same folder. The build that is current or
/// was before it is never taken away, and a program that runs cannot be (its folder is then left as it was, as `Install::apply` leaves one).
fn discard(install: &Install, version: &str, _writer: &Writer) {
    let Ok(snapshot) = checked_pointers(install) else { return };
    if [snapshot.ran, snapshot.way_back].into_iter().flatten().any(|name| name.eq_ignore_ascii_case(version)) {
        return;
    }
    if super::is_version(version) {
        install.take_away(version);
    }
}

/// Asks the program in the folder of `version` who it is (`ask`: `says::ask`, or a test's own answer), and compares the language it speaks with `ours`. A build that is not
/// there, that cannot say, or that names another version than the one that was meant is no build to start: it is taken away, and the words say why.
#[cfg(any(test, test_support))]
pub fn check(install: &Install, version: &str, ours: u32, ask: impl FnOnce(&Path) -> Result<Said, String>) -> Result<Checked, String> {
    check_restart(install, version, ours, ask).map(|(checked, _)| checked)
}

/// Keep the program that answered bound to the card until the writer is taken again.
pub fn check_restart(install: &Install, version: &str, ours: u32, ask: impl FnOnce(&Path) -> Result<Said, String>) -> Result<(Checked, Origin), String> {
    // A delayed failed probe must never discard a replacement from another try.
    let writer = install.writer().map_err(|error| io_words::why(&error))?;
    install.check_running(version).map_err(|error| io_words::why(&error))?;
    let missing = || tr_f!("the new build {version} is not in its folder", version = version);
    let exe = install.local_program(version).ok_or_else(missing)?;
    let origin = Origin::read(install.root(), &exe).ok_or_else(missing)?;
    let answer = ask(&exe);
    if !origin.matches(install.root(), &exe) {
        return Err(missing());
    }
    let said = answer.and_then(|said| {
        if said.version == version { Ok(said) } else { Err(tr_f!("the program in the folder of {version} says it is {said}", version = version, said = said.version)) }
    });
    match said {
        Ok(said) => Ok((Checked { version: version.to_string(), language: says::compare(said.wire, ours) }, origin)),
        Err(words) => {
            discard(install, version, &writer);
            Err(words)
        }
    }
}

#[cfg(any(test, test_support))]
pub fn switch(install: &Install, version: &str) -> Result<Applied, String> {
    switch_for_restart(install, version).map(|(_, applied)| applied)
}

#[cfg(any(test, test_support))]
pub fn switch_for_restart(install: &Install, version: &str) -> Result<(Pointers, Applied), String> {
    begin_restart(install, version).map(|(restart, applied)| (restart.before.clone(), applied))
}

/// Keep the same writer across the background switch, the window's last
/// check and the result of the launcher. A dropped window hands the
/// selection back while it still owns the writer.
pub struct Restart {
    install: Install,
    version: String,
    before: Pointers,
    verified: Option<Origin>,
    decision: Mutex<Decision>,
    receipt: Option<Vec<u8>>,
    _writer: Writer,
}

#[derive(PartialEq, Eq)]
enum Decision {
    Waiting,
    Refused,
    Finished,
}

impl Restart {
    pub fn give_back(&self) -> Result<(), String> {
        let mut decision = self.decision.lock().unwrap_or_else(|error| error.into_inner());
        if *decision == Decision::Finished {
            return Ok(());
        }
        // Refusal is final even when the pointer replacement has to wait.
        *decision = Decision::Refused;
        if self.receipt.as_deref().is_some_and(|record| !recovery::owns(&self.install, record)) {
            return Err(io_words::why(&std::io::ErrorKind::InvalidData.into()));
        }
        restore(&self.install, &self.before, &self.version)?;
        *decision = Decision::Finished;
        if let Some(record) = &self.receipt {
            recovery::finish(&self.install, record).map_err(|error| io_words::why(&error))?;
        }
        Ok(())
    }

    /// The stub exits after spawning the selected program. Keep the writer
    /// until it has read current and reported whether that spawn succeeded.
    pub fn launch(self) -> Result<(), String> {
        self.launch_with(Command::status)
    }

    pub(super) fn launch_with(mut self, run: impl FnOnce(&mut Command) -> std::io::Result<std::process::ExitStatus>) -> Result<(), String> {
        let allowed = *self.decision.get_mut().unwrap_or_else(|error| error.into_inner()) == Decision::Waiting;
        let launch = || {
            if !allowed
                || self.receipt.as_deref().is_some_and(|record| !recovery::owns(&self.install, record))
                || self.install.current().as_deref() != Some(self.version.as_str())
                || self.verified.as_ref().is_none_or(|origin| {
                    self.install.local_program(&self.version).is_none_or(|exe| !origin.matches(self.install.root(), &exe))
                })
            {
                return Err(io_words::why(&std::io::ErrorKind::InvalidData.into()));
            }
            if let Some(record) = &self.receipt {
                trial::prepare(&self.install, record, &self.version).map_err(|error| io_words::why(&error))?;
            }
            start_with(&self.install, run).inspect_err(|_| {
                if self.receipt.is_some() {
                    let _ = trial::clear(&self.install);
                }
            })
        };
        launch().map_err(|reason| self.failed_restart(reason))?;
        // Never run cancellation on Drop once the stub has reported success.
        *self.decision.get_mut().unwrap_or_else(|error| error.into_inner()) = Decision::Finished;
        if let Some(record) = &self.receipt {
            let _ = recovery::commit(&self.install, record);
        }
        Ok(())
    }

    pub fn failed_restart(&self, reason: String) -> String {
        match self.give_back() {
            Ok(()) => reason,
            Err(stuck) => format!("{reason}\n{stuck}"),
        }
    }
}

impl Drop for Restart {
    fn drop(&mut self) {
        // A cancelled background task may never return to the window.
        if self.receipt.is_some() {
            let _ = self.give_back();
        }
    }
}

/// Makes the build of `version` current: `previous` names the one that was, and the builds that the planner of a Computer's update takes away are removed, but not one
/// that runs. The pointer is written whole, so that it names the old build or the new one and never half of either. It is not written at all where the small program that starts the
/// build is not beside the builds: the restart that follows is that program's start, the pointer decides what every later start is (a double-click, the Start menu, a link), and a card that says the
/// restart could not be made, over a pointer that already names the new build, leaves a person on a build that nothing was said of.
#[cfg(any(test, test_support))]
pub fn begin_restart(install: &Install, version: &str) -> Result<(Restart, Applied), String> {
    let candidate = install.local_program(version).and_then(|exe| Origin::read(install.root(), &exe));
    begin_checked(install, version, candidate.as_ref())
}

pub fn begin_checked(install: &Install, version: &str, verified: Option<&Origin>) -> Result<(Restart, Applied), String> {
    let writer = install.writer().map_err(|error| io_words::why(&error))?;
    if let Some(origin) = verified {
        if install.local_program(version).is_none_or(|exe| !origin.matches(install.root(), &exe)) {
            return Err(tr_f!("the new build {version} is not in its folder", version = version));
        }
    } else if install.running.is_some() {
        return Err(io_words::why(&std::io::ErrorKind::InvalidData.into()));
    }
    if !super::plain_file(&install.stub()) {
        return Err(no_small_program());
    }
    install.check_running(version).map_err(|error| io_words::why(&error))?;
    let before = checked_pointers(install).map_err(|error| io_words::why(&error))?;
    // A restart from the window always has a running build to restore.
    if before.ran.as_deref().and_then(|name| install.local_program(name)).is_none() {
        return Err(io_words::why(&std::io::Error::from(std::io::ErrorKind::NotFound)));
    }
    let plan = install.plan(version)?;
    let switched = before.ran.as_deref().is_some_and(|ran| !ran.eq_ignore_ascii_case(version));
    let receipt = if switched && install.running.is_some() {
        Some(recovery::remember(install, &before, version).map_err(|error| io_words::why(&error))?)
    } else {
        None
    };
    let applied = install.apply_locked(&plan, &writer).map_err(|error| {
        // The first write may have survived a failed replacement of current.
        if receipt.is_some() {
            let _ = recovery::recover(install);
        }
        io_words::why(&error)
    })?;
    let restart = Restart {
        install: install.clone(),
        version: version.to_owned(),
        before,
        verified: verified.cloned(),
        receipt,
        decision: Mutex::new(Decision::Waiting),
        _writer: writer,
    };
    Ok((restart, applied))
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
    let read = |name: &str| install.read_record(name).ok().flatten();
    Pointers { current: read(CURRENT), previous: read(PREVIOUS), ran: install.current(), way_back: install.previous() }
}

// A sharing violation is not an absent pointer. Never discard a build or
// overwrite the only rollback record if either pointer could not be read.
fn checked_pointers(install: &Install) -> std::io::Result<Pointers> {
    let current = install.read_record(CURRENT)?;
    let previous = install.read_record(PREVIOUS)?;
    let ran = current.as_deref().map(|bytes| super::read_pointer(bytes).ok_or(std::io::ErrorKind::InvalidData)).transpose()?;
    let way_back = previous.as_deref().and_then(|bytes| {
        let first = super::read_pointer(bytes)?;
        if ran.as_ref().is_some_and(|active| active.eq_ignore_ascii_case(&first)) {
            return super::read_older(bytes).or(Some(first));
        }
        Some(first)
    });
    Ok(Pointers { current, previous, ran, way_back })
}

#[cfg(any(test, test_support))]
pub fn give_back(install: &Install, was: &Pointers, version: &str) -> Result<(), String> {
    let _writer = install.writer().map_err(|error| io_words::why(&error))?;
    restore(install, was, version)
}

/// Gives the pointers back as `was` had them, where the restart that `switch` made `version` current for does not go on (the last look before anything is ended or started
/// refused it): the next start, by a double-click, the Start menu or a link, is then the build that ran, with the way back that it had, and not a build that was never started.
/// A pointer that something else has moved since (a setup, the update of a second window) is a newer change, and is left as it is.
///
/// The order keeps the build that ran named at every step, as `Install::apply` does: `previous` first, naming it and keeping the build before it on a second line
/// (`way_back_text`, which `Install::previous` reads where `current` names the build that `previous` names), then `current`, then `previous` as it was. A write that a program
/// refuses ends it where it stands, with `current` whole, and says why. A `previous` that cannot be written as it was, at the end, is left as the first write made it: it names the
/// build that runs and keeps the way back that it had, which reads the same. The folders of the builds are not touched (what the switch took away is not brought back).
fn restore(install: &Install, was: &Pointers, version: &str) -> Result<(), String> {
    // A retry into the already active build made no switch to undo.
    if was.ran.as_deref().is_some_and(|ran| ran.eq_ignore_ascii_case(version)) {
        return Ok(());
    }
    let words = |error: &std::io::Error| tr_f!("the earlier version could not be made current: {why}", why = io_words::why(error));
    let now = checked_pointers(install).map_err(|error| words(&error))?;
    let (Some(ran), Some(current)) = (was.ran.as_deref(), was.current.as_deref()) else { return Ok(()) };
    let Some(kept) = way_back_text(ran, was.way_back.as_deref()) else { return Ok(()) };
    // Only the two-line intermediate belongs to us once current is back.
    let returned = now.current == was.current && now.previous.as_deref() == Some(kept.as_bytes());
    if !returned && now.ran.as_deref() != Some(version) {
        return Ok(());
    }
    if !returned && now.way_back != was.ran {
        return if install.running.is_some() { Err(words(&std::io::ErrorKind::InvalidData.into())) } else { Ok(()) };
    }
    if install.local_program(ran).is_none() {
        return Err(tr_f!("the new build {version} is not in its folder", version = ran));
    }
    let write = |name: &str, bytes: &[u8]| {
        crate::atomic_file::write(&install.root().join(name), bytes, crate::atomic_file::Mode::Usual).map_err(|error| words(&error))
    };
    if now.previous.as_deref() != Some(kept.as_bytes()) {
        if install.running.is_some() && now.previous != super::pointer_text(ran).map(String::into_bytes) {
            return Err(words(&std::io::ErrorKind::InvalidData.into()));
        }
        write(PREVIOUS, kept.as_bytes())?;
    }
    if !returned {
        write(CURRENT, current)?;
    }
    match &was.previous {
        Some(bytes) if bytes == kept.as_bytes() => Ok(()),
        Some(bytes) => write(PREVIOUS, bytes),
        None => std::fs::remove_file(install.root().join(PREVIOUS)).map_err(|error| words(&error)),
    }?;
    Ok(())
}

#[cfg(any(test, test_support))]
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

/// Wait only for the launcher, never for the window. A successful CreateProcess
/// for the launcher can still be followed by a refusal to run the selected build.
pub fn start(install: &Install) -> Result<(), String> {
    recovery::before_open(install).map_err(|error| io_words::why(&error))?;
    start_with(install, Command::status)
}

fn start_with(install: &Install, run: impl FnOnce(&mut Command) -> std::io::Result<std::process::ExitStatus>) -> Result<(), String> {
    if !super::plain_file(&install.stub()) {
        return Err(no_small_program());
    }
    if install.current().is_none() {
        return Err(io_words::not_started(EXE, &std::io::Error::from(std::io::ErrorKind::NotFound)));
    }
    let status = run(&mut start_command(install)).map_err(|error| io_words::not_started(STUB, &error))?;
    if !status.success() {
        return Err(io_words::not_started(EXE, &std::io::Error::other(status.to_string())));
    }
    Ok(())
}

#[cfg(test)]
mod late_refusal_tests;
#[cfg(test)]
mod recovery_tests;
#[cfg(test)]
mod trial_tests;
