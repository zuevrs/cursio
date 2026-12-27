//! The window can wait at Ready for hours. Carry the identity of both bundles and
//! the files checked into the exchange, without writing into a signed bundle.

use super::{Programs, Replaced, relaunch, swap};
use crate::update_check::download;
use crate::win_install::{beside::Checked, says::Said};
use std::cell::Cell;
use std::io;
use std::path::{Path, PathBuf};

pub(super) fn turn(root: &Path) -> Result<download::Lock, String> {
    if super::install_dir(root).is_symlink() {
        return Err(crate::io_words::why(&io::ErrorKind::InvalidInput.into()));
    }
    download::take(&super::install_dir(root)).map_err(|error| crate::io_words::why(&error))?
        .ok_or_else(|| tr!("another window is putting the new Cursio in its folder, and it has not ended").to_string())
}

#[derive(Clone, PartialEq, Eq)]
pub struct Verified {
    version: String,
    app: PathBuf,
    parent: String,
    old: String,
    fallback: Option<String>,
    new: String,
    program: File,
    info: File,
    resources: Option<File>,
}

#[derive(Clone, PartialEq, Eq)]
struct File {
    identity: Option<(u64, u64)>,
    size: u64,
    modified: std::time::SystemTime,
    #[cfg(unix)]
    changed: (i64, i64),
}

fn file(path: &Path) -> io::Result<File> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt as _;
    Ok(File {
        identity: super::standing::identity_of(path),
        size: meta.len(),
        modified: meta.modified()?,
        #[cfg(unix)]
        changed: (meta.ctime(), meta.ctime_nsec()),
    })
}

fn inspect(root: &Path, app: &Path, version: &str) -> Result<Verified, String> {
    let copy = super::whole_copy(root, app, version).ok_or_else(|| changed(version))?;
    inspect_pair(app, app, &copy, version)
}

fn inspect_pair(slot: &Path, app: &Path, copy: &Path, version: &str) -> Result<Verified, String> {
    let program = super::read_copy(copy, app, version)?;
    let contents = copy.join("Contents");
    let seal = contents.join("_CodeSignature");
    let why = |error| crate::io_words::why(&error);
    let resources = match seal.symlink_metadata() {
        Ok(meta) if meta.is_dir() => match file(&seal.join("CodeResources")) {
            Ok(resources) => Some(resources),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(why(error)),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        _ => return Err(changed(version)),
    };
    Ok(Verified {
        version: version.into(),
        app: slot.to_owned(),
        parent: relaunch::folder_id(slot.parent().ok_or_else(|| changed(version))?).map_err(why)?,
        old: relaunch::marker_for(app, version).map_err(why)?,
        // A damaged installation may still be inspected and exchanged for repair,
        // but only a known launch target can be entrusted to the detached helper.
        fallback: relaunch::build_id(app).ok(),
        new: relaunch::marker_for(copy, version).map_err(why)?,
        program: file(&program).map_err(why)?,
        info: file(&contents.join("Info.plist")).map_err(why)?,
        resources,
    })
}

fn changed(version: &str) -> String {
    tr_f!("the new build {version} is not in its folder", version = version)
}

pub fn check_restart(root: &Path, app: &Path, version: &str, ours: u32, ask: impl FnOnce(&Path) -> Result<Said, String>) -> Result<(Checked, Verified), String> {
    let _turn = turn(root)?;
    let (checked, verified) = verify_locked(root, app, version, ours, ask)?;
    verified.recheck_copy(root)?;
    Ok((checked, verified))
}

pub(super) fn verify_locked(root: &Path, app: &Path, version: &str, ours: u32, ask: impl FnOnce(&Path) -> Result<Said, String>) -> Result<(Checked, Verified), String> {
    let mut before = None;
    let checked = super::check_locked(root, app, version, ours, |program| {
        let copy = super::whole_copy(root, app, version).ok_or_else(|| changed(version))?;
        if super::read_copy(&copy, app, version)? != program {
            return Err(changed(version));
        }
        before = Some(inspect_pair(app, app, &copy, version)?);
        ask(program)
    })?;
    let before = before.ok_or_else(|| changed(version))?;
    Ok((checked, before))
}

/// Keep the stage lock until the helper owns pending or the last confirmation puts the old app back.
pub struct Restart {
    _turn: download::Lock,
    awaiting_handoff: Cell<bool>,
    root: PathBuf,
    replaced: Replaced,
    verified: Verified,
}

impl Verified {
    pub(super) fn recheck_copy(&self, root: &Path) -> Result<(), String> {
        if self != &inspect(root, &self.app, &self.version)? {
            return Err(changed(&self.version));
        }
        Ok(())
    }

    pub fn replace(&self, root: &Path, app: &Path, version: &str) -> Result<Restart, String> {
        let turn = turn(root)?;
        if self != &inspect(root, app, version)? {
            return Err(changed(version));
        }
        let replaced = swap::keeping_locked(&swap::Ops::system(), root, app, version)?;
        Ok(Restart { _turn: turn, awaiting_handoff: Cell::new(true), root: root.to_owned(), replaced, verified: self.clone() })
    }
}

impl Restart {
    fn matches(&self, root: &Path, app: &Path, version: &str) -> Result<(), String> {
        if !self.awaiting_handoff.get()
            || root != self.root
            || app != self.verified.app
            || version != self.verified.version
            || app.parent().and_then(|path| relaunch::folder_id(path).ok()).as_ref() != Some(&self.verified.parent)
            || relaunch::marker_for(app, version).ok().as_ref() != Some(&self.verified.new)
            || relaunch::marker_for(&self.replaced.previous, version).ok().as_ref() != Some(&self.verified.old)
            || relaunch::build_id(&self.replaced.previous).ok() != self.verified.fallback
        {
            return Err(changed(version));
        }
        Ok(())
    }

    pub fn start(&self, programs: &Programs, root: &Path, app: &Path, version: &str) -> Result<(), String> {
        self.matches(root, app, version)?;
        // Both bundle names moved. Compare their contents against the original
        // approval, while allowing undo to put a damaged update back in staging.
        let placed = inspect_pair(app, &self.replaced.previous, app, version)?;
        if placed.fallback.is_none() || placed != self.verified {
            return Err(changed(version));
        }
        relaunch::start(programs, root, app, version, &self.replaced)?;
        self.awaiting_handoff.set(false);
        Ok(())
    }

    pub fn undo(&self, root: &Path, app: &Path, version: &str) -> Result<(), String> {
        self.matches(root, app, version)?;
        swap::undo_verified(root, app, version, &self.replaced)?;
        self.awaiting_handoff.set(false);
        Ok(())
    }
}

impl Drop for Restart {
    fn drop(&mut self) {
        // A window can disappear while the background exchange is completing.
        // We still hold the installer lock. Leave an existing handoff to its owner.
        if self.awaiting_handoff.get()
            && super::pending_file(&self.root).symlink_metadata().is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
        {
            let _ = self.undo(&self.root, &self.verified.app, &self.verified.version);
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::testkit::scratch::fresh;
    use crate::win_install::says::Said;
    use std::fs;
    use std::time::Duration;

    #[test]
    fn changed_seal_after_exchange_refuses_launch_but_allows_undo_and_retry() {
        let base = fresh("restart-seal-after-placement");
        let root = base.join("data");
        let app = base.join("Apps/Compass.app");
        let version = "3.7.1";
        let copy = super::super::staged(&root, &app, version).unwrap();
        for (bundle, release) in [(&app, "3.6.2"), (&copy, version)] {
            let contents = bundle.join("Contents");
            fs::create_dir_all(contents.join("MacOS")).unwrap();
            fs::create_dir_all(contents.join("_CodeSignature")).unwrap();
            fs::write(contents.join("_CodeSignature/CodeResources"), release).unwrap();
            fs::write(contents.join("MacOS/compass"), release).unwrap();
            let info = format!(
                "<plist><dict><key>CFBundleExecutable</key><string>compass</string><key>CFBundleIdentifier</key><string>{}</string>\
                 <key>CFBundleShortVersionString</key><string>{release}</string></dict></plist>",
                super::super::IDENTIFIER
            );
            fs::write(contents.join("Info.plist"), info).unwrap();
        }
        let verify = || check_restart(&root, &app, version, 17, |_| Ok(Said { version: version.into(), wire: 17 })).unwrap().1;
        let programs = Programs {
            hdiutil: base.join("absent-image-tool"),
            ditto: base.join("absent-copy-tool"),
            sh: base.join("absent-shell"),
            open: base.join("absent-opener"),
            detach_pause: Duration::ZERO,
        };
        let approved = verify();
        // The same bundle can be moved to a different installation without
        // changing any of the fingerprints inside it.
        let other = base.join("Elsewhere").join(app.file_name().unwrap());
        fs::create_dir_all(other.parent().unwrap()).unwrap();
        fs::rename(&app, &other).unwrap();
        assert!(approved.replace(&root, &other, version).is_err());
        fs::rename(&other, &app).unwrap();
        let interrupted = approved.replace(&root, &app, version).unwrap();
        drop(interrupted);
        assert_eq!(fs::read(app.join("Contents/MacOS/compass")).unwrap(), b"3.6.2");
        assert!(copy.join("Contents/MacOS/compass").is_file());
        let restart = approved.replace(&root, &app, version).unwrap();
        let seal = app.join("Contents/_CodeSignature/CodeResources");
        fs::rename(&seal, base.join("saved")).unwrap();
        fs::write(&seal, version).unwrap();
        assert_eq!(restart.start(&programs, &root, &app, version), Err(changed(version)));
        assert!(restart.undo(&base.join("foreign"), &app, version).is_err());
        restart.undo(&root, &app, version).unwrap();
        drop(restart);
        assert!(approved.replace(&root, &app, version).is_err());
        let next = verify().replace(&root, &app, version).unwrap();
        let backup = next.replaced.previous.join("Contents/MacOS");
        fs::rename(&backup, base.join("original")).unwrap();
        fs::create_dir(&backup).unwrap();
        fs::write(backup.join("compass"), b"3.6.2").unwrap();
        assert_eq!(next.start(&programs, &root, &app, version), Err(changed(version)));
        assert!(next.undo(&root, &app, version).is_err());
        fs::rename(&backup, base.join("unapproved")).unwrap();
        fs::rename(base.join("original"), &backup).unwrap();
        next.undo(&root, &app, version).unwrap();
        drop(next);
        let retry = verify().replace(&root, &app, version).unwrap();
        assert!(retry.start(&programs, &root, &app, version).is_err());
        assert!(!super::super::pending_file(&root).exists());
        retry.undo(&root, &app, version).unwrap();
        assert_eq!(fs::read(app.join("Contents/MacOS/compass")).unwrap(), b"3.6.2");
    }
}
