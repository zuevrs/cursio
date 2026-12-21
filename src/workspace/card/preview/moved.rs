//! Where a file that was open went when it was moved (`Workspace::preview_follow`). A move changes neither the size of a file nor the time it was written, so the file that was taken away is
//! looked for, by the size and the time it had, among what git lists as new: the files that are new, renamed or not tracked yet, and inside the folders that git lists in one piece.

use super::Stamp;
use std::path::{Path, PathBuf};

/// The most paths that one look is willing to ask the disk about: a folder of thousands of new files costs a look no more than this.
const MOST_LOOKED: usize = 2_000;

/// The path of the file that has the size and the time of the stamp `was` among `places` (the new files and folders that git lists, as whole paths): a folder is looked inside. None where no file has them.
/// The number that the system gives a file is not asked: a file that was moved keeps it on one disk and not on another, and a look passes up to `MOST_LOOKED` files.
pub(super) fn find_moved(places: &[PathBuf], was: Stamp) -> Option<PathBuf> {
    let mut looked = 0;
    for place in places {
        if let Some(found) = look(place, was, &mut looked) {
            return Some(found);
        }
        if looked >= MOST_LOOKED {
            break;
        }
    }
    None
}

/// The file at `path` if it has the size and the time of the stamp, or the first file under it that does; a link is never followed, so that a loop of folders ends.
fn look(path: &Path, was: Stamp, looked: &mut usize) -> Option<PathBuf> {
    *looked += 1;
    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.is_file() {
        return Stamp::of(&meta, None).has_the_size_and_time_of(&was).then(|| path.to_path_buf());
    }
    if !meta.is_dir() {
        return None;
    }
    for entry in std::fs::read_dir(path).ok()?.flatten() {
        if *looked >= MOST_LOOKED {
            break;
        }
        if let Some(found) = look(&entry.path(), was, looked) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::stamp_of;
    use super::*;
    use std::fs;
    use std::time::{Duration, SystemTime};

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let dir = std::env::temp_dir().join(format!("cursio-preview-moved-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// The file written, and dated `second` seconds into a day long ago.
    fn write(path: &Path, text: &str, second: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + second)).unwrap();
    }

    #[test]
    fn the_file_that_has_the_stamp_is_found_among_the_new_files_and_inside_a_new_folder() {
        let folder = Folder::new("find");
        let before = folder.0.join("a.txt");
        write(&before, "the words of the file\n", 5);
        let was = stamp_of(&before).unwrap();
        write(&folder.0.join("other.txt"), "the words of the file\n", 6);
        write(&folder.0.join("new/deep/inside/b.txt"), "the words of the file\n", 5);
        fs::remove_file(&before).unwrap();

        // The file at the new place may be another file to the system, with a number of its own (a move to another disk is a copy and a delete): the size and the time are what find it.
        let by_file = [folder.0.join("other.txt"), folder.0.join("new/deep/inside/b.txt")];
        assert_eq!(find_moved(&by_file, was), Some(folder.0.join("new/deep/inside/b.txt")), "the same size and time: it is the file that was moved");
        let by_folder = [folder.0.join("other.txt"), folder.0.join("new/")];
        assert_eq!(find_moved(&by_folder, was), Some(folder.0.join("new/deep/inside/b.txt")), "a folder that git lists in one piece is looked inside");
        assert_eq!(find_moved(&[folder.0.join("other.txt")], was), None, "a file of another time is not it");
        assert_eq!(find_moved(&[folder.0.join("nothing.txt")], was), None, "a path that is not there is nothing");
        assert_eq!(find_moved(&[], was), None);
    }

    #[test]
    fn a_folder_with_more_than_the_most_that_is_looked_at_ends_the_look_and_a_link_is_not_followed() {
        let folder = Folder::new("most");
        let was = Stamp { len: 1, modified: SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_001), id: None };
        for ix in 0..(MOST_LOOKED + 50) {
            let path = folder.0.join(format!("many/{ix}.txt"));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "x").unwrap();
        }
        // The file that is wanted is past the most: it is not found, and the look ended at the most.
        write(&folder.0.join("many/zzz-last.txt"), "x", 1);
        let places = [folder.0.join("many")];
        let mut looked = 0;
        let _ = look(&places[0], was, &mut looked);
        assert!(looked <= MOST_LOOKED + 1, "the look stops at the most: {looked}");
        #[cfg(unix)]
        {
            let loop_a = folder.0.join("loop");
            fs::create_dir_all(&loop_a).unwrap();
            std::os::unix::fs::symlink(&loop_a, loop_a.join("again")).unwrap();
            assert_eq!(find_moved(&[loop_a], was), None, "a link back to the folder is not followed");
        }
    }
}
