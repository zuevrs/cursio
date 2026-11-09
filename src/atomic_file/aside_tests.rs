//! `set_aside`: a file that cannot be read is kept beside itself as `NAME.bad` before a write takes its place, whole or not at all, for
//! the person alone and on the disk; and what the log says of it. Every file is in a folder of the test's own.

use super::kit::folder;
#[cfg(unix)]
use super::kit::synced_here;
use super::*;
use std::collections::BTreeMap;
#[cfg(unix)]
use crate::os_fs::symlink;

#[cfg(unix)]
fn mode_of(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[cfg(unix)]
#[test]
fn a_copy_is_made_as_name_bad_for_the_person_alone_and_is_on_the_disk_before_it_is_told() {
    let dir = folder("aside-copy");
    let file = dir.join("state.json");
    std::fs::write(&file, "{ \"tabs\": [").unwrap();
    std::fs::set_permissions(&file, Permissions::from_mode(0o644)).unwrap();
    let at = synced_here();
    let copy = set_aside(&file, Aside::Copy).unwrap();
    assert_eq!(copy, dir.join("state.json.bad"));
    assert_eq!(text(&copy), "{ \"tabs\": [");
    assert_eq!(mode_of(&copy), 0o600, "what a person could not get again may be private, whoever could read the file");
    assert_eq!(synced_here() - at, 1, "the copy is on the disk before a write takes the file's place");
    assert_eq!(text(&file), "{ \"tabs\": [", "the file is as it was: the write that follows is the caller's");
    assert_eq!(names_in(&dir), ["state.json", "state.json.bad"], "nothing else is left beside them");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_big_file_is_copied_whole_by_a_copy_and_cut_at_its_bound_by_a_bounded_one() {
    let dir = folder("aside-big");
    let file = dir.join("state.json");
    let size = 5 << 20;
    File::create(&file).unwrap().set_len(size).unwrap();
    let copy = set_aside(&file, Aside::Copy).unwrap();
    assert_eq!(std::fs::metadata(&copy).unwrap().len(), size, "none of a file is left out of its copy");
    let bounded = set_aside(&file, Aside::Each { copies: 2, bytes: 1 << 20 }).unwrap();
    assert_eq!(std::fs::metadata(&bounded).unwrap().len(), 1 << 20, "a bounded copy has the first bytes of it and no more");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_later_file_takes_the_place_of_the_copy_whole_and_a_copy_that_cannot_be_made_leaves_the_one_there() {
    let dir = folder("aside-replace");
    let file = dir.join("accounts.json");
    std::fs::write(&file, "first").unwrap();
    let copy = set_aside(&file, Aside::Copy).unwrap();
    std::fs::write(&file, "the second one, which is longer").unwrap();
    assert_eq!(set_aside(&file, Aside::Copy).unwrap(), copy);
    assert_eq!(text(&copy), "the second one, which is longer", "one copy and not a pile");
    std::fs::write(&file, "x").unwrap();
    assert_eq!(set_aside(&file, Aside::Copy).unwrap(), copy);
    assert_eq!(text(&copy), "x", "a shorter one leaves nothing of the longer");
    assert_eq!(names_in(&dir), ["accounts.json", "accounts.json.bad"]);

    // Where there is a folder in the place of the file, nothing can be read from it: the copy that is there is not lost to the try.
    let tables = dir.join("tables.json");
    std::fs::create_dir_all(&tables).unwrap();
    std::fs::write(dir.join("tables.json.bad"), "kept").unwrap();
    assert!(set_aside(&tables, Aside::Copy).is_err());
    assert_eq!(text(&dir.join("tables.json.bad")), "kept", "a copy that failed does not take the first one away");
    assert_eq!(names_in(&dir), ["accounts.json", "accounts.json.bad", "tables.json", "tables.json.bad"], "and leaves no piece of itself");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_file_is_moved_where_it_can_be_and_a_link_is_copied_and_stays_where_it_is() {
    let dir = folder("aside-move");
    let file = dir.join("state.json");
    std::fs::write(dir.join("state.json.bad"), "older").unwrap();
    std::fs::write(&file, "this is not a layout").unwrap();
    std::fs::set_permissions(&file, Permissions::from_mode(0o640)).unwrap();
    let moved = set_aside(&file, Aside::Move).unwrap();
    assert_eq!(moved, dir.join("state.json.bad"));
    assert!(!file.exists(), "a file that is not a link is moved");
    assert_eq!(text(&moved), "this is not a layout", "and takes the place of the copy that was there");
    assert_eq!(mode_of(&moved), 0o640, "a file that is moved is the file as it was");

    // A link is the person's way to a file of their own, in a repository: it stays, and so does the file, and what is in it is copied.
    let theirs = dir.join("dotfiles").join("state.json");
    std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    std::fs::write(&theirs, "theirs, and not a layout").unwrap();
    symlink(&theirs, &file).unwrap();
    let copied = set_aside(&file, Aside::Move).unwrap();
    assert_eq!(std::fs::read_link(&file).unwrap(), theirs, "the link is where it was");
    assert_eq!(text(&theirs), "theirs, and not a layout");
    assert_eq!(text(&copied), "theirs, and not a layout");
    assert!(std::fs::symlink_metadata(&copied).unwrap().file_type().is_file(), "the copy is a file beside the link");
    assert_eq!(mode_of(&copied), 0o600);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn the_most_copies_that_are_asked_for_are_kept_and_none_is_written_over_another() {
    let dir = folder("aside-each");
    let file = dir.join("session-marks.json");
    let each = Aside::Each { copies: 3, bytes: 8 };
    let mut made = Vec::new();
    for body in ["0123456789", "abcdefghij", "short"] {
        std::fs::write(&file, body).unwrap();
        made.push(set_aside(&file, each).unwrap());
    }
    let names: Vec<_> = made.iter().map(|copy| copy.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["session-marks.json.bad", "session-marks.json.bad.1", "session-marks.json.bad.2"]);
    assert_eq!(made.iter().map(|copy| text(copy)).collect::<Vec<_>>(), ["01234567", "abcdefgh", "short"], "at most the bound of each");
    assert!(made.iter().all(|copy| mode_of(copy) == 0o600));
    std::fs::write(&file, "one too many").unwrap();
    let error = set_aside(&file, each).unwrap_err();
    assert_eq!(crate::io_words::why(&error), "3 copies of files that were not read are in the folder already: move them away");
    assert_eq!(made.iter().map(|copy| text(copy)).collect::<Vec<_>>(), ["01234567", "abcdefgh", "short"], "nothing was written over a copy");
    assert_eq!(names_in(&dir), ["session-marks.json", "session-marks.json.bad", "session-marks.json.bad.1", "session-marks.json.bad.2"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_the_log_says_is_one_line_with_the_place_of_the_copy_or_the_errors_own_words() {
    let (file, copy) = (Path::new("/h/.cursio/state.json"), PathBuf::from("/h/.cursio/state.json.bad"));
    assert_eq!(told(file, &Ok(copy)), "cursio: /h/.cursio/state.json could not be read; it is kept as /h/.cursio/state.json.bad");
    assert_eq!(
        told(file, &Err(Error::from(ErrorKind::PermissionDenied))),
        "cursio: /h/.cursio/state.json could not be read, and could not be kept (permission was denied)"
    );
}

#[test]
fn a_table_that_is_not_what_it_is_read_as_is_kept_and_one_that_is_read_or_holds_nothing_is_not() {
    type Table = BTreeMap<String, u32>;
    for (name, body, kept) in [
        ("cut", "{\"count\": 1, \"ne", true),
        ("shape", "[1, 2]", true),
        ("text", "not json at all", true),
        ("whole", "{\"count\": 7}", false),
        ("empty", "", false),
        ("blank", " \n\t\n", false),
    ] {
        let dir = folder(&format!("aside-table-{name}"));
        let file = dir.join("kv.json");
        std::fs::write(&file, body).unwrap();
        keep_what_cannot_be_read::<Table>(&file);
        if kept {
            assert_eq!(names_in(&dir), ["kv.json", "kv.json.bad"], "{name}");
            assert_eq!(text(&dir.join("kv.json.bad")), body, "{name}");
        } else {
            assert_eq!(names_in(&dir), ["kv.json"], "{name}: a copy was made of a file that held nothing lost");
        }
        assert_eq!(text(&file), body, "{name}: the file is left for the write that follows");
        let _ = std::fs::remove_dir_all(&dir);
    }
    // No file at all has nothing to keep.
    let dir = folder("aside-table-none");
    keep_what_cannot_be_read::<Table>(&dir.join("kv.json"));
    assert!(names_in(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
