//! The name of the piece that a write makes first, beside the file (`NAME.<process>-<n>.part`), and what a cleaner may name by it
//! (`is_piece_of`): the one reads what the other makes, so the first test takes the name from a real write and not from a copy of the
//! shape of it. Every file is in a folder of the test's own.

use super::kit::folder;
use super::*;

#[test]
fn what_a_write_makes_beside_its_file_is_a_piece_of_that_file_and_of_no_other() {
    let dir = folder("piece-name");
    let file = dir.join("pane-7.scroll");
    let mut seen = Vec::new();
    put(&file, Mode::Usual, false, |_| {
        seen = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        Ok(())
    })
    .unwrap();
    assert_eq!(seen.len(), 1, "a write makes one piece: {seen:?}");
    let piece = &seen[0];
    assert!(is_piece_of(piece, "pane-7.scroll"), "the piece of a real write is not named by `is_piece_of`: {piece}");
    for other in ["pane-7.scrol", "pane-7", "pane-8.scroll", "ane-7.scroll", "pane-7.scroll.4242"] {
        assert!(!is_piece_of(piece, other), "{piece} is not a piece of {other}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_the_name_that_the_writer_makes_is_a_piece() {
    for (name, piece) in [
        ("7.scroll.4242-3.part", true),
        ("7.scroll.1-0.part", true),
        ("7.scroll.4242-3.part.bak", false),
        ("7.scroll.4242-3.PART", false),
        ("7.scroll.4242-3.", false),
        ("7.scroll.part", false),
        ("7.scroll.-3.part", false),
        ("7.scroll.4242-.part", false),
        ("7.scroll.4242-x.part", false),
        ("7.scroll.42a2-3.part", false),
        ("7.scroll.4242_3.part", false),
        ("7.scroll.4242-3-4.part", false),
        ("7.scroll4242-3.part", false),
        (".4242-3.part", false),
        ("7.scroll", false),
    ] {
        assert_eq!(is_piece_of(name, "7.scroll"), piece, "{name}");
    }
    // A file of no name has no pieces that can be told from another's.
    assert!(!is_piece_of(".4242-3.part", ""), "an empty name would name the pieces of every file");
}
