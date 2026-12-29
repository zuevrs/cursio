//! A file that is written in parts (`write_quick_in_parts`) is whole or not at all, as every other: the parts are in it in the order that they were put in, and a part that cannot
//! be made leaves the file that was there and nothing beside it. Every file is in a folder of the test's own.

use super::kit::folder;
use super::*;
use crate::testkit::scratch::names_in;

#[test]
fn the_parts_of_a_file_are_in_it_in_the_order_they_were_put_in_and_nothing_is_left_beside_it() {
    let dir = folder("parts-whole");
    let path = dir.join("rows");
    write_quick_in_parts(&path, PRIVATE, |file| {
        for part in ["one\n", "two\n", "three\n"] {
            file.write_all(part.as_bytes())?;
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\ntwo\nthree\n");
    assert_eq!(names_in(&dir), ["rows"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_whose_next_part_cannot_be_made_leaves_the_file_that_was_there_and_nothing_beside_it() {
    let dir = folder("parts-failed");
    let path = dir.join("rows");
    write_quick(&path, b"before\n", PRIVATE).unwrap();
    let error = write_quick_in_parts(&path, PRIVATE, |file| {
        file.write_all(b"half of it, ")?;
        Err(Error::other("the next part could not be made"))
    })
    .unwrap_err();
    assert_eq!(error.to_string(), "the next part could not be made");
    assert_eq!(std::fs::read(&path).unwrap(), b"before\n", "the file that was there is as it was");
    assert_eq!(names_in(&dir), ["rows"], "and the part that was begun is gone");
    let _ = std::fs::remove_dir_all(&dir);
}
