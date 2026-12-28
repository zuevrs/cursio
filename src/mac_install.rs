//! The update that a window makes of itself on a Mac: the new Cursio is taken out of the dmg that the download kept, checked, put in the place of the one that runs, and started when
//! this window has ended. It is the line that `win_install` makes on Windows, with a bundle where Windows has folders of builds, and the steps are as small and as separate:
//!
//! 1. `running` says where the build that runs stands (`Running`): in an app that this person can replace, or in one of the places that cannot be (a build run from `target/`, a disk
//!    image, the temporary place macOS runs a downloaded app from, a folder that cannot be written, another disk than Cursio's own folder). Only the first has any of what follows.
//! 2. `stage` opens the dmg (`hdiutil attach -nobrowse -readonly`), copies the one app in it out beside the others in Cursio's own folder (`ditto`), and lets the image go.
//! 3. `check` reads the `Info.plist` of the copy, asks its program who it is (`win_install::says`, the one question and the one comparison of the language that Windows asks) and
//!    takes the copy away when it is not the build that was meant.
//! 4. `replace` puts the copy in the place of the app that runs, in one exchange where the disk can, and keeps the old app for a way back (`updates/install/previous`); `undo` puts it back. The window looks
//!    first that the place still holds the app that runs (`still_stands`): an app that was moved or another one put there is not exchanged. The window replaces with `replace_keeping`, which puts the way back
//!    of the update before this one aside until the new build has come up, so that an update that is put back, or whose build does not come up, has taken nothing away.
//! 5. `relaunch::start` starts a small detached `sh` that waits for this window to end, opens the new app, and, if the new build does not say that it came up, puts the old one back
//!    and leaves a sentence for the next start of the old build to tell.
//!
//! Everything it keeps is in `updates/install/` of Cursio's own folder (`install_dir`): the stage, the way back, the marker of a start under way and the note of one that failed.
//! The folder is on the disk of the app (checked first, `Running::OtherDisk`), because every step that matters is a rename. Nothing here writes into the app that runs: a rename leaves
//! its files as they were, so the process that runs from it is not hurt, which a copy over it would do. Nothing calls `xattr`: a file that `curl` fetched carries no quarantine, and what
//! `ditto` copies out of the dmg has what the dmg's files have.
//!
//! The programs it starts (`hdiutil`, `ditto`, `open`, `sh`) are told in `Programs`, found as `curl` is (`agents::on_path`), so a test and a script put stand-ins first on the PATH.

use crate::update_check::download;
use crate::win_install::beside::Checked;
use crate::win_install::says::{self, Said};
use std::path::{Path, PathBuf};

mod image;
pub mod offer;
mod plist;
pub mod place;
mod relaunch;
mod restart;
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use restart::{Restart, Verified, check_restart};
mod running;
pub mod standing;
mod stands;
mod swap;
#[cfg(test)]
mod check_tests;
#[cfg(all(test, unix))]
pub(crate) mod kit;
#[cfg(test)]
mod image_tests;
#[cfg(test)]
mod offer_tests;
#[cfg(all(test, unix))]
mod place_tests;
#[cfg(test)]
mod plist_tests;
#[cfg(all(test, unix))]
mod relaunch_changes_tests;
#[cfg(test)]
mod relaunch_tests;
#[cfg(test)]
mod reopen_tests;
#[cfg(test)]
mod running_tests;
#[cfg(test)]
mod standing_tests;
#[cfg(all(test, unix))]
mod stands_tests;
#[cfg(test)]
mod swap_tests;
#[cfg(all(test, target_os = "macos"))]
mod real_tools_tests;

// The window (`workspace/update_window/mac.rs`) is the one caller of most of what follows: a headless build of the tests has no window, and is told not to count these as unused.
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use image::{Programs, stage};
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use relaunch::{bring_forward, came_up, open_again, take_note};
#[allow(unused_imports)]
pub use relaunch::start;
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use running::{Running, here, running, stays};
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use stands::still_stands;
#[cfg(feature = "gui")]
pub(crate) use stands::{check_origin, retry_place};
#[cfg(all(test, feature = "gui", unix))]
pub(crate) use stands::origin_of;
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use swap::{Replaced, replace};
#[allow(unused_imports)]
pub use swap::replace_keeping;

#[cfg(test)]
mod rollback_integrity_tests;

/// Manual recovery shares the stage with the update window. The verified
/// restart guard already holds this lock and uses swap::undo_verified.
pub fn undo(root: &Path, app: &Path, version: &str, replaced: &Replaced) -> Result<(), String> {
    let _turn = restart::turn(root)?;
    available(root)?;
    if !valid_version(version) || (previous_of(root, app).as_ref() != Some(&replaced.previous)
        && staged(root, app, version).as_ref() != Some(&replaced.previous))
    {
        return Err(tr!("the earlier version can no longer be checked").to_string());
    }
    swap::undo(root, app, version, replaced)
}

/// The name of the folder in `updates` that holds what an install keeps. `download::tidy` and `download::clear` leave it alone: they empty `updates` as soon as the build that runs is the
/// newest, which is the moment after a good update, and the old build in it is the way back.
pub const INSTALL: &str = download::INSTALL_DIR;

/// What the bundle of Cursio says it is (`bundle.sh`), and so what the copy that is to take its place must say too.
pub const IDENTIFIER: &str = "dev.cursio.terminal";

/// Where an install keeps what it makes, in the folder `root` (Cursio's own: `config::data_dir`).
pub fn install_dir(root: &Path) -> PathBuf {
    download::updates_dir(root).join(INSTALL)
}

/// The folder that the copies are put in, each in a folder of its own named by its version.
fn stage_dir(root: &Path) -> PathBuf {
    install_dir(root).join("stage")
}

/// The folder that the build that was replaced is put in: one build, taken away when the next update comes.
pub fn previous_dir(root: &Path) -> PathBuf {
    install_dir(root).join("previous")
}

/// The file that says a start is under way: the version that is to say it came up. Made before the new build is started, taken away by that build (`came_up`) or by the helper that puts
/// the old build back.
pub fn pending_file(root: &Path) -> PathBuf {
    install_dir(root).join("pending")
}

/// The file that says the last start did not come up: the version that was tried and the sentence that the card tells (`take_note`).
pub fn note_file(root: &Path) -> PathBuf {
    install_dir(root).join("stopped")
}

/// Whether `version` is fit to be the name of a folder: letters, digits and the `.`, `-` and `+` of a version, beginning with a letter or a digit. A version comes from a tag that the
/// network named, so what it holds is never trusted as a place.
pub fn valid_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 64
        && version.starts_with(|c: char| c.is_ascii_alphanumeric())
        && version.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}

/// Where the copy of `version` stands once it is whole: in its own folder of the stage, under the name of the app that runs (so that the exchange puts a bundle of that name in its place).
/// None where the version is not fit to be a folder or `app` has no name.
pub fn staged(root: &Path, app: &Path, version: &str) -> Option<PathBuf> {
    let name = app.file_name()?;
    valid_version(version).then(|| stage_dir(root).join(version).join(name))
}

/// Where the build that was replaced stands, under the name of the app.
pub fn previous_of(root: &Path, app: &Path) -> Option<PathBuf> {
    Some(previous_dir(root).join(app.file_name()?))
}

/// What the program of a copy is called, from its `Info.plist` (`CFBundleExecutable`), and that nothing in the name can lead out of `Contents/MacOS`.
fn executable_name(info: &str) -> Result<String, String> {
    let name = plist::string_of(info, "CFBundleExecutable").unwrap_or_else(|| "cursio".to_string());
    if name.is_empty() || name.contains('/') || name.starts_with('.') {
        return Err(tr!("the new Cursio names no program that can be started").to_string());
    }
    Ok(name)
}

/// A cached copy can outlive the window that made it. Never follow a redirected stage into another app.
fn real_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|meta| meta.is_dir())
}

fn whole_copy(root: &Path, app: &Path, version: &str) -> Option<PathBuf> {
    let copy = staged(root, app, version)?;
    (real_folder(&install_dir(root)) && real_folder(&stage_dir(root)) && real_folder(copy.parent()?) && real_folder(&copy)).then_some(copy)
}

/// A failed check may discard only its own copy, after recovering an interrupted backup.
fn discard(root: &Path, app: &Path, version: &str) {
    if available(root).is_err() || restore_backup(root, version).is_err() {
        return;
    }
    if let Some(copy) = whole_copy(root, app, version) {
        let _ = std::fs::remove_dir_all(&copy);
        let _ = std::fs::remove_dir(stage_dir(root).join(version));
    }
}

/// Where the way back that an earlier update kept waits while the update of `version` is not yet the app that runs: in the folder of its copy, so that whatever takes the copy away takes this away too.
fn held_of(root: &Path, version: &str) -> Option<PathBuf> {
    valid_version(version).then(|| stage_dir(root).join(version).join("older"))
}

/// Puts the way back that an earlier update kept aside, for the update of `version` that the steps after it can still put back (`replace_keeping`), so that an update that is put back has taken nothing away.
fn put_aside(root: &Path, version: &str) -> std::io::Result<bool> {
    let Some(held) = held_of(root, version) else { return Ok(false) };
    let previous = previous_dir(root);
    if !has_backup(root)? {
        return Ok(false);
    }
    if held.try_exists()? {
        std::fs::remove_dir_all(&held)?;
    }
    place::rename_free(&previous, &held)?;
    Ok(true)
}

fn has_backup(root: &Path) -> std::io::Result<bool> {
    if previous_dir(root).is_symlink() {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    match std::fs::read_dir(previous_dir(root)) {
        Ok(mut entries) => Ok(entries.next().transpose()?.is_some()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// A crash can leave the only backup in the stage. Never overwrite a newer backup.
fn restore_backup(root: &Path, version: &str) -> std::io::Result<()> {
    let Some(held) = held_of(root, version) else { return Ok(()) };
    if !real_folder(&install_dir(root)) || !real_folder(&stage_dir(root)) || !real_folder(&stage_dir(root).join(version)) {
        if install_dir(root).is_symlink() || stage_dir(root).is_symlink() || stage_dir(root).join(version).is_symlink() {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        return Ok(());
    }
    if interrupted_move(&stage_dir(root).join(version))? {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    swap::recover_exchange(root, version)?;
    match held.symlink_metadata() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Ok(meta) if meta.is_dir() => {}
        _ => return Err(std::io::ErrorKind::InvalidData.into()),
    }
    let previous = previous_dir(root);
    if has_backup(root)? {
        // An unrelated entry (even a single file) cannot stand in for
        // the bundle that would disappear when this stage is swept.
        for entry in std::fs::read_dir(&held)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() || !real_folder(&previous.join(entry.file_name())) {
                return Err(std::io::ErrorKind::AlreadyExists.into());
            }
        }
        return Ok(());
    }
    if previous.try_exists()? {
        std::fs::remove_dir(&previous)?;
    }
    place::rename_free(&held, &previous)
}

fn bring_back(root: &Path, version: &str) {
    let _ = restore_backup(root, version);
}

fn available(root: &Path) -> Result<(), String> {
    let pending = pending_file(root);
    let meta = match pending.symlink_metadata() {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(crate::io_words::why(&error)),
    };
    // The helper waits two minutes for quit and one for launch. An abandoned marker
    // must not disable later updates forever. Retire it before reusing the stage.
    let age = meta.modified().ok().and_then(|time| time.elapsed().ok());
    if meta.is_file() && age.is_some_and(|age| age.as_secs() > 300) {
        return std::fs::remove_file(pending).map_err(|error| crate::io_words::why(&error));
    }
    Err(tr!("another window is putting the new Cursio in its folder, and it has not ended").to_string())
}

/// The detached rollback may need a temporary third name for a bundle.
/// No source identity survives an interrupted helper here. Preserve it in place.
fn interrupted_move(folder: &Path) -> std::io::Result<bool> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.path().extension().is_some_and(|ext| ext == "moving") {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Both image installation and in-place updates sweep the stage under the same lock.
fn prepare_sweep(root: &Path) -> Result<(), String> {
    let why = |error| crate::io_words::why(&error);
    // Current markers include a bundle identity. A helper may need even an empty stage
    // for rollback. Older, version-only markers stay available for the legacy handshake.
    let pending = pending_file(root);
    match pending.symlink_metadata() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Ok(meta) if meta.is_file() && crate::os_fs::read_text_up_to(&pending, 256).is_some_and(|text| valid_version(text.trim())) => {}
        _ => available(root)?,
    }
    if install_dir(root).is_symlink() || stage_dir(root).is_symlink() || (!real_folder(&stage_dir(root)) && stage_dir(root).try_exists().map_err(why)?) {
        return Err(why(std::io::ErrorKind::InvalidData.into()));
    }
    let entries = match std::fs::read_dir(stage_dir(root)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(why(error)),
    };
    for entry in entries {
        let entry = entry.map_err(why)?;
        if !entry.file_type().map_err(why)?.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let Some(version) = name.to_str() else { continue };
        let Some(held) = held_of(root, version) else { continue };
        let interrupted = match entry.path().join(".exchange").symlink_metadata() {
            Ok(_) => true,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
            Err(error) => return Err(why(error)),
        };
        if interrupted || held.is_symlink() || held.try_exists().map_err(why)? || interrupted_move(&entry.path()).map_err(why)? {
            available(root)?;
            restore_backup(root, version).map_err(why)?;
        }
    }
    Ok(())
}

/// Takes away what `put_aside` kept for the update of `version`, whose new build came up: one way back is kept, and it is the build that ran.
fn let_go(root: &Path, version: &str) {
    if let Some(held) = held_of(root, version).filter(|_| real_folder(&install_dir(root)) && real_folder(&stage_dir(root)) && real_folder(&stage_dir(root).join(version))) {
        let _ = std::fs::remove_dir_all(held);
    }
}

/// Reads what the copy of `version` says it is, and asks its program (`ask`: `says::ask`, or a test's own answer), and compares the language it speaks with `ours`. A copy that is not there, that
/// is another app or another version than the one that was meant, or that cannot say who it is, is no build to start: it is taken away, and the words say why.
pub fn check(root: &Path, app: &Path, version: &str, ours: u32, ask: impl FnOnce(&Path) -> Result<Said, String>) -> Result<Checked, String> {
    let _turn = restart::turn(root)?;
    check_locked(root, app, version, ours, ask)
}

fn check_locked(root: &Path, app: &Path, version: &str, ours: u32, ask: impl FnOnce(&Path) -> Result<Said, String>) -> Result<Checked, String> {
    available(root)?;
    // Undo may have exchanged the bundles but failed to move the candidate
    // out of previous. Reconcile under the lock before requiring its cache name.
    restore_backup(root, version).map_err(|error| crate::io_words::why(&error))?;
    let copy = whole_copy(root, app, version).ok_or_else(|| tr_f!("the new build {version} is not in its folder", version = version))?;
    let original = standing::identity_of(&copy);
    let mut changed = false;
    let said = read_copy(&copy, app, version).and_then(|program| {
        let fingerprint = || {
            let stamp = relaunch::build_id(&copy).map_err(|error| crate::io_words::why(&error))?;
            let digest = crate::win_install::update_digest(&program).map_err(|error| crate::io_words::why(&error))?;
            Ok::<_, String>((stamp, digest))
        };
        let before = fingerprint()?;
        let answer = ask(&program);
        if fingerprint().ok().as_ref() != Some(&before) {
            changed = true;
            return Err(tr_f!("the new build {version} is not in its folder", version = version));
        }
        answer
    }).and_then(|said| {
        if said.version == version {
            Ok(said)
        } else {
            Err(tr_f!("the program in the folder of {version} says it is {said}", version = version, said = said.version))
        }
    });
    match said {
        Ok(said) => Ok(Checked { version: version.to_string(), language: says::compare(said.wire, ours) }),
        Err(words) => {
            if !changed && original.is_some() && original == standing::identity_of(&copy) {
                discard(root, app, version);
            }
            Err(words)
        }
    }
}

/// What the `Info.plist` of the copy says, set against what the build that was meant and the app that runs are: the version that was meant, and the identifier of the app that runs (its
/// own when it can be read, and `IDENTIFIER` otherwise, so that another app is never put where Cursio is). Gives the program to ask.
fn read_copy(copy: &Path, app: &Path, version: &str) -> Result<PathBuf, String> {
    let info_path = copy.join("Contents").join("Info.plist");
    if !real_folder(&copy.join("Contents")) || !info_path.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
        return Err(tr!("the new Cursio has no readable Info.plist").to_string());
    }
    let info = crate::os_fs::read_text_up_to(&info_path, 1 << 20).ok_or_else(|| tr!("the new Cursio has no readable Info.plist").to_string())?;
    let said = plist::string_of(&info, "CFBundleShortVersionString").unwrap_or_default();
    if said != version {
        return Err(tr_f!("the new Cursio says it is {said}, not {version}", said = if said.is_empty() { "nothing" } else { said.as_str() }, version = version));
    }
    let ours = crate::os_fs::read_text_up_to(&app.join("Contents").join("Info.plist"), 1 << 20)
        .and_then(|own| plist::string_of(&own, "CFBundleIdentifier"))
        .unwrap_or_else(|| IDENTIFIER.to_string());
    if plist::string_of(&info, "CFBundleIdentifier").as_deref() != Some(ours.as_str()) {
        return Err(tr!("the new app is not Cursio").to_string());
    }
    let program = copy.join("Contents").join("MacOS").join(executable_name(&info)?);
    if real_folder(&copy.join("Contents").join("MacOS")) && program.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
        Ok(program)
    } else {
        Err(tr!("the new Cursio has no program in it").to_string())
    }
}
