//! The step that puts the new app in the place of the one that runs. The app that runs is never deleted: it is kept in `updates/install/previous` as the way back, and what was there from the update before
//! is taken away when the new app is in place, which is what "until the next update comes" means. The update that a window makes of itself can still be put back, so it puts that earlier way back aside
//! instead (`replace_keeping`) and gives it back where the update is put back or its new build does not come up.
//!
//! On macOS both placement and undo require a single exchange. Two renames can strand a bundle
//! if the process dies or the disk refuses both the second move and its compensation. Other
//! platforms exercise the portable rename path. Neither operation writes into a signed bundle.

use super::{bring_back, previous_dir, previous_of, put_aside, staged};
use crate::io_words;
use std::io;
use std::path::{Path, PathBuf};

/// What a replacement did: where the build that ran stands now (its way back).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replaced {
    pub previous: PathBuf,
}

/// The two operations on places that a replacement is made of, so that a test makes either fail where it likes.
pub(super) struct Ops {
    /// Swaps two folders in one step; an error that `cannot_exchange` is the disk's "not this way", and the renames are used instead.
    pub exchange: fn(&Path, &Path) -> io::Result<()>,
    /// Puts a folder where a name is free.
    pub rename: fn(&Path, &Path) -> io::Result<()>,
}

impl Ops {
    pub(super) fn system() -> Ops {
        #[cfg(target_os = "macos")]
        let exchange = |a: &Path, b: &Path| require_exchange(exchange(a, b));
        Ops { exchange, rename }
    }
}

// A live Mac bundle must remain launchable at its original path. Preserve the
// filesystem reason while preventing an unsupported swap from selecting two moves.
#[cfg(any(target_os = "macos", test))]
pub(super) fn require_exchange(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if cannot_exchange(&error) => Err(io::Error::other(error)),
        other => other,
    }
}

/// Puts the folder `from` at the name `to`, which is free.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    super::place::rename_free(from, to)
}

/// Swaps the folders `a` and `b` in one step: each is at the other's place afterwards.
#[cfg(target_os = "macos")]
fn exchange(a: &Path, b: &Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt as _;
    let c = |path: &Path| std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput));
    let (a, b) = (c(a)?, c(b)?);
    // SAFETY: both are NUL-terminated paths that live for the call, and `renamex_np` only reads them.
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// Only a Mac can exchange two folders.
#[cfg(not(target_os = "macos"))]
fn exchange(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

/// Only a missing filesystem capability permits the portable two-rename path.
/// Permission errors, missing paths and full disks must propagate.
pub(super) fn cannot_exchange(error: &io::Error) -> bool {
    if error.kind() == io::ErrorKind::Unsupported {
        return true;
    }
    #[cfg(unix)]
    {
        matches!(error.raw_os_error(), Some(code) if code == libc::ENOTSUP || code == libc::EINVAL)
    }
    #[cfg(windows)]
    {
        false
    }
}

/// The reason of an error of the disk, in words that go after a colon. A rename across two disks has none of its own below, so it is told here.
fn why(error: &io::Error) -> String {
    if error.kind() == io::ErrorKind::CrossesDevices {
        return tr!("the new Cursio and the app are on two disks").to_string();
    }
    io_words::why(error)
}

/// Puts the copy of `version` in the place of `app`, and the app that was there in `previous`. The way back of an earlier update goes once the exchange is made (before the first rename, where the disk
/// cannot exchange). Nothing is changed where the words are an error before the exchange or the first rename; where the second rename fails the app is put back, and the words say so.
pub fn replace(root: &Path, app: &Path, version: &str) -> Result<Replaced, String> {
    replace_with(&Ops::system(), root, app, version)
}

/// `replace` for the update that a window makes of itself, which the steps after it can still put back (`undo`) and whose new build may not come up: the way back that the update before kept is put aside first
/// instead of being taken away, so that an update that is put back has taken nothing away. It is given back where `replace` is refused, where `undo` puts the update back and where the helper that puts the old build
/// back leaves its note (`take_note`), and it goes for good where the new build says it came up (`came_up`) or the stage is swept.
pub fn replace_keeping(root: &Path, app: &Path, version: &str) -> Result<Replaced, String> {
    replace_keeping_with(&Ops::system(), root, app, version)
}

pub(super) fn replace_keeping_with(ops: &Ops, root: &Path, app: &Path, version: &str) -> Result<Replaced, String> {
    // A second press may have passed the window check before the first exchange consumed the copy.
    let _turn = super::restart::turn(root)?;
    keeping_locked(ops, root, app, version)
}

/// Keep files beside the backup out of both the image install's cleanup
/// and the restart's temporary backup, which can later be swept wholesale.
fn preserve_neighbours(previous: &Path, backup: &Path) -> io::Result<()> {
    match previous.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Ok(meta) if meta.is_dir() => {}
        _ => return Err(io::ErrorKind::InvalidData.into()),
    }
    let mut saved: Option<PathBuf> = None;
    for entry in std::fs::read_dir(previous)? {
        let entry = entry?;
        if entry.path() == backup && entry.file_type()?.is_dir() {
            continue;
        }
        let folder = match &saved {
            Some(folder) => folder,
            None => saved.insert(recovery_folder(previous)?),
        };
        super::place::rename_free(&entry.path(), &folder.join(entry.file_name()))?;
    }
    Ok(())
}

fn recovery_folder(previous: &Path) -> io::Result<PathBuf> {
    for index in 1..=u32::MAX {
        let path = previous.with_file_name(format!(".recovered-previous.{index}"));
        match std::fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

pub(super) fn keeping_locked(ops: &Ops, root: &Path, app: &Path, version: &str) -> Result<Replaced, String> {
    super::available(root)?;
    if !super::real_folder(app) {
        return Err(tr_f!("the old Cursio could not be moved aside: {why}", why = why(&io::ErrorKind::NotFound.into())));
    }
    super::restore_backup(root, version).map_err(|error| why(&error))?;
    if super::whole_copy(root, app, version).is_none() {
        return Err(tr_f!("the new build {version} is not in its folder", version = version));
    }
    let backup = previous_of(root, app).ok_or_else(|| why(&io::ErrorKind::InvalidInput.into()))?;
    preserve_neighbours(&previous_dir(root), &backup).map_err(|error| why(&error))?;
    let aside = put_aside(root, version).map_err(|error| why(&error))?;
    let replaced = place_copy(ops, root, app, version, true);
    if aside && replaced.is_err() {
        bring_back(root, version);
    }
    replaced
}

pub(super) fn replace_with(ops: &Ops, root: &Path, app: &Path, version: &str) -> Result<Replaced, String> {
    place_copy(ops, root, app, version, false)
}

fn place_copy(ops: &Ops, root: &Path, app: &Path, version: &str, keeping: bool) -> Result<Replaced, String> {
    let new = super::whole_copy(root, app, version).ok_or_else(|| tr_f!("the new build {version} is not in its folder", version = version))?;
    let backup = previous_of(root, app).ok_or_else(|| tr!("the app has no name to keep it by").to_string())?;
    // The folder of the way back is made before anything moves, so that a place that cannot hold it is told first.
    let previous = previous_dir(root);
    if previous.is_symlink() || !super::real_folder(app) {
        return Err(why(&io::ErrorKind::InvalidInput.into()));
    }
    std::fs::create_dir_all(&previous).map_err(|error| why(&error))?;
    // What the update before this one kept is taken away: one way back is kept, the newest. An update that is refused has not happened, and takes nothing away.
    let empty = || {
        // The window already moved its way back aside. Anything arriving
        // since then belongs to a different attempt, even under the same name.
        if keeping {
            return Ok(());
        }
        preserve_neighbours(&previous, &backup).map_err(|error| why(&error))?;
        match std::fs::remove_dir_all(&backup) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(why(&error)),
        }
    };
    // After an exchange the stage holds the running app until its last rename.
    // Record both identities outside the signed bundle before that crash window.
    let receipt = new.with_file_name(".exchange");
    #[cfg(unix)]
    {
        let old = super::relaunch::build_id(app).or_else(|_| super::relaunch::folder_id(app)).map_err(|error| why(&error))?;
        let copy = super::relaunch::folder_id(&new).map_err(|error| why(&error))?;
        let mut data = format!("{version}\n{old}\n{copy}\n").into_bytes();
        data.extend_from_slice(new.file_name().unwrap_or_default().as_encoded_bytes());
        if !crate::atomic_file::write_new(&receipt, &data, crate::atomic_file::Mode::Usual).map_err(|error| why(&error))? {
            return Err(why(&io::ErrorKind::AlreadyExists.into()));
        }
    }
    let result = match (ops.exchange)(&new, app) {
        // The old app is where the new one was: it goes into `previous`, and where that fails it stays where it is, which is still a way back.
        Ok(()) => {
            Ok(Replaced { previous: if empty().is_ok() && (ops.rename)(&new, &backup).is_ok() { backup } else { new.clone() } })
        }
        Err(error) if cannot_exchange(&error) => {
            empty().and_then(|()| two_renames(ops, &new, app, &backup))
        }
        Err(error) => Err(tr_f!("the new Cursio could not be put in place: {why}", why = why(&error))),
    };
    // Keep the receipt through confirmation, launch and undo. A successful
    // acknowledgement retires it only after the rollback is out of the stage.
    if result.is_err() || (!keeping && !matches!(&result, Ok(placed) if placed.previous == new)) {
        let _ = std::fs::remove_file(receipt);
    }
    result
}

/// A failed last rename (or a process killed just after exchange) can leave the
/// only rollback at the cache name. Recover by identity, never by a path read
/// from the receipt. An unexpected occupant stops cleanup.
pub(super) fn recover_exchange(root: &Path, version: &str) -> io::Result<()> {
    let folder = super::stage_dir(root).join(version);
    let receipt = folder.join(".exchange");
    match receipt.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Ok(meta) if meta.is_file() => {}
        _ => return Err(io::ErrorKind::InvalidData.into()),
    }
    use std::io::Read as _;
    let mut data = Vec::new();
    std::fs::File::open(&receipt)?.take(4096).read_to_end(&mut data)?;
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let mut parts = data.splitn(4, |byte| *byte == b'\n');
    let (Some(first), Some(old), Some(new), Some(name)) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err(invalid());
    };
    if first != version.as_bytes() || old == new || name.is_empty() || data.len() == 4096 {
        return Err(invalid());
    }
    // A replacement inside the same bundle must not inherit the way back.
    // Older receipts and damaged installations carry only a directory id.
    let original = |path: &Path, folder: &str| {
        if old.contains(&b'\t') {
            super::relaunch::build_id(path).is_ok_and(|stamp| stamp.as_bytes() == old)
        } else {
            folder.as_bytes() == old
        }
    };
    let mut found = None;
    for entry in std::fs::read_dir(&folder)? {
        let entry = entry?;
        if entry.path() == receipt || entry.file_name() == "older" {
            continue;
        }
        if found.is_some() || entry.file_name().as_encoded_bytes() != name {
            return Err(invalid());
        }
        found = Some(entry);
    }
    let previous = previous_dir(root);
    if let Some(entry) = found {
        let path = entry.path();
        let id = super::relaunch::folder_id(&path)?;
        if original(&path, &id) {
            if !super::real_folder(&previous) {
                std::fs::create_dir(&previous)?;
            }
            super::place::rename_free(&path, &previous.join(entry.file_name()))?;
        } else if id.as_bytes() != new {
            return Err(invalid());
        }
    } else {
        // A crash between undo's exchange and restaging puts the failed
        // candidate in previous. Do not lose the older backup on the next sweep.
        if !super::real_folder(&previous) {
            return Err(invalid());
        }
        let mut entries = std::fs::read_dir(previous)?;
        let entry = entries.next().transpose()?.ok_or_else(invalid)?;
        if entries.next().transpose()?.is_some() || entry.file_name().as_encoded_bytes() != name {
            return Err(invalid());
        }
        let id = super::relaunch::folder_id(&entry.path())?;
        if id.as_bytes() == new {
            super::place::rename_free(&entry.path(), &folder.join(entry.file_name()))?;
        } else if !original(&entry.path(), &id) {
            return Err(invalid());
        }
    }
    std::fs::remove_file(receipt)
}

/// The renames: the app to `backup`, the new one to the app's place, and the app back when the second fails.
fn two_renames(ops: &Ops, new: &Path, app: &Path, backup: &Path) -> Result<Replaced, String> {
    (ops.rename)(app, backup).map_err(|error| tr_f!("the old Cursio could not be moved aside: {why}", why = why(&error)))?;
    let Err(error) = (ops.rename)(new, app) else { return Ok(Replaced { previous: backup.to_path_buf() }) };
    match (ops.rename)(backup, app) {
        Ok(()) => Err(tr_f!("the new Cursio could not be put in place ({why}), so the old one stays", why = why(&error))),
        Err(_) => Err(tr_f!("the new Cursio could not be put in place ({why}); the old one is in {place}", why = why(&error), place = backup.display())),
    }
}

/// Puts the app that was replaced back and the new one in its stage, for the step after the replacement that fails (the panes could not be ended, or the helper that starts the new build could not be
/// started): the person has the app that ran, and a press of `Restart to update` can try again without a copy. Words where it cannot, with the place of the old app.
pub fn undo(root: &Path, app: &Path, version: &str, replaced: &Replaced) -> Result<(), String> {
    undo_with(&Ops::system(), root, app, version, replaced)
}

pub(super) fn undo_with(ops: &Ops, root: &Path, app: &Path, version: &str, replaced: &Replaced) -> Result<(), String> {
    rollback(ops, root, app, version, replaced, false)
}

/// Only the live restart guard can prove both bundle identities and single use.
/// A busy cache slot must not prevent that guard from restoring the working app.
pub(super) fn undo_verified(root: &Path, app: &Path, version: &str, replaced: &Replaced) -> Result<(), String> {
    rollback(&Ops::system(), root, app, version, replaced, true)
}

fn rollback(ops: &Ops, root: &Path, app: &Path, version: &str, replaced: &Replaced, verified: bool) -> Result<(), String> {
    let new = staged(root, app, version).ok_or_else(|| tr!("the version of the new Cursio is not one that can be put in a folder").to_string())?;
    let stuck = |error: io::Error| tr_f!("the old Cursio could not be put back ({why}); it is in {place}", why = why(&error), place = replaced.previous.display());
    // After rollback previous may already name the build before the update. A repeated
    // undo must not exchange that backup with the restored app or overwrite a later stage.
    if !verified && replaced.previous != new && new.try_exists().map_err(stuck)? {
        return Err(stuck(io::ErrorKind::AlreadyExists.into()));
    }
    // The restart's last check can ask again after another attempt has swept the empty stage.
    let restage = |from: &Path| {
        if let Some(folder) = new.parent() {
            std::fs::create_dir_all(folder)?;
        }
        (ops.rename)(from, &new)
    };
    if !super::real_folder(app) || !super::real_folder(&replaced.previous) || super::stage_dir(root).is_symlink()
        || new.parent().is_some_and(Path::is_symlink) || previous_dir(root).is_symlink()
    {
        return Err(stuck(io::ErrorKind::InvalidInput.into()));
    }
    match (ops.exchange)(app, &replaced.previous) {
        // The new app is now where the old one was kept: it goes back to its stage.
        Ok(()) => {
            if replaced.previous != new {
                // Exclusive rename leaves a foreign occupant untouched. The receipt
                // keeps the candidate in previous until its cache slot is free.
                let _ = restage(&replaced.previous);
            }
            // The way back that the update before kept, which `replace_keeping` put aside, is the way back again.
            bring_back(root, version);
            Ok(())
        }
        Err(error) if cannot_exchange(&error) => {
            // A failed move to previous left the running build's backup in the stage itself.
            // Use a free sibling, as the detached helper does, without overwriting either bundle.
            let destination = if replaced.previous == new {
                let moving = new.with_extension("app.moving");
                if moving.try_exists().map_err(stuck)? {
                    return Err(stuck(io::ErrorKind::AlreadyExists.into()));
                }
                (ops.rename)(app, &moving).map_err(stuck)?;
                moving
            } else {
                restage(app).map_err(stuck)?;
                new.clone()
            };
            (ops.rename)(&replaced.previous, app).map_err(|error| {
                // The place of the app must not stay empty: the new build, which is the one that was in it, goes back there.
                let _ = (ops.rename)(&destination, app);
                stuck(error)
            })?;
            if destination != new {
                let _ = restage(&destination);
            }
            bring_back(root, version);
            Ok(())
        }
        Err(error) => Err(stuck(error)),
    }
}
