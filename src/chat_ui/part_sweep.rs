//! The parts that a keeping left when its process was cut off, in the two folders where the window keeps what goes along with a message.
//!
//! `keep_file` writes the bytes to a part of its own, `.STEM-PROCESS-N.part`, and renames it to the name that a chip stands for. A process that
//! is killed between the two (a power cut, `kill -9`) leaves the part, and the number of a process that nothing is now is in its name, so no
//! later keeping makes that name again and nothing took the part away. The cap of `kept_pictures` skips a name that begins with a dot, so each
//! crash was a hidden file for good, as big as the picture was.
//!
//! The first keeping into a folder of the window's own looks through it once for those parts (`sweep_once`) and takes away what surely is one
//! and nothing else (`sweep` says what that is). A folder that a caller names is never looked through, only the two that the window keeps
//! in (`pasted_dir`, `context_dir`). Where the system tells no number for a file on the disk (`os_fs::file_identity`: Windows), a folder
//! cannot be told from one that took its place while the sweep is at work, so nothing is looked through there: the sweep is off.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// The most names of a folder that are looked at, so that a folder of thousands of files holds the window's thread for a few milliseconds
/// at most (`atomic_file::clean_after_crashes` has the same bound). What lies past them is for a process that finds fewer.
const LOOK_AT: usize = 5_000;

/// The most parts that one look takes away. A folder that holds more of them is no crash's leftovers, and the rest waits for the next process.
const MOST_TAKEN: usize = 256;

/// How long a part has to lie before it is taken. A keeping takes seconds, and what runs in another place (a home folder that two computers
/// share, a container) has numbers of processes that this one cannot ask after, so a part of a keeping that is going on may look like a dead one's.
const STALE_AFTER: Duration = Duration::from_secs(10 * 60);

/// What a name in the folder is as it stands now, looked at without following a link.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    /// A plain file: no link, no folder, no device.
    plain: bool,
    /// The person's own file that the group and the others cannot open and that has no second name, which is what `keep_file` makes (mode `0600`).
    ours: bool,
    /// When it was written last, if the disk says.
    written: Option<SystemTime>,
}

/// The disk and the system as the sweep asks them. A test puts its own in their place, so that what a name or the folder is can change at the exact
/// moment between two questions, which a real folder cannot be made to do.
trait Ground {
    /// What the folder is on the disk (device and inode), if it is a folder of the person's own that nobody else can enter and that is no link; none if it is not
    /// that, and none where the system tells no such number.
    fn folder(&self, dir: &Path) -> Option<(u64, u64)>;
    /// The names in the folder that begin with a dot and end in `.part`, out of the first `most` names that it has.
    fn names(&self, dir: &Path, most: usize) -> Vec<String>;
    /// What the name is now; none where there is none.
    fn look(&self, dir: &Path, name: &str) -> Option<Look>;
    /// Takes the name away, itself and not what it points to, and says whether it went.
    fn take_away(&self, dir: &Path, name: &str) -> bool;
    /// Whether the process is there (`atomic_file::is_running`: one that cannot be asked after is).
    fn is_running(&self, process: u32) -> bool;
}

/// The real disk and the real system.
struct Disk;

impl Ground for Disk {
    fn folder(&self, dir: &Path) -> Option<(u64, u64)> {
        let meta = std::fs::symlink_metadata(dir).ok()?;
        if !crate::os_fs::is_own_private_folder(&meta) {
            return None;
        }
        identity(&meta)
    }

    fn names(&self, dir: &Path, most: usize) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
        entries
            .take(most)
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|name| name.starts_with('.') && name.ends_with(".part"))
            .collect()
    }

    fn look(&self, dir: &Path, name: &str) -> Option<Look> {
        let meta = std::fs::symlink_metadata(dir.join(name)).ok()?;
        Some(Look { plain: meta.file_type().is_file(), ours: is_ours(&meta), written: meta.modified().ok() })
    }

    fn take_away(&self, dir: &Path, name: &str) -> bool {
        std::fs::remove_file(dir.join(name)).is_ok()
    }

    fn is_running(&self, process: u32) -> bool {
        crate::atomic_file::is_running(process)
    }
}

/// What a folder is on the disk, where the system says.
#[cfg(unix)]
fn identity(meta: &std::fs::Metadata) -> Option<(u64, u64)> {
    crate::os_fs::file_identity(meta)
}

/// Windows tells no such number to the standard library (`os_fs::file_identity` is a Unix's), so no folder is one that can be told from another, and nothing is swept there.
#[cfg(windows)]
fn identity(_: &std::fs::Metadata) -> Option<(u64, u64)> {
    None
}

/// Whether a file that was looked at is the person's own, closed to the group and the others, and has no second name: what `keep_file` makes, which a file that a
/// person made by hand (readable by others), a file of another account and a hard link to a file that lies elsewhere are not.
fn is_ours(meta: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        crate::os_fs::is_owned_by_me(meta) && meta.mode() & 0o177 == 0 && meta.nlink() == 1
    }
    #[cfg(windows)]
    {
        crate::os_fs::is_owned_by_me(meta)
    }
}

/// The number of the process that made the part called `name`, if the name is what `keep_file` makes to the letter: a dot, the stem (letters, digits, `-` and `_`),
/// a dash, the number of the process, a dash, the number of the part in its process, and `.part`, the numbers as `format!` writes them (no `+`, no leading zero).
/// None for any other name.
fn process_of(name: &str) -> Option<u32> {
    let (rest, part) = name.strip_prefix('.')?.strip_suffix(".part")?.rsplit_once('-')?;
    let (stem, process) = rest.rsplit_once('-')?;
    let stem_is_named = !stem.is_empty() && stem.chars().all(|ch| ch.is_alphanumeric() || ch == '-' || ch == '_');
    if !stem_is_named || plain_number::<u64>(part).is_none() {
        return None;
    }
    plain_number(process)
}

/// The number that `text` is, if `text` is what writing that number makes and nothing else.
fn plain_number<T: std::str::FromStr + ToString>(text: &str) -> Option<T> {
    let number: T = text.parse().ok()?;
    (number.to_string() == text).then_some(number)
}

/// Takes the parts that an earlier process left out of `dir`, and says how many went. A part goes only when all of this is so, and what could have changed since the
/// folder was listed is looked at again right before the part is taken:
/// - the folder is the person's own, that nobody else can enter, and no link, and it is still the same folder (device and inode) at each part that is taken;
/// - the name is what `keep_file` makes (`process_of`), of a process that is not this one and is not there (`Ground::is_running`: one that cannot be asked after is there);
/// - what has the name is a plain file that is the person's own, as `keep_file` makes it (`Look::ours`): a link, a folder, a file of another account and a file with a second name stay;
/// - it was written `STALE_AFTER` ago or longer, as the clock says; a part with no time or one in the future stays;
/// - at most `LOOK_AT` names are looked at and `MOST_TAKEN` parts taken.
///
/// Whatever is not sure to be a part is left, and nothing fails: a question that has no answer leaves what it asked about.
fn sweep(dir: &Path, ground: &impl Ground, now: SystemTime) -> usize {
    let Some(folder) = ground.folder(dir) else { return 0 };
    let mut taken = 0;
    for name in ground.names(dir, LOOK_AT) {
        if taken == MOST_TAKEN {
            break;
        }
        let Some(process) = process_of(&name) else { continue };
        if process == std::process::id() || ground.is_running(process) {
            continue;
        }
        let Some(look) = ground.look(dir, &name) else { continue };
        let old = look.written.is_some_and(|at| now.duration_since(at).is_ok_and(|age| age >= STALE_AFTER));
        if !(look.plain && look.ours && old) {
            continue;
        }
        // A folder that was put in the place of the one that was listed (a link to another folder) is looked through no more.
        if ground.folder(dir) != Some(folder) {
            break;
        }
        if ground.take_away(dir, &name) {
            taken += 1;
        }
    }
    taken
}

/// The folders that were looked through in this process.
static SWEPT: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// `sweep` for the folder that `keep_file` was given, if it is one of the window's own, and only the first time in this process: the files that a Thread is told again
/// with are kept already and make no look, and a folder is never looked through for each file that is kept in it.
pub(super) fn sweep_once(dir: &Path) {
    sweep_once_among(dir, &[super::pasted_dir(), super::context_dir()], &SWEPT, &Disk);
}

/// `sweep_once` for the folders that a test names, in the set of folders that it holds.
fn sweep_once_among(dir: &Path, own: &[PathBuf], swept: &Mutex<BTreeSet<PathBuf>>, ground: &impl Ground) {
    if own.iter().all(|own| own != dir) {
        return;
    }
    if swept.lock().unwrap_or_else(PoisonError::into_inner).insert(dir.to_path_buf()) {
        sweep(dir, ground, SystemTime::now());
    }
}

/// A folder that was looked through is looked through again at its next keeping: for a test of what `keep_file` does, which shares the process with the others.
/// Only a Unix has a sweep to look at.
#[cfg(all(test, unix))]
fn forget(dir: &Path) {
    SWEPT.lock().unwrap_or_else(PoisonError::into_inner).remove(dir);
}

#[cfg(test)]
mod tests;
