//! A file that changed in its line ends, its last line break or the blanks at the ends of its lines alone has no line that differs (`diff_lines` takes those for nothing), and it is
//! still a file that changed: it is told with the entry that says so (`Detail::ends_only`) and not as a file with no lines, which a row cannot tell from a file that did not change.

use super::*;
use crate::acp::transcript::{cap, details_of};

fn told(old: &str, new: &str) -> Vec<Detail> {
    details_of(&[json!({"type": "diff", "path": "/work/a.txt", "oldText": old, "newText": new})], false)
}

fn file() -> Detail {
    Detail::File("/work/a.txt".into())
}

#[test]
fn a_change_of_line_ends_alone_is_told_with_the_entry_for_it() {
    for (old, new) in [
        // The line ends of every line, both ways.
        ("a\r\nb\r\n", "a\nb\n"),
        ("a\nb\n", "a\r\nb\r\n"),
        // The last line break, put in and taken away.
        ("a\nb", "a\nb\n"),
        ("a\nb\n", "a\nb"),
        // Blanks at the ends of lines.
        ("a  \nb\t\n", "a\nb\n"),
        ("a\nb\n", "a   \nb \n"),
    ] {
        assert_eq!(told(old, new), vec![file(), Detail::ends_only()], "{old:?} to {new:?}");
    }
}

#[test]
fn a_file_that_did_not_change_and_a_change_that_has_lines_are_told_as_they_were() {
    // The same text on both sides, and the placeholders of a block that came with a patch that was not read: no entry, as before.
    assert_eq!(told("a\nb\n", "a\nb\n"), vec![file()]);
    assert_eq!(told("", ""), vec![file()]);
    assert_eq!(details_of(&[json!({"type": "diff", "path": "/work/a.txt", "oldText": null, "newText": ""})], false), vec![file()]);
    // A line that differs is a change with lines, whatever else changed with it.
    let with_lines = told("a\r\nb\r\n", "a\nB\n");
    assert!(with_lines.contains(&Detail::Removed("b".into())) && with_lines.contains(&Detail::Added("B".into())), "{with_lines:?}");
    assert!(!with_lines.iter().any(Detail::is_ends_only), "{with_lines:?}");
    // A blank line put in at the end of a file is a line.
    let blank = told("a\n", "a\n\n");
    assert!(blank.contains(&Detail::Added(String::new())) && !blank.iter().any(Detail::is_ends_only), "{blank:?}");
}

#[test]
fn the_entry_is_kept_where_a_change_is_cut_to_what_a_card_holds() {
    let change = vec![file(), Detail::ends_only()];
    assert_eq!(cap(change.clone()), change);
    // It stands for no line: it moves no place and is no cut that left lines out.
    assert_eq!(Detail::ends_only().place_after(Some((3, 4))), Some((3, 4)));
    assert!(!Detail::Cut { added: 1, removed: 0, files: 0 }.is_ends_only());
    assert!(!Detail::Cut { added: 0, removed: 0, files: 2 }.is_ends_only());
}
