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

#[test]
fn only_a_piece_of_a_file_that_is_ours_and_of_a_process_that_is_gone_is_taken_for_dead() {
    let ours = |stem: &str| stem == "0123456789abcdef.out" || stem == "fedcba9876543210.out";
    for (name, dead) in [
        ("0123456789abcdef.out.3999999-1.part".to_string(), true),
        ("fedcba9876543210.out.3999999-77.part".to_string(), true),
        // The piece of a write that is going on now: this process's own, and one of a process that runs (the first of the machine is there, and is not this account's).
        (format!("0123456789abcdef.out{}", piece_suffix(std::process::id(), 5)), false),
        (format!("0123456789abcdef.out{}", piece_suffix(1, 1)), false),
        // What only has the shape of a piece, or is the piece of a file that is not one of ours, is a person's.
        ("report.2019-12.part".to_string(), false),
        ("notes.3999999-1.part".to_string(), false),
        ("0123456789abcdef.out.x.3999999-1.part".to_string(), false),
        ("0123456789abcdef.out.3999999-1.tmp".to_string(), false),
        ("0123456789abcdef.out.3999999-1.part.bak".to_string(), false),
        ("0123456789abcdef.out".to_string(), false),
    ] {
        assert_eq!(is_dead_piece(&name, ours), dead, "{name}");
    }
}

#[test]
fn a_write_in_a_folder_that_its_caller_looks_through_itself_makes_the_file_and_looks_at_nothing() {
    let dir = folder("swept-write");
    let file = dir.join("0123456789abcdef.out");
    let crashed = dir.join(format!("0123456789abcdef.out{}", piece_suffix(3_999_999, 1)));
    std::fs::write(&crashed, b"half").unwrap();
    let looks = kit::looks_here();
    write_quick_in_swept_folder(&file, b"whole\n", PRIVATE).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"whole\n");
    assert_eq!(kit::looks_here(), looks, "the folder is not looked through for the pieces of this file");
    assert!(crashed.exists(), "taking the pieces away is the caller's, in the one look that it makes");
    // The write that does look takes the piece of the crash away at its first write of the file in this process.
    write_quick(&file, b"whole again\n", PRIVATE).unwrap();
    assert_eq!(kit::looks_here(), looks + 1);
    assert!(!crashed.exists());
    assert_eq!(std::fs::read(&file).unwrap(), b"whole again\n");
    let _ = std::fs::remove_dir_all(&dir);
}
