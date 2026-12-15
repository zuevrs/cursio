//! A path that the output of a program writes with a letter and its mark apart (`ls` in a folder that came out of a zip made on a Mac) is the file that the disk has under the one letter that a
//! person types: the line is read with the marks put back on their letters (`lines::read_line`), and a letter without its mark is another letter.

use super::*;
use crate::lines::testing::{feed, terminal};
use crate::testkit::odd::Odd;
use alacritty_terminal::index::{Column, Line};

fn at(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

#[test]
fn a_name_printed_with_a_letter_and_its_mark_apart_is_the_file_that_the_disk_has_under_the_one_letter() {
    let odd = Odd::new("links-marks");
    let project = crate::os_fs::canonical(odd.project()).unwrap();
    // The disk has `Йога.txt` with the one letter; the program printed `И` and a breve.
    let file = odd.file(&project, "\u{419}\u{43e}\u{433}\u{430}.txt", "x\n");
    let mut term = terminal(60, 4);
    feed(&mut term, "\u{418}\u{306}\u{43e}\u{433}\u{430}.txt\r\n");
    for column in [0, 1, 4, 7] {
        let link = file_at(&term, at(0, column), &project).unwrap_or_else(|| panic!("a file at column {column}"));
        assert_eq!(link.file, Some(FileAt { path: file.clone(), line: None, column: None }), "column {column}");
        assert_eq!((link.span.start, link.span.end), (at(0, 0), at(0, 7)), "the cells of the name, and the mark has none of its own");
    }
    // The letter without its mark is another letter: it names no file of the folder.
    let mut bare = terminal(60, 4);
    feed(&mut bare, "\u{418}\u{43e}\u{433}\u{430}.txt\r\n");
    assert!(file_at(&bare, at(0, 2), &project).is_none());
}
