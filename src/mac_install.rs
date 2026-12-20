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
pub use relaunch::{bring_forward, came_up, open_again, start, take_note};
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use running::{Running, here, running, stays};
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use stands::still_stands;
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub use swap::{Replaced, replace, replace_keeping, undo};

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

/// Takes away the copy of `version`, so that the next try copies it again and does not meet the same folder. The folder of a version is the copy's own: nothing else is in it.
fn discard(root: &Path, version: &str) {
    if valid_version(version) {
        let _ = std::fs::remove_dir_all(stage_dir(root).join(version));
    }
}

/// Where the way back that an earlier update kept waits while the update of `version` is not yet the app that runs: in the folder of its copy, so that whatever takes the copy away takes this away too.
fn held_of(root: &Path, version: &str) -> Option<PathBuf> {
    valid_version(version).then(|| stage_dir(root).join(version).join("older"))
}

/// Puts the way back that an earlier update kept aside, for the update of `version` that the steps after it can still put back (`replace_keeping`), so that an update that is put back has taken nothing away.
/// What an earlier try put aside is no one's any more and goes first. True where something was put aside; where it cannot be (the copy has no folder, or the disk refuses) it stays where it is, and the
/// replacement takes it away as it always did.
fn put_aside(root: &Path, version: &str) -> bool {
    let Some(held) = held_of(root, version) else { return false };
    let _ = std::fs::remove_dir_all(&held);
    let previous = previous_dir(root);
    if !std::fs::read_dir(&previous).is_ok_and(|mut entries| entries.next().is_some()) {
        return false;
    }
    crate::os_fs::rename_over(&previous, &held).is_ok()
}

/// Gives the way back that `put_aside` kept for the update of `version` back to where a way back is kept: the update was put back, or its new build did not come up and the old one was. A way back that stands
/// there now is the newer one, and is not given up for it.
fn bring_back(root: &Path, version: &str) {
    let Some(held) = held_of(root, version).filter(|held| held.is_dir()) else { return };
    let previous = previous_dir(root);
    // Only a folder with nothing in it is taken away to make room: `remove_dir` refuses one that holds anything, and then the rename refuses too.
    let _ = std::fs::remove_dir(&previous);
    let _ = crate::os_fs::rename_over(&held, &previous);
}

/// Takes away what `put_aside` kept for the update of `version`, whose new build came up: one way back is kept, and it is the build that ran.
fn let_go(root: &Path, version: &str) {
    if let Some(held) = held_of(root, version) {
        let _ = std::fs::remove_dir_all(held);
    }
}

/// Reads what the copy of `version` says it is, and asks its program (`ask`: `says::ask`, or a test's own answer), and compares the language it speaks with `ours`. A copy that is not there, that
/// is another app or another version than the one that was meant, or that cannot say who it is, is no build to start: it is taken away, and the words say why.
pub fn check(root: &Path, app: &Path, version: &str, ours: u32, ask: impl FnOnce(&Path) -> Result<Said, String>) -> Result<Checked, String> {
    let copy = staged(root, app, version).filter(|copy| copy.is_dir()).ok_or_else(|| tr_f!("the new build {version} is not in its folder", version = version))?;
    let said = read_copy(&copy, app, version).and_then(|program| ask(&program)).and_then(|said| {
        if said.version == version {
            Ok(said)
        } else {
            Err(tr_f!("the program in the folder of {version} says it is {said}", version = version, said = said.version))
        }
    });
    match said {
        Ok(said) => Ok(Checked { version: version.to_string(), language: says::compare(said.wire, ours) }),
        Err(words) => {
            discard(root, version);
            Err(words)
        }
    }
}

/// What the `Info.plist` of the copy says, set against what the build that was meant and the app that runs are: the version that was meant, and the identifier of the app that runs (its
/// own when it can be read, and `IDENTIFIER` otherwise, so that another app is never put where Cursio is). Gives the program to ask.
fn read_copy(copy: &Path, app: &Path, version: &str) -> Result<PathBuf, String> {
    let info = crate::os_fs::read_text_up_to(&copy.join("Contents").join("Info.plist"), 1 << 20).ok_or_else(|| tr!("the new Cursio has no readable Info.plist").to_string())?;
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
    if program.is_file() { Ok(program) } else { Err(tr!("the new Cursio has no program in it").to_string()) }
}
