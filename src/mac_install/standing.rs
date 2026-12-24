//! Where a Cursio that was opened from a disk image stands beside the Cursio that is installed. `running` says that this copy is on an image; this file answers what a window on an
//! image is left with: is a Cursio installed at all, where, which version, is it Cursio's, and are there more than one.
//!
//! It looks in the two folders that macOS keeps apps in (`/Applications` and the person's own `~/Applications`) for apps that are named as Cursio is, and reads each one's `Info.plist`: an app
//! is a Cursio of this person's only when its identifier is the one of the app that runs (the plist of the running app, `IDENTIFIER` where that cannot be read) and it says a version. A
//! link is never followed, a plain file or a folder that is not an app of Cursio's is told as it is and never taken for ours, and an app is never run to be asked: the plist is all that is
//! read. Nothing is written.

use super::running::{self, Running};
use super::{IDENTIFIER, plist};
use crate::{os_fs, update_version};
use std::path::{Path, PathBuf};

/// The most of an `Info.plist` that is read: the plist of an app is a few kilobytes.
const MOST_INFO: u64 = 1 << 20;

/// What the `Info.plist` of an app says it is, and which folder it is on the disk (so that two ways to one app are one app, and an app that was swapped for another is told).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bundle {
    pub app: PathBuf,
    pub identifier: Option<String>,
    pub version: Option<String>,
    /// The device and the number of the app's folder, where the system says them (not on Windows): what stays the same while the app is the same one.
    pub file: Option<(u64, u64)>,
}

impl Bundle {
    /// The name of the app as a person reads it (`Cursio.app`).
    pub fn name(&self) -> String {
        self.app.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// The version as a line says it, with a build named by its day cut to the day (`update_version::short`); none where the plist says none.
    pub fn version_shown(&self) -> String {
        self.version.as_deref().map(|version| update_version::short(version).to_string()).unwrap_or_default()
    }
}

/// The device and the number of what stands at `path`, the link itself and not what it leads to.
pub(crate) fn identity_of(path: &Path) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        std::fs::symlink_metadata(path).ok().and_then(|meta| os_fs::file_identity(&meta))
    }
    #[cfg(windows)]
    {
        crate::os_query::file_identity(path)
    }
}

/// Reads the app at `app`: the identifier and the version that its `Info.plist` says (none where the file or the key is not there or says nothing), and which folder it is.
pub fn read(app: &Path) -> Bundle {
    let info = os_fs::read_text_up_to(&app.join("Contents").join("Info.plist"), MOST_INFO);
    let said = |key: &str| info.as_deref().and_then(|text| plist::string_of(text, key)).map(|value| value.trim().to_string()).filter(|value| !value.is_empty());
    Bundle { app: app.to_path_buf(), identifier: said("CFBundleIdentifier"), version: said("CFBundleShortVersionString"), file: identity_of(app) }
}

/// The app that this run is, where it runs from a disk image or another disk (`Running::Image`): none where it runs from anywhere else, which is the usual case and has nothing to ask. The place is resolved first, as
/// `running` does, so a link to the app is the app that it leads to.
pub fn image_app(exe: &Path, root: &Path) -> Option<PathBuf> {
    if super::running(exe, root) != Running::Image {
        return None;
    }
    running::bundle_of(&os_fs::canonical(exe).ok()?)
}

/// The program inside the app at `app`: the file that its `Info.plist` names (`cursio` where it names none), and none where the name could lead out of `Contents/MacOS` or the file is not there.
pub fn program_of(app: &Path) -> Option<PathBuf> {
    let info = os_fs::read_text_up_to(&app.join("Contents").join("Info.plist"), MOST_INFO)?;
    let name = plist::string_of(&info, "CFBundleExecutable").unwrap_or_else(|| "cursio".to_string());
    if name.is_empty() || name.contains('/') || name.starts_with('.') {
        return None;
    }
    let program = app.join("Contents").join("MacOS").join(name);
    program.is_file().then_some(program)
}

/// What stands at a place that a Cursio could be at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Occupant {
    /// An app that says it is a Cursio of this person's (the identifier of the app that runs) and says a version.
    Cursio(Bundle),
    /// A link: it is not followed, so it is never told whose it is.
    Link,
    /// A folder or a file that is not such an app: another identifier or none, no version, a plain file, a place that cannot be looked at.
    Foreign,
}

/// What stands at `place`, for an app that is Cursio's when it has the identifier `own`: none where nothing does.
pub fn occupant(place: &Path, own: &str) -> Option<Occupant> {
    let meta = match std::fs::symlink_metadata(place) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(_) => return Some(Occupant::Foreign),
    };
    if meta.file_type().is_symlink() {
        return Some(Occupant::Link);
    }
    if !meta.is_dir() {
        return Some(Occupant::Foreign);
    }
    let bundle = read(place);
    Some(if bundle.identifier.as_deref() == Some(own) && bundle.version.is_some() { Occupant::Cursio(bundle) } else { Occupant::Foreign })
}

/// How an installed Cursio stands to the one that runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    /// The installed one is an earlier version.
    Older,
    Same,
    /// The installed one is a later version.
    Newer,
    /// A version of either is not one that can be put in order, so none is told to be before the other.
    Unknown,
}

/// How the `installed` copy stands to the `running` one, by their versions.
pub fn relation(installed: &Bundle, running: &Bundle) -> Relation {
    let (Some(installed), Some(running)) = (installed.version.as_deref(), running.version.as_deref()) else { return Relation::Unknown };
    if update_version::is_newer(installed, running) {
        Relation::Older
    } else if update_version::is_newer(running, installed) {
        Relation::Newer
    } else if installed.trim() == running.trim() || (update_version::is_version(installed) && update_version::is_version(running)) {
        Relation::Same
    } else {
        Relation::Unknown
    }
}

/// One app that was found in an Applications folder under a name like Cursio's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub app: PathBuf,
    pub occupant: Occupant,
}

/// Where the Cursio that runs stands against what is installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    /// The app that runs, read from its own folder.
    pub running: Bundle,
    /// The folders that were looked in, in the order of looking.
    pub folders: Vec<PathBuf>,
    /// What was found in them, folder after folder: the apps named as Cursio is, and the one that has the name of the app that runs. An app that two folders lead to is one entry.
    pub found: Vec<Found>,
}

/// The folders that macOS keeps apps in, for the person whose home is `home`.
pub fn application_folders(home: &Path) -> Vec<PathBuf> {
    vec![PathBuf::from("/Applications"), home.join("Applications")]
}

/// Whether `name` is the name of an app that may be a Cursio: it begins with Cursio's name and ends as an app does, in any case (a disk of macOS does not tell `cursio.app` from `Cursio.app`).
fn looks_like_ours(name: &str) -> bool {
    let name = name.to_lowercase();
    name.starts_with("cursio") && name.ends_with(".app")
}

/// Whether two names are one name on a disk that does not tell the case of letters apart.
fn same_name(a: &std::ffi::OsStr, b: &std::ffi::OsStr) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// Looks in `folders` for what stands beside the app `running_app`: a folder that cannot be read is passed, and so is an app that is the running one itself.
pub fn look(running_app: &Path, folders: &[PathBuf]) -> Standing {
    let running = read(running_app);
    let own = running.identifier.clone().unwrap_or_else(|| IDENTIFIER.to_string());
    let running_name = running_app.file_name().map(|name| name.to_os_string());
    let mut found: Vec<Found> = Vec::new();
    let mut seen: Vec<(u64, u64)> = running.file.into_iter().collect();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else { continue };
        let mut apps: Vec<PathBuf> = entries
            .flatten()
            .filter(|entry| looks_like_ours(&entry.file_name().to_string_lossy()) || running_name.as_deref().is_some_and(|name| same_name(&entry.file_name(), name)))
            .map(|entry| entry.path())
            .collect();
        // The order of a folder is the disk's own: it is sorted, so that the same folders give the same answer.
        apps.sort();
        for app in apps {
            let Some(occupant) = occupant(&app, &own) else { continue };
            if let Some(file) = identity_of(&app) {
                if seen.contains(&file) {
                    continue;
                }
                seen.push(file);
            }
            found.push(Found { app, occupant });
        }
    }
    Standing { running, folders: folders.to_vec(), found }
}

impl Standing {
    /// The apps that are a Cursio of this person's, in the order they were found.
    pub fn copies(&self) -> impl Iterator<Item = &Bundle> {
        self.found.iter().filter_map(|found| match &found.occupant {
            Occupant::Cursio(bundle) => Some(bundle),
            _ => None,
        })
    }

    /// What stands in `folder` under the name of the app that runs, if anything does. The folder's own words are compared and not its disk: a link to a folder is not looked through.
    pub fn at(&self, folder: &Path) -> Option<&Found> {
        let name = self.running.app.file_name()?;
        self.found.iter().find(|found| found.app.parent() == Some(folder) && found.app.file_name().is_some_and(|got| same_name(got, name)))
    }

    /// The installed Cursio that is the latest version, the first where two are as late: the one that is worth opening instead of this one. None where none is installed.
    pub fn newest(&self) -> Option<&Bundle> {
        let mut newest: Option<&Bundle> = None;
        for copy in self.copies() {
            match newest {
                None => newest = Some(copy),
                Some(held) if relation(copy, held) == Relation::Newer => newest = Some(copy),
                Some(_) => {}
            }
        }
        newest
    }
}
