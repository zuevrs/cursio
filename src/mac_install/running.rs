//! Where the build that runs stands, and whether it can be replaced from where it is. An update puts a new app in the place of this one, so it can only be done by a copy that is an app
//! (`Cursio.app/Contents/MacOS/cursio`), that stands where macOS put it for good (not on a disk image, not in the temporary place a downloaded app is run from), in a folder that this person
//! can write and that is itself the person's to change, on the disk that Cursio keeps its own files on (every step that matters is a rename, which cannot cross a disk). A copy that is none of these keeps the button that opens the page
//! of the release, and says why in one line.

use super::install_dir;
use crate::command_link::{self, Outside};
use std::path::{Path, PathBuf};

/// Where the build that runs stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Running {
    /// In an app that can be replaced: the path of the app (`/Applications/Cursio.app`).
    App(PathBuf),
    /// In the temporary place that macOS runs a downloaded app from until it is moved (`AppTranslocation`): what is put in place there is gone at the next start.
    Translocated,
    /// On a disk image or another disk (`/Volumes/...`): the image goes when it is ejected, and another disk is not the one of Cursio's own folder.
    Image,
    /// Not in an app: a build that was run from `target/`, or a program that was copied out of its bundle.
    NotABundle,
    /// In an app that Cursio keeps itself (the way back of an earlier update, or a copy waiting in the stage): an update from there would take away the very app that runs.
    Kept,
    /// In an app whose folder this person cannot write.
    NotWritable,
    /// In an app on another disk than Cursio's own folder, which the rename of an update cannot cross.
    OtherDisk,
    /// In an app that this person cannot change although the folder it stands in is theirs (another administrator or an installer put it there): the update takes the app itself out of its place, and
    /// that is refused only at the last step, after the file was fetched and copied, and refused again at every press.
    NotYours,
}

impl Running {
    /// The app that can be replaced; none for any other place.
    pub fn app(&self) -> Option<&Path> {
        match self {
            Running::App(app) => Some(app),
            _ => None,
        }
    }

    /// One sentence for the card: why this copy cannot update itself, and where it can. None for a copy that can.
    pub fn why(&self) -> Option<&'static str> {
        match self {
            Running::App(_) => None,
            Running::Translocated => Some(tr!("Cursio cannot update itself from the temporary place macOS runs it from; move it to Applications and open it there.")),
            Running::Image => Some(tr!("Cursio cannot update itself from a disk image or another disk; copy it to Applications and open it there.")),
            Running::NotABundle => Some(tr!("Cursio cannot update itself here: it is not running from an app.")),
            Running::Kept => Some(tr!("Cursio cannot update itself from the copy it keeps for a way back; open the one in Applications.")),
            Running::NotWritable => Some(tr!("Cursio cannot update itself here: you cannot write to the folder it is in.")),
            Running::OtherDisk => Some(tr!("Cursio cannot update itself here: it is on another disk than its own folder.")),
            Running::NotYours => Some(tr!("Cursio cannot update itself here: you cannot change the app itself.")),
        }
    }
}

/// The app that the program at `exe` belongs to: `<X>.app/Contents/MacOS/<program>` gives `<X>.app`. Any other shape of path is none.
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    let named = |path: &Path, name: &str| path.file_name().is_some_and(|got| got == name);
    let is_app = app.extension().is_some_and(|extension| extension == "app") && app.file_stem().is_some_and(|stem| !stem.is_empty());
    (named(macos, "MacOS") && named(contents, "Contents") && is_app).then(|| app.to_path_buf())
}

/// A tool in the same MacOS directory must not speak for the bundle's entry point.
pub(super) fn launch_bundle(exe: &Path) -> Option<PathBuf> {
    let app = bundle_of(exe)?;
    let contents = app.join("Contents");
    if !super::real_folder(&app) || !super::real_folder(&contents) || !super::real_folder(&contents.join("MacOS"))
        || !contents.join("Info.plist").symlink_metadata().ok()?.is_file() || !exe.symlink_metadata().ok()?.is_file()
    {
        return None;
    }
    (super::standing::program_of(&app)? == exe).then_some(app)
}

/// Whether the program at `exe` (already resolved to its real place) is made to stay where it is, as the name of its place says: it is not in an app on a disk image or another disk, which go when they are ejected, nor in the
/// temporary place that macOS runs a downloaded app from, which goes at the next start. A program that outlives its window, as the session server of a Mac does, must not be made from such an app (a window that runs from one
/// asks the server to turn into it): it would stop with the place, and the panes that it holds with it. A program that is not in an app (a build that is run from `target/`, wherever that stands) is not asked about, and stays.
/// The same on every system, so that a test can ask it of a place that it names.
pub(crate) fn stays_at(exe: &Path) -> bool {
    bundle_of(exe).is_none() || command_link::outside_of(exe) == Outside::Elsewhere
}

/// `stays_at` for the program at `exe`, as this computer has it: only a Mac runs an app from such a place, and the place is resolved first (a link to the app is the app that it leads to).
pub fn stays(exe: &Path) -> bool {
    cfg!(not(target_os = "macos")) || stays_at(&crate::os_fs::canonical(exe).unwrap_or_else(|_| exe.to_path_buf()))
}

/// The disk a place is on: the one of the nearest folder of it that exists (a folder that is not made yet is made on the disk of its parent). None where the system does not say.
#[cfg(unix)]
fn disk_of(place: &Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt as _;
    place.ancestors().find_map(|folder| std::fs::metadata(folder).ok()).map(|meta| meta.dev())
}

/// Whether two places are on one disk. Where a disk cannot be told (a place that is not there at all) it is not said that they are.
pub(super) fn same_disk(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        matches!((disk_of(a), disk_of(b)), (Some(a), Some(b)) if a == b)
    }
    #[cfg(windows)]
    {
        let _ = (a, b);
        true
    }
}

/// Where the program at `exe` (already resolved to its real place) stands, for Cursio's own folder `root`. The same on every system, so that a test can ask it of a bundle that it made.
pub(super) fn classify(exe: &Path, root: &Path) -> Running {
    match command_link::outside_of(exe) {
        Outside::Moved => return Running::Translocated,
        Outside::Image => return Running::Image,
        Outside::Elsewhere => {}
    }
    let Some(app) = bundle_of(exe) else { return Running::NotABundle };
    let Some(folder) = app.parent() else { return Running::NotABundle };
    // An app that Cursio keeps itself is no place to update from: the replacement takes away the way back, which would be the very app that runs.
    let (spelled, real) = (install_dir(root), crate::os_fs::canonical(install_dir(root)));
    if app.starts_with(&spelled) || real.is_ok_and(|real| app.starts_with(real)) {
        return Running::Kept;
    }
    if !crate::os_fs::can_write_into(folder, true) {
        return Running::NotWritable;
    }
    // The app itself too: a folder that is not the person's to change cannot be renamed into another place, whatever the folder around it allows.
    if !crate::os_fs::can_write_into(&app, true) {
        return Running::NotYours;
    }
    if !same_disk(folder, &install_dir(root)) {
        return Running::OtherDisk;
    }
    Running::App(app)
}

/// Where the program at `exe` stands on this computer, for Cursio's own folder `root`: only a Mac has an app to replace, so any other system is `NotABundle`. The place is resolved first (a link to
/// the app is the app that it leads to).
pub fn running(exe: &Path, root: &Path) -> Running {
    if !cfg!(target_os = "macos") {
        return Running::NotABundle;
    }
    match crate::os_fs::canonical(exe) {
        Ok(exe) => classify(&exe, root),
        Err(_) => Running::NotABundle,
    }
}

/// Where the program that runs stands, for the folder that Cursio keeps its files in (`config::data_dir`): asked once, for the pages that have no window to ask (the row of Settings, the steps
/// of the palette), which all need the one answer. A window asks `running` with the folder of its own record.
pub fn here() -> &'static Running {
    static HERE: std::sync::OnceLock<Running> = std::sync::OnceLock::new();
    HERE.get_or_init(|| match std::env::current_exe() {
        Ok(exe) if cfg!(target_os = "macos") => running(&exe, &crate::config::data_dir()),
        _ => Running::NotABundle,
    })
}
