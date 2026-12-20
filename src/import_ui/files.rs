//! The files that the window which is open is set up and dressed from, as the disk has them: the settings file and the looks beside it. Import and Undo import write both, and a
//! try that fails may have written some of them before it stopped (an undo puts the settings file back before it puts the colours of a look back, and the disk can fill up
//! between the two), so the dialog looks at them before a try and again after one that failed, and tells the window (`ImportEvent::Changed`) when they are other than they were.
//! A try that changed nothing is not told: the window reads the settings file again for a change, and one that has a mistake in it keeps the settings it has until the mistake
//! is mended, where a read made for nothing would start it over from the defaults.

use std::ffi::OsString;
use std::path::Path;

/// The bytes of the settings file (`None` where there is none, or it cannot be read) and of each look (`NAME.toml`) in the folder of looks, by file name.
#[derive(Debug, PartialEq)]
pub(super) struct Files {
    config: Option<Vec<u8>>,
    looks: Vec<(OsString, Vec<u8>)>,
}

impl Files {
    /// The two that the window reads again after a change, from where it reads them: the settings file that Cursio reads and the folder of looks beside it.
    pub(super) fn seen() -> Files {
        Files::of(&crate::config::config_path(), &crate::import::schemes_dir())
    }

    /// The settings file at `config` and the looks in the folder `looks`, as they are on the disk now. A file that cannot be read is one that is not there, and a file of the
    /// folder whose name does not end in `.toml` is not a look.
    pub(super) fn of(config: &Path, looks: &Path) -> Files {
        let mut found: Vec<(OsString, Vec<u8>)> = std::fs::read_dir(looks)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_name().to_str().is_some_and(|name| name.ends_with(".toml")))
            .filter_map(|entry| Some((entry.file_name(), std::fs::read(entry.path()).ok()?)))
            .collect();
        found.sort();
        Files { config: std::fs::read(config).ok(), looks: found }
    }
}
