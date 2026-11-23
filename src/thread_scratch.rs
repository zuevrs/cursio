//! A folder of its own for a Thread that has no project (`scratch_threads`).
//!
//! A Thread that began at the home folder, where no project is, worked in the home folder itself: its agent wrote its files among the person's own, and the Threads of one
//! day shared one place. With `scratch_threads` on (it is, until the file says otherwise) each such Thread gets a folder made for it under `scratch` in Cursio's data folder
//! (`~/.cursio/scratch/2026-11-23-0455-a1b2c3`) when it starts. A folder that has something in it stays when the Thread is closed, for the files that the agent wrote are
//! the person's; one that has nothing in it goes with the tab, and comes back if the tab does (`remake`). When the work grows into something real, `Turn into project` makes
//! the folder a project where it is (`workspace/thread_scratch.rs`): nothing moves, and the agent goes on in the same place.
//!
//! What stands here is the part that needs no window: where the folders are, which start gets one, how one is named and made, and when one is taken away.

use crate::zone::{Unix, Zone};
use std::io;
use std::path::{Path, PathBuf};

/// The folder that holds the folders of the Threads: `scratch` in the data folder.
pub fn root() -> PathBuf {
    crate::config::data_dir().join("scratch")
}

/// The folder of a Thread that `dir` is, or is in: the first folder under `root` on the way to it. None for `root` itself and for a path that is not under it.
pub fn folder_of(root: &Path, dir: &Path) -> Option<PathBuf> {
    let relative = |root: &Path, dir: &Path| dir.strip_prefix(root).ok()?.components().next().map(|first| root.join(first));
    relative(root, dir).or_else(|| {
        let (root, dir) = (crate::os_fs::canonical(root).ok()?, crate::os_fs::canonical(dir).ok()?);
        relative(&root, &dir)
    })
}

/// Whether a Thread that is asked to start in `dir` starts where no project is: nowhere in particular (no folder given) or at the home folder, which is never a project.
/// A folder that a person went to is theirs, and a Thread there keeps to it.
pub fn at_home(dir: Option<&Path>, home: Option<&Path>) -> bool {
    match (dir, home) {
        (None, _) => true,
        (Some(dir), Some(home)) => dir == home || crate::projects::same_folder(dir, home),
        (Some(dir), None) => dir.as_os_str().is_empty(),
    }
}

/// The name of a Thread's folder: the date and the minute it was made at, as the clock of this computer says them, and a short id that tells two of one minute apart.
/// Sorted by name the folders are in the order they were made in.
pub fn folder_name(zone: &Zone, at: Unix, id: &str) -> String {
    let when = zone.civil(at);
    format!("{:04}-{:02}-{:02}-{:02}{:02}-{id}", when.year, when.month, when.day, when.hour, when.minute)
}

/// Six characters of 0 to 9 and a to f that nobody could guess and no two starts share: the program's own random keys, mixed with the place of the try.
fn short_id(attempt: u64) -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u64(attempt);
    hasher.write_u32(std::process::id());
    format!("{:06x}", hasher.finish() & 0x00ff_ffff)
}

/// Makes the folder of a new Thread under `root` (itself made when it is not there), for the person alone, and gives it back. A name that is taken is tried again with
/// another id.
pub fn make(root: &Path, zone: &Zone, at: Unix) -> io::Result<PathBuf> {
    std::fs::create_dir_all(root)?;
    let mut taken = None;
    for attempt in 0..16 {
        let dir = root.join(folder_name(zone, at, &short_id(attempt)));
        match std::fs::create_dir(&dir) {
            Ok(()) => {
                // A Windows folder under the person's profile is the person's already (`os_fs::Private` has no folder there).
                #[cfg(not(windows))]
                crate::os_fs::set_private(&dir, crate::os_fs::Private::Folder)?;
                return Ok(dir);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => taken = Some(error),
            Err(error) => return Err(error),
        }
    }
    Err(taken.unwrap_or_else(|| io::Error::from(io::ErrorKind::AlreadyExists)))
}

/// Takes the folder of a Thread away when nothing is in it, so that a tab that was opened and closed again with nothing said leaves none behind. A folder with anything in it
/// is left as it is, and so is a path that is no folder of a Thread (`folder_of`). Whether the folder was taken away.
pub fn tidy(root: &Path, dir: &Path) -> bool {
    folder_of(root, dir).is_some_and(|folder| std::fs::remove_dir(folder).is_ok())
}

/// Makes the folder again when a tab that had it is brought back (`Reopen Closed Tab`) and it was taken away by `tidy`: only a folder of a Thread is made, and only where
/// none is.
pub fn remake(root: &Path, dir: &Path) {
    if !dir.exists() && folder_of(root, dir).is_some() {
        let _ = std::fs::create_dir_all(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    fn utc() -> Zone {
        Zone::posix("UTC0").unwrap()
    }

    #[test]
    fn a_thread_that_starts_at_home_or_nowhere_starts_where_no_project_is_and_one_in_another_folder_does_not() {
        let home = Path::new("/home/me");
        assert!(at_home(None, Some(home)), "no folder given is the home folder");
        assert!(at_home(Some(home), Some(home)));
        assert!(!at_home(Some(Path::new("/home/me/Downloads")), Some(home)), "a folder that a person went to is theirs");
        assert!(!at_home(Some(Path::new("/home/me/work/app")), Some(home)));
        assert!(!at_home(Some(Path::new("/")), Some(home)), "the root of the disk is no start of ours");
        assert!(at_home(None, None) && !at_home(Some(Path::new("/tmp")), None), "with no home to compare, only no folder is where no project is");
    }

    #[test]
    fn the_name_of_a_folder_is_the_date_and_the_minute_and_an_id_and_sorts_in_the_order_the_folders_were_made_in() {
        // 2026-11-23 04:55:30 UTC.
        let at = crate::zone::days_from_civil(2026, 11, 23) * crate::zone::DAY + 4 * 3600 + 55 * 60 + 30;
        assert_eq!(folder_name(&utc(), at, "a1b2c3"), "2026-11-23-0455-a1b2c3");
        assert!(folder_name(&utc(), at, "ffffff") < folder_name(&utc(), at + 60, "000000"), "a later minute sorts after, whatever the ids are");
    }

    #[test]
    fn every_folder_made_is_new_empty_and_under_the_root_and_two_of_one_minute_are_two() {
        let base = Scratch::new("thread-scratch-make");
        let root = base.path().join("scratch");
        let (first, second) = (make(&root, &utc(), 1_795_398_000).unwrap(), make(&root, &utc(), 1_795_398_000).unwrap());
        assert_ne!(first, second);
        for dir in [&first, &second] {
            assert!(dir.is_dir() && dir.parent() == Some(root.as_path()), "{dir:?}");
            assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&first).unwrap().permissions().mode() & 0o777, 0o700, "the folder is the person's alone");
        }
    }

    #[test]
    fn a_folder_with_nothing_in_it_goes_when_its_tab_does_and_one_with_a_file_stays_and_so_does_what_is_no_thread_folder() {
        let base = Scratch::new("thread-scratch-tidy");
        let root = base.path().join("scratch");
        let empty = make(&root, &utc(), 1_795_398_000).unwrap();
        assert!(tidy(&root, &empty) && !empty.exists(), "an empty one is taken away");
        let kept = make(&root, &utc(), 1_795_398_000).unwrap();
        std::fs::write(kept.join("notes.txt"), "what the agent wrote").unwrap();
        assert!(!tidy(&root, &kept) && kept.join("notes.txt").exists(), "what the agent wrote stays");
        // Where the tab was in a folder inside the Thread's own, the Thread's folder is what is looked at, and it is not empty then.
        let inner = make(&root, &utc(), 1_795_398_000).unwrap();
        std::fs::create_dir(inner.join("src")).unwrap();
        assert!(!tidy(&root, &inner.join("src")), "the folder inside it is not empty of what it holds, and the outer one holds it");
        assert!(inner.join("src").exists());
        // What is no folder of a Thread is not touched: not the root itself, not a folder beside it.
        let elsewhere = base.path().join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        assert!(!tidy(&root, &elsewhere) && elsewhere.exists());
        assert!(!tidy(&root, &root) && root.exists(), "the root is no folder of a Thread");
    }

    #[test]
    fn the_folder_of_a_thread_is_the_first_one_under_the_root_on_the_way_and_a_folder_taken_away_comes_back_with_its_tab() {
        let root = Path::new("/data/scratch");
        assert_eq!(folder_of(root, Path::new("/data/scratch/2026-11-23-0455-a1b2c3/src/deep")), Some(PathBuf::from("/data/scratch/2026-11-23-0455-a1b2c3")));
        assert_eq!(folder_of(root, Path::new("/data/scratch/x")), Some(PathBuf::from("/data/scratch/x")));
        assert_eq!(folder_of(root, root), None);
        assert_eq!(folder_of(root, Path::new("/data/other/x")), None);

        let base = Scratch::new("thread-scratch-remake");
        let root = base.path().join("scratch");
        let dir = make(&root, &utc(), 1_795_398_000).unwrap();
        assert!(tidy(&root, &dir));
        remake(&root, &dir);
        assert!(dir.is_dir(), "the tab that is brought back finds its folder");
        let outside = base.path().join("outside");
        remake(&root, &outside);
        assert!(!outside.exists(), "only a folder of a Thread is made again");
    }
}
