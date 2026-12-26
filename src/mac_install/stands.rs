//! The look that a press of `Restart to update` takes at the app it is about to replace. `Notice::mac` named that app when the window looked at where it stands, and the press may come hours later: by then
//! the person may have moved the app, put another copy in its place (a newer one that they built or downloaded by hand) or made a link of it. `replace` swaps whatever stands at the place, so it would take
//! that for the build that runs and keep it as the way back, which the next update takes away: this look comes first, and where the place is plainly not the app that runs, nothing is moved and the words say so.
//!
//! Only what the disk says plainly is a difference: nothing at the place, a link or a plain file, or a version in its `Info.plist` that is earlier or later than the one that runs. A place that cannot be looked at,
//! a plist that says no version and a version that cannot be put in order against the one that runs are let through, so that a window whose app was always replaced is not stopped by this. Nothing is written.

use super::standing::{self, Bundle, Relation};
use crate::update_check::lineage::Origin;
use std::path::Path;

#[cfg(all(test, unix))]
pub(crate) fn origin_of(app: &Path) -> Option<Origin> {
    Origin::read(app, &standing::program_of(app)?)
}

pub(crate) fn check_origin(app: &Path, installed: &str, origin: Option<&Origin>) -> Result<(), String> {
    still_stands(app, installed)?;
    if let Some(origin) = origin
        && origin.matches(app, &origin.program_in(app))
    {
        return Ok(());
    }
    Err(tr_f!("the app at {place} is not the one that runs any more, so nothing was replaced", place = app.display()))
}

/// Only during a fresh check, follow a bundle rename in its own folder.
/// Never adopt a copy by its name/version or redirect a ready exchange.
pub(crate) fn retry_place(app: &Path, installed: &str, origin: Option<&Origin>) -> Result<std::path::PathBuf, String> {
    let Err(stopped) = check_origin(app, installed, origin) else { return Ok(app.to_path_buf()) };
    let Some(origin) = origin else { return Err(stopped) };
    let Some(entries) = app.parent().and_then(|parent| std::fs::read_dir(parent).ok()) else { return Err(stopped) };
    for entry in entries.flatten() {
        let candidate = entry.path();
        if candidate.extension().is_some_and(|ext| ext == "app") && origin.same_folder(&candidate) {
            check_origin(&candidate, installed, Some(origin))?;
            return Ok(candidate);
        }
    }
    Err(stopped)
}

/// Whether the app at `app` is still the build of `installed` that this window runs from: words where it is not, and then nothing may be moved.
pub fn still_stands(app: &Path, installed: &str) -> Result<(), String> {
    let meta = match std::fs::symlink_metadata(app) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(tr_f!("the app that runs is not at {place} any more, so nothing was replaced", place = app.display()));
        }
        // A place that cannot be looked at has its own words where the replacement tries it.
        Err(_) => return Ok(()),
    };
    let another = || tr_f!("the app at {place} is not the one that runs any more, so nothing was replaced", place = app.display());
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(another());
    }
    let running = Bundle { app: app.to_path_buf(), identifier: None, version: Some(installed.to_string()), file: None };
    match standing::relation(&standing::read(app), &running) {
        Relation::Older | Relation::Newer => Err(another()),
        Relation::Same | Relation::Unknown => Ok(()),
    }
}
