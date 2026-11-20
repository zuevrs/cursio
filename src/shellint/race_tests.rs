//! The scripts that every new shell of a terminal reads first (`shellint::install_in`) when another program that starts at the same moment writes them as well: the
//! folder that is put in place first stays, and is not taken out from under the shells that already read it.

use super::*;
use crate::atomic_file::kit;

/// Every script under `dir`, as `install_in` writes them.
fn write_all(dir: &Path) {
    for (path, text) in FILES {
        let target = dir.join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, as_written(text).as_bytes()).unwrap();
    }
}

#[test]
fn a_folder_of_scripts_that_is_whole_when_this_one_is_moved_in_is_not_taken_out_from_under_the_shells_that_read_it() {
    let base = kit::folder("shellint-race");
    let (dir, mine) = (base.join("version"), base.join(".writing-1-1"));
    write_all(&dir);
    write_all(&mine);
    // What only the folder that was put there first has.
    std::fs::write(dir.join("first"), "put there by the other program").unwrap();
    assert!(complete(&dir));
    let moved = put_in_place(&mine, &dir);
    assert!(dir.join("first").is_file(), "the whole folder of the other program was taken out and this one put in its place");
    assert_eq!(moved.map_err(|error| error.kind()), Err(io::ErrorKind::AlreadyExists), "the caller is told that another program was first, and takes away what it wrote");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_folder_of_scripts_that_is_not_whole_is_taken_out_and_this_one_put_in_its_place() {
    let base = kit::folder("shellint-cut");
    let (dir, mine) = (base.join("version"), base.join(".writing-1-1"));
    write_all(&dir);
    write_all(&mine);
    std::fs::remove_file(dir.join(FILES[0].0)).unwrap();
    std::fs::write(dir.join("left"), "of the program that was cut off").unwrap();
    assert!(!complete(&dir));
    put_in_place(&mine, &dir).unwrap();
    assert!(complete(&dir), "the scripts are whole");
    assert!(!dir.join("left").exists() && !mine.exists(), "the folder that was cut off is gone, and this one is where it was");
    let _ = std::fs::remove_dir_all(&base);
}
