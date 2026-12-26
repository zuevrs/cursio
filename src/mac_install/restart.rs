//! The window can wait at Ready for hours. Carry the identity of both bundles and
//! the files checked into the exchange, without writing into a signed bundle.

use super::{Programs, Replaced, relaunch, swap};
use crate::update_check::download;
use crate::win_install::{beside::Checked, says::Said};
use std::io;
use std::path::Path;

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
    old: String,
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
    inspect_pair(app, &copy, version)
}

fn inspect_pair(app: &Path, copy: &Path, version: &str) -> Result<Verified, String> {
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
        old: relaunch::marker_for(app, version).map_err(why)?,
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
    let mut before = None;
    let checked = super::check_locked(root, app, version, ours, |program| {
        let copy = super::whole_copy(root, app, version).ok_or_else(|| changed(version))?;
        if super::read_copy(&copy, app, version)? != program {
            return Err(changed(version));
        }
        before = Some(inspect_pair(app, &copy, version)?);
        ask(program)
    })?;
    let before = before.ok_or_else(|| changed(version))?;
    if inspect(root, app, version)? != before {
        return Err(changed(version));
    }
    Ok((checked, before))
}

/// Keep the stage lock until the helper owns pending or the last confirmation puts the old app back.
pub struct Restart {
    _turn: download::Lock,
    replaced: Replaced,
    verified: Verified,
}

impl Verified {
    pub fn replace(&self, root: &Path, app: &Path, version: &str) -> Result<Restart, String> {
        let turn = turn(root)?;
        if self != &inspect(root, app, version)? {
            return Err(changed(version));
        }
        let replaced = swap::keeping_locked(&swap::Ops::system(), root, app, version)?;
        Ok(Restart { _turn: turn, replaced, verified: self.clone() })
    }
}

impl Restart {
    fn matches(&self, app: &Path, version: &str) -> Result<(), String> {
        if relaunch::marker_for(app, version).ok().as_ref() != Some(&self.verified.new)
            || relaunch::marker_for(&self.replaced.previous, version).ok().as_ref() != Some(&self.verified.old)
        {
            return Err(changed(version));
        }
        Ok(())
    }

    pub fn start(&self, programs: &Programs, root: &Path, app: &Path, version: &str) -> Result<(), String> {
        self.matches(app, version)?;
        if inspect_pair(&self.replaced.previous, app, version)? != self.verified {
            return Err(changed(version));
        }
        relaunch::start(programs, root, app, version, &self.replaced)
    }

    pub fn undo(&self, root: &Path, app: &Path, version: &str) -> Result<(), String> {
        self.matches(app, version)?;
        swap::undo(root, app, version, &self.replaced)
    }
}
