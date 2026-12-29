//! `write_new`: the file that is made when nothing is at its path, whole or not at all, and never over what is there. The settings file that Cursio makes from its template when a person opens the
//! settings for the first time is the one that it is for (`config::ensure_config_file`): a file that was made by its name and then written is an empty file, or half of the template, where a process
//! that is killed or a disk that fills up stopped between the two, and the next start finds it there and leaves it as the person's.

use super::kit::{self, DISK_FULL, WRITE_CUT, WriteCut};
use super::*;
use crate::testkit::scratch::names_in;

#[test]
fn a_file_is_made_whole_where_nothing_is_and_the_folders_that_are_missing_are_made_and_no_piece_is_left() {
    let dir = kit::folder("new-whole");
    let path = dir.join("not").join("yet").join("config.toml");
    let synced = kit::synced_here();
    assert!(write_new(&path, "first: ключ\n".as_bytes(), Mode::Usual).unwrap(), "the file was not made");
    assert_eq!(std::fs::read(&path).unwrap(), "first: ключ\n".as_bytes());
    assert_eq!(names_in(path.parent().unwrap()), ["config.toml"], "no piece is left beside it");
    // The one that made it waits for the disk, once and after the link (a program that holds the file at that moment is why this does not say `==`).
    let after_first = kit::synced_here();
    assert!(after_first <= synced + 1, "the one that made it waited {} times for the disk", after_first - synced);
    // A second ask finds the file and says that it was not made, and does not wait for the disk or make a piece for it.
    assert!(!write_new(&path, b"second\n", Mode::Usual).unwrap());
    assert_eq!(std::fs::read(&path).unwrap(), "first: ключ\n".as_bytes());
    assert_eq!(kit::synced_here(), after_first, "a file that is there was found with a wait for the disk");
    assert_eq!(names_in(path.parent().unwrap()), ["config.toml"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_at_the_path_is_not_touched_whether_it_is_a_file_with_nothing_in_it_or_a_folder() {
    let dir = kit::folder("new-there");
    let empty = dir.join("empty.toml");
    std::fs::write(&empty, "").unwrap();
    assert!(!write_new(&empty, b"template\n", Mode::Usual).unwrap());
    assert_eq!(std::fs::read(&empty).unwrap(), b"", "an empty file is the person's too");
    let folder = dir.join("a-folder");
    std::fs::create_dir_all(&folder).unwrap();
    assert!(!write_new(&folder, b"template\n", Mode::Usual).unwrap());
    assert!(folder.is_dir(), "a folder at the name is as it was");
    assert_eq!(names_in(&dir), ["a-folder", "empty.toml"], "no piece was made to find that out");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_nowhere_is_something_at_the_path_and_stays_a_link() {
    let dir = kit::folder("new-dangling");
    let link = dir.join("config.toml");
    let nowhere = dir.join("dotfiles").join("config.toml");
    crate::os_fs::symlink(&nowhere, &link).unwrap();
    assert!(!write_new(&link, b"template\n", Mode::Usual).unwrap());
    assert!(std::fs::read_link(&link).is_ok_and(|to| to == nowhere), "the link is as it was");
    assert!(!nowhere.exists(), "nothing was made where it points");
    assert_eq!(names_in(&dir), ["config.toml"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_disk_that_fills_while_the_file_is_written_leaves_no_file_and_no_piece_and_the_next_ask_makes_it() {
    let dir = kit::folder("new-cut");
    let path = dir.join("config.toml");
    for kept in [0, 5] {
        WRITE_CUT.with(|slot| slot.set(Some(WriteCut { skip: 0, kept, code: DISK_FULL })));
        let error = write_new(&path, b"a template that is longer than the five bytes", Mode::Usual).expect_err("the disk was full");
        assert!(WRITE_CUT.with(std::cell::Cell::take).is_none(), "kept {kept}: the write was not cut, so this shows nothing: {error}");
        assert_eq!(error.kind(), ErrorKind::StorageFull, "kept {kept}: {error}");
        assert!(!path.exists(), "kept {kept}: a file that is begun was left at the path");
        assert!(names_in(&dir).is_empty(), "kept {kept}: {:?}", names_in(&dir));
    }
    assert!(write_new(&path, b"a template that is longer than the five bytes", Mode::Usual).unwrap());
    assert_eq!(std::fs::read(&path).unwrap(), b"a template that is longer than the five bytes");
    assert_eq!(names_in(&dir), ["config.toml"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_piece_that_a_crash_left_beside_the_missing_file_is_taken_away_and_the_piece_of_this_process_stays() {
    let dir = kit::folder("new-crash");
    let path = dir.join("config.toml");
    // The piece of a write that was cut off with its process (no program has the number 3999999), and the piece of a write of this process that is going on now.
    std::fs::write(dir.join("config.toml.3999999-1.part"), "# half of a temp").unwrap();
    let ours = format!("config.toml.{}-999999.part", std::process::id());
    std::fs::write(dir.join(&ours), "# a write that is going on").unwrap();
    assert!(write_new(&path, b"template\n", Mode::Usual).unwrap());
    assert_eq!(std::fs::read(&path).unwrap(), b"template\n", "the piece was not written into, and is not the file");
    let mut left = vec!["config.toml".to_string(), ours];
    left.sort();
    assert_eq!(names_in(&dir), left, "the piece of the process that is gone was taken away, and the one of a writer that is at work was not");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_file_that_a_disk_which_cannot_link_is_given_is_made_by_its_name_and_never_over_what_is_there() {
    let dir = kit::folder("new-by-name");
    let path = dir.join("config.toml");
    assert!(create_by_name(&path, b"template\n", Mode::Usual).unwrap());
    assert_eq!(std::fs::read(&path).unwrap(), b"template\n");
    assert!(!create_by_name(&path, b"another\n", Mode::Usual).unwrap(), "a file that is there was written into");
    assert_eq!(std::fs::read(&path).unwrap(), b"template\n");
    assert_eq!(names_in(&dir), ["config.toml"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_file_that_is_made_for_the_person_alone_has_that_mode_from_its_first_byte() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = kit::folder("new-private");
    let path = dir.join("token.json");
    assert!(write_new(&path, b"{}\n", PRIVATE).unwrap());
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(names_in(&dir), ["token.json"]);
    let _ = std::fs::remove_dir_all(&dir);
}
