//! The file of the loop's tries (`pr-loop.json`) against a folder that refuses the write. The ask: the window is told why in the words of
//! the disk (`io_words::why` reads the kind of the error, so the error must come back as the system gave it), and the file that is there
//! stays as it was.

#[cfg(unix)]
use super::super::Which;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::atomic_file::kit;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

#[cfg(unix)]
fn on() -> Record {
    let mut record = Record::default();
    record.turn(Which::Fix, true);
    record
}

#[cfg(unix)]
#[test]
fn a_folder_that_refuses_the_write_is_told_in_the_words_of_the_disk_and_the_file_stays_whole() {
    if kit::is_root() {
        return;
    }
    let dir = kit::folder("pr-loop-refused");
    let path = dir.join("pr-loop.json");
    let mut store = Store::default();
    store.put("https://github.com/o/r/pull/7", &on());
    store.write(&path).unwrap();
    let before = std::fs::read(&path).unwrap();

    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    store.put("https://github.com/o/r/pull/8", &on());
    let error = store.write(&path).expect_err("a folder that is read-only takes no new file");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(crate::io_words::why(&error), "permission was denied", "the kind of the error is the system's, not a text made of it: {error:?}");
    assert_eq!(std::fs::read(&path).unwrap(), before, "the file that was there is whole");
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["pr-loop.json"], "and no piece of the failed write is left beside it");
    let _ = std::fs::remove_dir_all(&dir);
}
