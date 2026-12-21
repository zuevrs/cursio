//! How the viewer tells that the file it follows is not the file it read (`Stamp`, `is_as_read`, `Seen`): by its size and the time it was written, and by the number that the system gives each file where it
//! gives one, since a file that another program renames over the name, dated as the file was, has the size and the time of the first. Where there is no number the size and the time tell alone, as they did,
//! and a file that was moved is found by its size and its time alone (`moved`). No window and no disk.

use super::*;
use std::time::SystemTime;

/// A moment of a day long ago, `second` seconds into it.
fn at(second: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + second)
}

/// The stamp of a file of `len` bytes that was written at `second`, and has the number `id`.
fn stamp(len: u64, second: u64, id: Option<(u64, u64)>) -> Stamp {
    Stamp { len, modified: at(second), id }
}

/// The number of a file on the disk 7, as a system that numbers its files gives it.
const NUMBERED: Option<(u64, u64)> = Some((7, 100));

#[test]
fn a_file_with_the_size_the_time_and_the_number_that_it_had_is_as_it_was_read() {
    let was = stamp(10, 1, NUMBERED);
    assert!(is_as_read(Some(was), Some(was), None));
    assert!(is_as_read(None, None, None), "a file that is not there is as it was when it was not there");
}

#[test]
fn another_file_with_the_size_and_the_time_that_the_file_had_is_not_the_file_that_was_read() {
    let was = stamp(10, 1, NUMBERED);
    assert!(!is_as_read(Some(stamp(10, 1, Some((7, 101)))), Some(was), None), "another number on the same disk");
    assert!(!is_as_read(Some(stamp(10, 1, Some((8, 100)))), Some(was), None), "the same number on another disk");
}

#[test]
fn a_file_that_was_written_to_is_not_as_it_was_read_whatever_its_number_says() {
    let was = stamp(10, 1, NUMBERED);
    assert!(!is_as_read(Some(stamp(11, 1, NUMBERED)), Some(was), None), "another size");
    assert!(!is_as_read(Some(stamp(10, 2, NUMBERED)), Some(was), None), "another time");
    assert!(!is_as_read(Some(stamp(11, 2, None)), Some(stamp(10, 1, None)), None), "a disk that numbers nothing says it by the size and the time");
}

#[test]
fn where_a_number_is_not_known_the_size_and_the_time_tell() {
    let numbered = stamp(10, 1, NUMBERED);
    let bare = stamp(10, 1, None);
    assert!(is_as_read(Some(bare), Some(bare), None), "a disk that numbers nothing");
    assert!(is_as_read(Some(bare), Some(numbered), None), "a number that could not be asked at the one look");
    assert!(is_as_read(Some(numbered), Some(bare), None), "or at the other");
    assert!(!is_as_read(Some(stamp(10, 2, None)), Some(numbered), None), "the size and the time still tell");
}

#[test]
fn a_file_that_is_there_is_not_a_file_that_is_not_and_a_read_that_went_wrong_is_made_again() {
    let was = stamp(10, 1, NUMBERED);
    assert!(!is_as_read(None, Some(was), None), "a file that was taken away");
    assert!(!is_as_read(Some(was), None, None), "a file that came back");
    assert!(!is_as_read(Some(was), Some(was), Some(Form::Text)), "a file that could not be read for the moment is read again though it was not written to");
}

#[test]
fn a_file_that_was_moved_is_told_by_its_size_and_its_time_and_not_by_its_number() {
    let was = stamp(10, 1, NUMBERED);
    assert!(stamp(10, 1, Some((7, 555))).has_the_size_and_time_of(&was), "a file that was moved to another disk has a number of its own and is the file all the same");
    assert!(stamp(10, 1, None).has_the_size_and_time_of(&was));
    assert!(!stamp(10, 2, NUMBERED).has_the_size_and_time_of(&was), "another time");
    assert!(!stamp(11, 1, NUMBERED).has_the_size_and_time_of(&was), "another size");
}

#[test]
fn a_picture_that_another_file_took_the_place_of_is_not_what_it_was_when_it_was_last_noted() {
    let path = PathBuf::from("/p/a.png");
    let mut seen = Seen::default();
    assert!(!seen.note(&path, Some(stamp(10, 1, NUMBERED))), "a picture that was not noted before is not said to have changed");
    assert!(!seen.note(&path, Some(stamp(10, 1, NUMBERED))), "the same file with the same size and time");
    assert!(seen.note(&path, Some(stamp(10, 1, Some((7, 101))))), "another file with the size and the time that the picture had");
    assert!(!seen.note(&path, Some(stamp(10, 1, None))), "a number that is not known leaves the size and the time to tell");
}
