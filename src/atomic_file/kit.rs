//! What a test of a writer of Cursio's own files asks of it (a link at its path stays a link, whatever the link points at) and what it
//! can count (how many times the writer waited for the disk). The writers' own test files call these; every file is in a folder of
//! the test's own.

use std::cell::Cell;
use std::path::{Path, PathBuf};

thread_local! {
    /// How many writes on this thread waited for the disk (`atomic_file::write`). A test of a writer runs on one thread, so what it
    /// reads here is its own and not a test's beside it.
    pub(super) static SYNCED: Cell<usize> = const { Cell::new(0) };
}

/// How many writes on this thread have waited for the disk so far: a test reads it before and after, and the difference is its own.
pub fn synced_here() -> usize {
    SYNCED.with(Cell::get)
}

/// A folder for the test's own files, empty.
pub fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-atomic-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Temporary files that a write left in a folder: the names that the writers have given the file that is made beside the real one.
fn leftovers(folder: &Path) -> Vec<String> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| [".part", ".tmp", ".new"].iter().any(|end| name.ends_with(end)) || name.contains(".cursio-new"))
        .collect()
}

/// What a link at `path` becomes under a writer, in the three shapes that a person's dotfiles give it. `save` makes the writer write
/// at `path` (it does not say if it failed: a writer that is told to write over a folder is asked only not to panic, and its own test
/// says what the error is); `old` is what is in the file that the first link points at, and must be something that the writer can
/// read and that is not what `save` writes. `path` is where the writer writes, and is not there yet (its folder is made here). After
/// each of the three the link must be the link that it was:
/// - to a file that is there: the file has what was saved (and the link reads it),
/// - to a file that is not there, in a folder that is not there either: the file is made where the link points,
/// - to a folder: nothing is made in the folder.
///
/// And no temporary file is left in either folder.
pub fn links_stay_links(path: &Path, old: &[u8], mut save: impl FnMut()) {
    use std::os::unix::fs::symlink;
    let dir = path.parent().expect("a writer's file is in a folder");
    std::fs::create_dir_all(dir).unwrap();
    let theirs = dir.join("dotfiles");
    let is_link_to = |to: &Path| std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink()) && std::fs::read_link(path).is_ok_and(|now| now == to);

    std::fs::create_dir_all(&theirs).unwrap();
    let real = theirs.join("real");
    std::fs::write(&real, old).unwrap();
    symlink(&real, path).unwrap();
    save();
    assert!(is_link_to(&real), "a link to a file that is there was replaced by a file");
    let new = std::fs::read(&real).unwrap();
    assert!(!new.is_empty() && new != old, "the file that the link points at has what was saved: {:?}", String::from_utf8_lossy(&new));
    assert_eq!(std::fs::read(path).unwrap(), new, "and the link reads it");

    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(&real).unwrap();
    let nowhere = theirs.join("not-yet").join("real");
    symlink(&nowhere, path).unwrap();
    save();
    assert!(is_link_to(&nowhere), "a link to a file that is not there was replaced by a file");
    assert!(std::fs::read(&nowhere).is_ok_and(|bytes| !bytes.is_empty()), "the file is made where the link points");

    std::fs::remove_file(path).unwrap();
    let a_folder = theirs.join("a-folder");
    std::fs::create_dir_all(&a_folder).unwrap();
    symlink(&a_folder, path).unwrap();
    save();
    assert!(is_link_to(&a_folder), "a link to a folder was replaced by a file");
    assert_eq!(std::fs::read_dir(&a_folder).unwrap().count(), 0, "nothing was made in the folder that the link points at");

    let left: Vec<String> = [dir, &theirs, &theirs.join("not-yet")].into_iter().flat_map(leftovers).collect();
    assert!(left.is_empty(), "temporary files were left: {left:?}");
}
