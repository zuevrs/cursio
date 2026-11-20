//! What `cursio project read` gives of a file that is longer than a page is cut between whole clusters.

use super::*;

/// A page of a file that has this text, of at most `most` bytes.
fn page_of(text: &str, most: usize) -> Page {
    let file = crate::testkit::scratch::dir("project-page-cut").join("long.txt");
    std::fs::write(&file, text).unwrap();
    page(&file, None, None, most).unwrap()
}

/// The family of four that is one cluster of 25 bytes.
const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";

/// The first line of a page that is longer than the room is given in part, and the part ends where a cluster does: a letter with the accent that comes after it is both or neither.
#[test]
fn a_first_line_that_is_too_long_is_cut_between_whole_clusters() {
    // Nine letters, then an `e` and the accent that goes with it: ten bytes end between them.
    let part = page_of("aaaaaaaaae\u{301}bbbb\nnext\n", 10);
    assert!(part.cut, "the line did not fit");
    assert_eq!(part.text, "aaaaaaaaa", "the `e` goes with its accent or not at all: {:?}", part.text);
    // `ab` and the family are 27 bytes: with less room than that no cut of the family is kept.
    let line = format!("ab{FAMILY}cd\nnext\n");
    for most in 2..27 {
        let part = page_of(&line, most);
        assert_eq!(part.text, "ab", "{most} bytes: {:?}", part.text);
    }
    assert_eq!(page_of(&line, 27).text, format!("ab{FAMILY}"));
}

/// A first cluster that is longer than the room by itself is given as its first character: a page does not come back empty for a line that has something in it.
#[test]
fn a_first_cluster_that_is_longer_than_the_room_is_given_as_its_first_character() {
    let part = page_of(&format!("{FAMILY}\nnext\n"), 11);
    assert!(part.cut);
    assert_eq!(part.text, "\u{1F468}", "{:?}", part.text);
}
